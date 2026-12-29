use super::{lean::{has_mathlib, home}, store};
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Mutex}};

const COMMON: usize = 60;
const NEAR: usize = 400;
const DEEP: usize = 200;
const KINDS: [&str; 6] = ["theorem", "lemma", "def", "structure", "class", "abbrev"];

struct Entry { line: String, name: String, lemma: bool, says: String, words: Vec<String>, space: String }
fn bare(line: &str) -> &str {
    let mut s = line.trim_start();
    loop {
        let next = if s.starts_with("@[") { s.find(']').map(|i| s[i + 1..].trim_start()) } else { ["protected ", "noncomputable ", "public ", "nonrec ", "scoped "].iter().find_map(|k| s.strip_prefix(k)) };
        match next { Some(r) => s = r, None => return s }
    }
}
fn declared(text: &str, file: &str) -> Vec<Entry> {
    let l: Vec<&str> = text.lines().collect();
    let (mut o, mut scopes): (Vec<Entry>, Vec<(bool, &str)>) = (vec![], vec![]);
    let (mut remark, mut doc, mut inside, mut proof) = (false, String::new(), false, false);
    for (i, x) in l.iter().enumerate() {
        let opens = x.trim_start().starts_with("/-");
        if remark || opens {
            if opens && !remark { doc.clear(); inside = x.trim_start().starts_with("/--") }
            if inside { doc += &x.replace("/--", "").replace("-/", ""); doc.push(' ') }
            remark = !x.contains("-/");
            continue;
        }
        let at = bare(x);
        let mut w = at.split_whitespace();
        let (key, name) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
        let outer = !x.is_empty() && !x.starts_with(char::is_whitespace);
        if outer {
            match key {
                "namespace" => scopes.push((true, name)),
                "section" | "mutual" => scopes.push((false, name)),
                "end" => if let Some(n) = scopes.iter().rposition(|s| s.1 == name) { scopes.truncate(n) },
                _ => {}
            }
        }
        if name.is_empty() || !KINDS.contains(&key) {
            if outer && !x.starts_with('|') { proof = false }
            if outer && !at.is_empty() { doc.clear() }
            if proof { if let Some(e) = o.last_mut() { named(x, &mut e.words) } }
            continue;
        }
        let (short, full) = (name.trim_end_matches(':'), name.strip_prefix("_root_."));
        let space: String = if full.is_some() { String::new() } else { scopes.iter().filter(|s| s.0).map(|s| format!("{}.", s.1)).collect() };
        let name = format!("{space}{}", full.map_or(short, |f| f.trim_end_matches(':')));
        let mut said = String::new();
        for (k, y) in l[i..].iter().take(8).enumerate() { let y = if k == 0 { at } else { *y }; let end = y.find(":=").or_else(|| y.find(" where")); said += y[..end.unwrap_or(y.len())].trim(); said.push(' '); if end.is_some() { break } }
        let rest = said.find(short).map_or("", |n| said[n + short.len()..].trim());
        let mut words = vec![];
        if let Some(n) = x.find(":=") { named(&x[n..], &mut words) }
        o.push(Entry { line: format!("{key} {name} {rest} [{file}]").replace('\t', " "), name, lemma: matches!(key, "theorem" | "lemma"), says: doc.split_whitespace().take(60).collect::<Vec<_>>().join(" "), words, space });
        doc.clear();
        proof = true;
    }
    o
}
fn named(line: &str, o: &mut Vec<String>) {
    for w in line.split("--").next().unwrap_or("").split(|c: char| !(c.is_alphanumeric() || "_'!?.".contains(c))) {
        let w = w.trim_matches('.');
        if w.contains(['_', '.']) && !w.starts_with(|c: char| c.is_ascii_digit()) && !o.iter().any(|x| x == w) { o.push(w.into()) }
    }
}
fn opened(text: &str) -> Vec<&str> { text.lines().filter_map(|l| l.strip_prefix("open ")).flat_map(|l| l.split_whitespace()).filter(|w| w.starts_with(char::is_uppercase)).collect::<HashSet<_>>().into_iter().collect() }
fn joined(files: Vec<(Vec<Entry>, Vec<String>)>) -> String {
    let mut place: HashMap<&str, usize> = HashMap::new();
    for (i, e) in files.iter().flat_map(|f| &f.0).enumerate() { if e.lemma { place.insert(&e.name, i); } }
    let mut o = String::new();
    for (entries, open) in &files { for e in entries {
        let find = |w: &String| {
            let mut space = e.space.trim_end_matches('.');
            if let Some(n) = place.get(&**w) { return Some(*n) }
            while !space.is_empty() { if let Some(n) = place.get(&*format!("{space}.{w}")) { return Some(*n) } space = space.rsplit_once('.').map_or("", |s| s.0); }
            open.iter().find_map(|s| place.get(&*format!("{s}.{w}")).copied())
        };
        let mut used: Vec<usize> = e.words.iter().filter_map(find).collect();
        used.sort();
        used.dedup();
        o += &format!("{}\t{}\t{}\n", e.line, e.says, used.iter().map(usize::to_string).collect::<Vec<_>>().join(" "));
    } }
    o
}
fn gathered(dirs: &[PathBuf]) -> String {
    fn walk(d: &Path, o: &mut Vec<PathBuf>) { for e in fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, o) } else if p.extension().is_some_and(|x| x == "lean") { o.push(p) } } }
    let mut files = vec![];
    for d in dirs { walk(d, &mut files) }
    files.sort();
    let (next, found) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..threads() { s.spawn(|| loop {
        let n = next.fetch_add(1, SeqCst);
        let Some(f) = files.get(n) else { break };
        let Ok(t) = fs::read_to_string(f) else { continue };
        let one = (n, (declared(&t, &f.file_stem().unwrap_or_default().to_string_lossy()), opened(&t).into_iter().map(String::from).collect()));
        found.lock().unwrap_or_else(|e| e.into_inner()).push(one);
    }); });
    let mut found = found.into_inner().unwrap_or_default();
    found.sort_by_key(|f| f.0);
    joined(found.into_iter().map(|f| f.1).collect())
}
fn threads() -> usize { std::thread::available_parallelism().map_or(2, |n| n.get().min(8)) }
pub fn index() -> Result<String, String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let at = home().join(format!("index-uses-{}.txt", super::setup::VERSION));
    if let Ok(s) = fs::read_to_string(&at) { return Ok(s) }
    let s = gathered(&["mathlib/Mathlib", "lean/src/lean/Init", "lean/src/lean/Std"].map(|d| home().join(d)));
    if has_mathlib() { store::put(&at, s.as_bytes()).map_err(|e| e.to_string())? }
    Ok(s)
}
fn shown(row: &str) -> &str { row.split('\t').next().unwrap_or("") }

fn pieces(text: &str, each: &mut dyn FnMut(&str)) {
    const PLAIN: &str = "()[]{},.:;⟨⟩'`_!?";
    const EMPTY: [&str; 34] = ["the", "of", "an", "is", "and", "to", "in", "for", "that", "if", "then", "with", "on", "by", "be", "we", "are", "this", "it", "as", "from", "which", "prove", "show", "theorem", "lemma", "let", "type", "instance", "inst", "fun", "there", "has", "have"];
    let mut word = String::new();
    let mut give = |w: &mut String| {
        w.make_ascii_lowercase();
        if w.len() > 1 && !EMPTY.contains(&&**w) { each(if w.len() > 4 { w.strip_suffix('s').unwrap_or(w) } else { w }) }
        w.clear();
    };
    let mut l = text.chars().peekable();
    let mut was = ' ';
    while let Some(c) = l.next() {
        let same = if c.is_ascii_lowercase() { was.is_ascii_alphabetic() } else if c.is_ascii_uppercase() { was.is_ascii_uppercase() && !l.peek().is_some_and(char::is_ascii_lowercase) } else { c.is_ascii_digit() && was.is_ascii_digit() };
        if !same { give(&mut word) }
        if c.is_ascii_alphanumeric() { word.push(c) }
        else if "ℕℝℤℚℂ".contains(c) || !c.is_alphanumeric() && !c.is_whitespace() && !PLAIN.contains(c) { let mut b = [0; 4]; word += c.encode_utf8(&mut b); if c.is_ascii() { word.push(' ') } give(&mut word) }
        was = c;
    }
    give(&mut word);
}
fn english(s: &str) -> bool {
    let (all, marked) = s.chars().filter(|c| c.is_alphabetic()).fold((0, 0), |(a, m), c| (a + 1, m + matches!(c, '\u{c0}'..='\u{24f}' | '\u{1e00}'..='\u{1eff}') as usize));
    marked * 30 <= all
}
pub fn related(problem: &str, statement: &str) -> Vec<String> { rank(&index().unwrap_or_default(), problem, statement) }
fn rank(all: &str, problem: &str, statement: &str) -> Vec<String> {
    let mut asked: Vec<(String, f64)> = vec![];
    for s in [statement, if english(problem) { problem } else { "" }] { pieces(s, &mut |w| match asked.iter_mut().find(|a| a.0 == w) { Some(a) => a.1 = 2f64.sqrt(), None => asked.push((w.into(), 1.0)) }) }
    if asked.is_empty() || all.is_empty() { return vec![] }
    let at: HashMap<&str, usize> = asked.iter().enumerate().map(|(i, a)| (&*a.0, i)).collect();
    let rows: Vec<&str> = all.lines().collect();
    let read = |row: &&str| {
        let (mut size, mut hits) = (0.0, vec![]);
        let mut add = |s: &str, times: f64| pieces(s, &mut |w| { size += times; if let Some(&i) = at.get(w) { match hits.iter_mut().find(|h: &&mut (usize, f64)| h.0 == i) { Some(h) => h.1 += times, None => hits.push((i, times)) } } });
        let mut parts = row.split('\t');
        let line = parts.next().unwrap_or("");
        let mut line = line.rsplit_once(" [").map_or(line, |l| l.0).splitn(3, ' ').skip(1);
        add(line.next().unwrap_or(""), 2.0);
        add(line.next().unwrap_or(""), 1.0);
        add(parts.next().unwrap_or(""), 1.0);
        (size, hits)
    };
    let seen: Vec<(f64, Vec<(usize, f64)>)> = std::thread::scope(|s| {
        let l: Vec<_> = rows.chunks(rows.len().div_ceil(threads())).map(|c| s.spawn(move || c.iter().map(read).collect::<Vec<_>>())).collect();
        l.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    if seen.len() != rows.len() { return vec![] }
    let count = rows.len() as f64;
    let mean = (seen.iter().map(|s| s.0).sum::<f64>() / count).max(1.0);
    let mut found = vec![0.0; asked.len()];
    for (_, h) in &seen { for (i, _) in h { found[*i] += 1.0 } }
    let worth: Vec<f64> = found.iter().zip(&asked).map(|(n, a)| a.1 * (1.0 + (count - n + 0.5) / (n + 0.5)).ln()).collect();
    let score: Vec<f64> = seen.iter().map(|(size, h)| h.iter().map(|(i, n)| worth[*i] * n * 2.2 / (n + 1.2 * (0.4 + 0.6 * size / mean))).sum()).collect();
    let uses = |i: usize| rows[i].rsplit('\t').next().unwrap_or("").split(' ').filter_map(|n| n.parse::<usize>().ok()).filter(|n| *n < rows.len());
    let mut times = vec![0; rows.len()];
    for i in 0..rows.len() { for n in uses(i) { times[n] += 1 } }
    let lemma = |i: usize| rows[i].starts_with("theorem ") || rows[i].starts_with("lemma ");
    let fair = |i: usize| lemma(i) && times[i] < COMMON;
    let best = |score: &[f64], most: usize, keep: &dyn Fn(usize) -> bool| { let mut l: Vec<usize> = (0..score.len()).filter(|i| score[*i] > 0.0 && keep(*i)).collect(); l.sort_by(|a, b| score[*b].total_cmp(&score[*a])); l.truncate(most); l };
    let near = best(&score, NEAR, &|_| true);
    let mut lent = vec![0.0; rows.len()];
    for &i in &near {
        let l: Vec<usize> = uses(i).collect();
        for &n in &l { lent[n] += (score[i] / score[near[0]]).powi(4) / (l.len() as f64).powf(0.3) }
    }
    let mut sum: HashMap<usize, f64> = HashMap::new();
    for l in [best(&score, DEEP, &lemma), best(&lent, DEEP, &fair)] { for (n, i) in l.into_iter().enumerate() { *sum.entry(i).or_default() += 1.0 / (20 + n) as f64 } }
    let mut l: Vec<(usize, f64)> = sum.into_iter().collect();
    l.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    l.into_iter().take(50).map(|x| shown(rows[x.0]).into()).collect()
}
pub fn search(q: &str, most: usize) -> Vec<String> { pick(&index().unwrap_or_default(), q, most) }
fn pick(all: &str, q: &str, most: usize) -> Vec<String> {
    let keys: Vec<String> = q.split(|c: char| c.is_whitespace() || c == ',').filter(|w| w.len() > 1).map(|w| w.to_lowercase()).collect();
    if keys.is_empty() { return vec![] }
    let mut v: Vec<(usize, &str)> = all.lines().map(shown).filter_map(|l| {
        let low = l.to_lowercase();
        let miss = keys.iter().filter(|k| !low.contains(&***k)).count();
        if miss * 2 > keys.len() { return None }
        let name = low.split_whitespace().nth(1).unwrap_or("");
        Some((miss * 1_000_000 + keys.iter().filter(|k| !name.contains(&***k)).count() * 1000 + l.len().min(999), l))
    }).collect();
    v.sort();
    let best = v.first().map_or(0, |x| x.0 / 1_000_000);
    v.retain(|x| x.0 / 1_000_000 == best);
    v.into_iter().take(most).map(|x| x.1.into()).collect()
}

#[cfg(test)]
mod tests { use super::*;
    const TEXT: &str = "@[expose] public section\nopen List\n/-! theorem not_this : x -/\nnamespace Nat\nsection Prime\n/-- Addition commutes. -/\n@[simp, norm_cast] protected theorem add_comm (a b : ℕ) :\n    a + b = b + a := by\n  simp\nend Prime\nnamespace Sub.Deep\nlemma one : 1 = 1 := rfl\ntheorem _root_.List.two : 2 = 2 := by\n  exact Nat.add_comm.trans one\nend Sub.Deep\ndef three : ℕ := 3\nend Nat\ntheorem four : 4 = 4 := by\n  rw [Nat.Sub.Deep.one, List.two]\n";
    #[test] fn indexes_names_descriptions_and_uses() {
        let o = joined(vec![(declared(TEXT, "F"), vec![])]);
        assert_eq!(o.lines().collect::<Vec<_>>(), ["theorem Nat.add_comm (a b : ℕ) : a + b = b + a [F]\tAddition commutes.\t", "lemma Nat.Sub.Deep.one : 1 = 1 [F]\t\t", "theorem List.two : 2 = 2 [F]\t\t", "def Nat.three : ℕ [F]\t\t", "theorem four : 4 = 4 [F]\t\t1 2"]);
        assert_eq!(pick(&o, "nat add", 5), ["theorem Nat.add_comm (a b : ℕ) : a + b = b + a [F]"]);
    }
    #[test] fn finds_names_through_spaces_and_open() {
        let o = joined(vec![(declared("namespace A.B\ntheorem x_y : p := rfl\ntheorem z : q := x_y\nend A.B\ntheorem w : r := x_y\n", "F"), vec!["A.B".into()])]);
        assert!(o.lines().skip(1).all(|l| l.ends_with("\t0")), "{o}");
    }
    #[test] fn cuts_text_into_pieces() {
        let cut = |s: &str| { let mut o = vec![]; pieces(s, &mut |w| o.push(w.trim().to_string())); o };
        assert_eq!(cut("Nat.exists_infinite_primes ContinuousOn HTTPServer (h2 : ∑ x, ‖x‖ ≤ 12)"), ["nat", "exist", "infinite", "prime", "continuou", "http", "server", "∑", "‖", "‖", "≤", "12"]);
        assert!(english("Prove Erdős' theorem about primes in short intervals") && !english("Chứng minh rằng có vô số số nguyên tố"));
    }
    #[test] fn borrows_from_similar_proofs() {
        let rows = ["theorem gold_step : x = y [F]\t\t", "theorem Real.sqrt_irrational (p : ℕ) : Irrational (sqrt p) [F]\t\t0", "theorem other_thing : u = v [F]\t\t", "def Irrational : Prop [F]\t\t"].join("\n");
        let r = rank(&rows, "", "(q : ℕ) : Irrational (sqrt q)");
        assert!(r.contains(&"theorem gold_step : x = y [F]".to_string()) && r.iter().any(|x| x.contains("sqrt_irrational")) && r.len() == 2, "{r:?}");
        assert!(rank("", "", "x_y").is_empty() && rank(&rows, "", "").is_empty());
        let busy = format!("{rows}\n{}", (0..COMMON).map(|i| format!("theorem t{i} : a = b [F]\t\t0\n")).collect::<String>());
        assert!(!rank(&busy, "", "(q : ℕ) : Irrational (sqrt q)").iter().any(|x| x.contains("gold_step")));
    }
}
