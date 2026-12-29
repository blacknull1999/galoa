use super::lean::tokens;

#[derive(Clone, Debug, PartialEq)] pub struct Edit { pub from: usize, pub to: usize, pub new: Vec<String>, pub gain: usize }
pub const ENDS: [&str; 14] = ["rfl", "assumption", "ring", "omega", "positivity", "fun_prop", "gcongr", "simp", "linarith", "grind", "norm_num", "simp_all", "nlinarith", "aesop"];
const WIDE: usize = 100;
const LISTS: [&str; 8] = ["simp", "rw", "nlinarith", "linarith", "grind", "simpa", "simp_all", "field_simp"];

fn far(s: &str) -> usize { s.chars().take_while(|c| *c == ' ').count() }
fn wordy(c: char) -> bool { c.is_alphanumeric() || matches!(c, '_' | '\'' | '!' | '?') }
fn size(l: &[String]) -> usize { tokens(&l.join("\n")) }
fn opens(s: &str) -> bool { let s = s.trim_end(); s.ends_with("=>") || s.trim_start() == "·" || s.trim_start() == "by" || s.ends_with(" by") || s.ends_with("(by") }
fn tied(s: &str) -> bool { let s = s.trim_start(); ["|", "<;>", ")", "]", "⟩", "}", "else ", "at ", "using ", "--"].iter().any(|k| s.starts_with(k)) }

pub fn lines(body: &str) -> Vec<String> {
    let mut o = vec![];
    for l in body.lines().filter(|l| !l.trim().is_empty()) {
        let (mut l, mut d) = (l.to_string(), far(l));
        while let Some(r) = l.trim_start().strip_prefix("· ").map(|r| r.trim_start().to_string()) {
            o.push(format!("{}·", " ".repeat(d)));
            d += 2;
            l = format!("{}{r}", " ".repeat(d));
        }
        o.push(l);
    }
    o
}
pub fn text(l: &[String]) -> String {
    let mut o: Vec<String> = vec![];
    for x in l {
        match o.last_mut().filter(|p| p.trim_start().ends_with('·') && p.trim_start().chars().all(|c| c == '·' || c == ' ') && far(x) == p.chars().count() + 1) { Some(p) => { p.push(' '); p.push_str(x.trim_start()) } None => o.push(x.clone()) }
    }
    o.iter().map(|l| wrap(l)).collect::<Vec<_>>().join("\n")
}
fn wrap(l: &str) -> String {
    if l.chars().count() <= WIDE { return l.into() }
    let t = l.trim_start_matches([' ', '·']);
    let pad = " ".repeat(l.chars().count() - t.chars().count() + 4);
    let (mut o, mut from, mut last, mut held, mut wide) = (String::new(), 0, None, vec![false], 0);
    for (i, c) in l.char_indices().skip(pad.len() - 4) {
        match c {
            '(' | '[' | '{' | '⟨' | '⦃' => held.push(false),
            ')' | ']' | '}' | '⟩' | '⦄' if held.len() > 1 => { held.pop(); }
            ' ' if l[..i].ends_with(" by") || l[..i].ends_with("(by") || l[..i].ends_with("⟨by") => *held.last_mut().unwrap() = true,
            ' ' if !held.last().unwrap() => last = Some(i),
            _ => {}
        }
        wide += 1;
        if wide + pad.len() > WIDE { if let Some(k) = last.take() { o += &l[from..k]; o += "\n"; o += &pad; from = k + 1; wide = l.get(from..i).map_or(0, |x| x.chars().count()) } }
    }
    o + &l[from..]
}
pub fn casts(s: &str) -> Vec<(usize, usize, usize, String)> {
    let (mut o, mut deep) = (vec![], 0);
    for (i, c) in s.char_indices() {
        if let Some((z, k)) = Some(i).filter(|_| c == '(').and_then(|_| { let z = find(s, ")", i + 1)?; Some((z, find(&s[..z], ":", i + 1).filter(|k| !s[k + 1..].starts_with('='))?)) }) {
            let x = s[i + 1..k].trim();
            let whole = x.chars().all(|c| wordy(c) || c == '.') || x.strip_prefix("!₂[").is_some_and(|r| find(r, "]", 0) == Some(r.len() - 1));
            if !x.is_empty() { o.push((i, z + 1, deep, if whole { x.into() } else { format!("({x})") })) }
        }
        match c { '(' | '[' | '{' | '⟨' | '⦃' => deep += 1, ')' | ']' | '}' | '⟩' | '⦄' if deep > 0 => deep -= 1, _ => {} }
    }
    o
}
pub fn colon(s: &str) -> Option<usize> { find(s, ":", 0) }
pub struct Twin { pub name: String, pub says: String, pub at: Vec<(usize, Edit)> }
pub fn twins(all: &[&[String]]) -> Vec<Twin> {
    let mut seen: Vec<(String, Twin, usize)> = vec![];
    for (w, l) in all.iter().enumerate() {
        for (from, to) in blocks(l).into_iter().flatten() {
            let s = l[from..to].join("\n");
            let Some((name, at, _)) = typed(&s) else { continue };
            let d = far(&l[from]);
            let says = s[at..].lines().enumerate().map(|(i, x)| if i == 0 { x } else { x.get(d..).unwrap_or(x.trim_start()) }).collect::<Vec<_>>().join("\n");
            let key = says.split_whitespace().collect::<Vec<_>>().join(" ");
            let e = (w, Edit { from, to, new: vec![], gain: size(&l[from..to]) });
            match seen.iter_mut().find(|x| x.0 == key) { Some(x) => x.1.at.push(e), None => { let n = tokens(&says); seen.push((key, Twin { name, says, at: vec![e] }, n)) } }
        }
    }
    seen.retain(|(_, t, n)| (t.at.len() - 1) * n > 4 * t.at.len() + 4);
    seen.sort_by_key(|x| std::cmp::Reverse(x.2));
    let mut o: Vec<Twin> = vec![];
    for (_, t, _) in seen { if t.at.iter().all(|(w, e)| o.iter().flat_map(|x| &x.at).all(|(v, x)| v != w || e.to <= x.from || x.to <= e.from)) { o.push(t) } }
    o
}
pub fn blocks(l: &[String]) -> Vec<Vec<(usize, usize)>> {
    let mut o = vec![];
    for i in 0..l.len() {
        if i > 0 && !(opens(&l[i - 1]) && far(&l[i]) > far(&l[i - 1])) || tied(&l[i]) { continue }
        let d = far(&l[i]);
        let (mut at, mut b) = (vec![i], i + 1);
        while b < l.len() && far(&l[b]) >= d { if far(&l[b]) == d && !tied(&l[b]) { at.push(b) } b += 1 }
        o.push(at.iter().enumerate().map(|(k, &a)| (a, at.get(k + 1).copied().unwrap_or(b))).collect());
    }
    o
}
fn find(s: &str, what: &str, from: usize) -> Option<usize> {
    let mut deep = 0;
    for (i, c) in s.char_indices().filter(|x| x.0 >= from) {
        if deep == 0 && s[i..].starts_with(what) { return Some(i) }
        match c { '(' | '[' | '{' | '⟨' | '⦃' => deep += 1, ')' | ']' | '}' | '⟩' | '⦄' => { deep -= 1; if deep < 0 { return None } } _ => {} }
    }
    None
}
fn uses(s: &str, name: &str) -> Vec<usize> { s.match_indices(name).map(|x| x.0).filter(|&i| !s[..i].chars().next_back().is_some_and(|c| wordy(c) || c == '.') && !s[i + name.len()..].chars().next().is_some_and(wordy)).collect() }
fn split(s: &str) -> Vec<String> {
    let (mut o, mut a) = (vec![], 0);
    while let Some(i) = find(s, ",", a) { o.push(s[a..i].trim().to_string()); a = i + 1 }
    o.push(s[a..].trim().to_string());
    o.retain(|x| !x.is_empty());
    o
}
fn list(s: &str) -> Option<(usize, usize)> {
    let word = s.trim_start().split(|c: char| !wordy(c)).next()?;
    if !LISTS.contains(&word) { return None }
    let a = find(s, "[", 0)?;
    let b = find(s, "]", a + 1)?;
    Some((a, b))
}
fn typed(s: &str) -> Option<(String, usize, usize)> {
    let r = s.trim_start().strip_prefix("have ")?;
    let at = s.len() - r.len();
    let n = r.find(|c: char| !wordy(c))?;
    let name = &r[..n];
    let set = find(s, ":=", at + n)?;
    if name.is_empty() || !s[at + n..].trim_start().starts_with(':') || s[at + n..].trim_start().starts_with(":=") { return None }
    Some((name.into(), at + n, set))
}

fn needed(l: &[String], from: usize, to: usize) -> bool {
    let s = l[from].trim_start();
    let word = s.split(' ').next().unwrap_or("");
    let end = match word { "have" | "let" | "set" | "obtain" | "intro" | "rintro" => s.find(" : ").into_iter().chain(s.find(":=")).min().unwrap_or(s.len()), _ => return false };
    let d = far(&l[from]);
    let stop = (to..l.len()).find(|&i| far(&l[i]) < d).unwrap_or(l.len());
    s[word.len()..end].split(|c: char| !wordy(c)).filter(|n| n.chars().next().is_some_and(char::is_alphabetic) && *n != "rfl").any(|n| l[to..stop].iter().any(|x| !uses(x, n).is_empty()))
}
pub fn focus(l: &[String], e: &Edit) -> Vec<String> {
    let mut hide: Vec<Edit> = vec![];
    let mut put = |from: usize, to: usize, s: &str| if from < to { hide.push(Edit { from, to, new: vec![format!("{}{s}", " ".repeat(far(&l[from])))], gain: to - from }) };
    for b in blocks(l) {
        let end = b.last().map_or(0, |x| x.1);
        for &(from, to) in &b {
            let s = l[from..to].join("\n");
            let at = if s.trim_start().starts_with("·\n") { from + 1 } else {
                let Some((_, _, set)) = typed(&s) else { continue };
                let r = s[set + 2..].trim_start();
                if !r.starts_with("by\n") { continue }
                from + s[..s.len() - r.len()].matches('\n').count() + 1
            };
            if e.to <= at || to <= e.from { put(at, to, "sorry") } else if at <= e.from && e.to <= to { put(to, end, "all_goals sorry") }
        }
    }
    let mut all = apart(&hide);
    all.retain(|h| e.to <= h.from || h.to <= e.from);
    all.push(e);
    apply(l, &all)
}
pub fn key(l: &[String], e: &Edit) -> String { format!("{}\0{}", l[e.from..e.to].join("\n"), e.new.join("\n")) }
pub fn edits(l: &[String]) -> Vec<Edit> {
    let mut o: Vec<Edit> = vec![];
    let mut put = |from: usize, to: usize, new: Vec<String>| { let (a, b) = (size(&l[from..to]), size(&new)); if b < a { let e = Edit { from, to, new, gain: a - b }; if !o.contains(&e) { o.push(e) } } };
    let flat = |a: usize, z: usize| (z == a + 1 || !(a..z).any(|i| i + 1 < z && opens(&l[i]) || i > a && l[i].trim_start().starts_with(['·', '|']))).then(|| std::iter::once(l[a].trim_end()).chain(l[a + 1..z].iter().map(|x| x.trim())).collect::<Vec<_>>().join(" "));
    for (i, s) in l.iter().enumerate() {
        let c = casts(s);
        for (a, z, _, x) in &c { put(i, i + 1, vec![format!("{}{x}{}", &s[..*a], &s[*z..])]) }
        if c.len() > 1 { let mut t = s.clone(); while let Some((a, z, _, x)) = casts(&t).into_iter().next() { t = format!("{}{x}{}", &t[..a], &t[z..]) } put(i, i + 1, vec![t]) }
    }
    for b in blocks(l) {
        for (k, &(from, to)) in b.iter().enumerate() {
            if k + 1 < b.len() && !needed(l, from, to) { put(from, to, vec![]) }
            let pad = " ".repeat(far(&l[from]));
            let s = l[from..to].join("\n");
            let make = |s: String| s.lines().map(String::from).collect::<Vec<_>>();
            if let Some((name, at, set)) = typed(&s) {
                let e = s[set + 2..].trim_start();
                if !e.starts_with("by") && !e.starts_with("fun") && !e.starts_with('⟨') { put(from, to, make(format!("{} {}", &s[..at], &s[set..]))) }
                if name == "this" { put(from, to, make(format!("{pad}have{}", &s[at..]))) }
            }
            if let Some(s) = flat(from, to) {
                let t = s.trim();
                if let Some(r) = t.strip_prefix("have ") { if let Some((n, e)) = r.split_once(" := ").filter(|x| x.0.chars().all(wordy) && !x.1.starts_with("by") && !x.1.starts_with("fun")) {
                    let stop = (to..l.len()).find(|&i| far(&l[i]) < pad.len()).unwrap_or(l.len());
                    let hits: Vec<(usize, usize)> = (to..stop).flat_map(|i| uses(&l[i], n).into_iter().map(move |j| (i, j))).collect();
                    if let [(i, j)] = hits[..] {
                        let e = if e.chars().all(|c| wordy(c) || c == '.') { e.to_string() } else { format!("({e})") };
                        put(from, i + 1, l[to..i].iter().cloned().chain([format!("{}{e}{}", &l[i][..j], &l[i][j + n.len()..])]).collect());
                    } else if let Some(&(z, _)) = hits.last().filter(|_| e.chars().all(|c| wordy(c) || c == '.')) {
                        put(from, z + 1, l[to..=z].iter().map(|x| { let mut x = x.clone(); for j in uses(&x, n).into_iter().rev() { x.replace_range(j..j + n.len(), e) } x }).collect());
                    }
                } }
                if let Some((a, z)) = list(&s) {
                    let items = split(&s[a + 1..z]);
                    if s.contains("simp only") { put(from, to, vec![format!("{}{}", s[..a].replacen("simp only", "simp", 1).trim_end(), &s[z + 1..])]) }
                    for i in 0..items.len() {
                        let rest: Vec<&str> = items.iter().enumerate().filter(|x| x.0 != i).map(|x| x.1.as_str()).collect();
                        if !rest.is_empty() { put(from, to, vec![format!("{}[{}]{}", &s[..a], rest.join(", "), &s[z + 1..])]) } else if !t.starts_with("rw") { put(from, to, vec![format!("{}{}", s[..a].replacen(" only", "", 1).trim_end(), &s[z + 1..])]) }
                    }
                }
                if let Some((d, v)) = b.get(k + 1).and_then(|x| Some((x.1, flat(x.0, x.1)?))) {
                    let u = v.trim();
                    if let (Some((a, z)), Some((e, f))) = (list(&s).filter(|_| t.starts_with("rw")), list(&v).filter(|_| u.starts_with("rw"))) { if s[z + 1..] == v[f + 1..] { put(from, d, vec![format!("{}[{}, {}]{}", &s[..a], &s[a + 1..z], &v[e + 1..f], &s[z + 1..])]) } }
                    if let (Some(x), Some(y)) = (t.strip_prefix("intro "), u.strip_prefix("intro ")) { put(from, d, vec![format!("{pad}intro {x} {y}")]) }
                    if let Some(h) = u.strip_prefix("exact ") {
                        if t.starts_with("rw [") && !t.contains(" at ") && h.chars().all(wordy) { put(from, d, vec![format!("{pad}rwa{}", &t[2..])]) }
                    }
                }
            }
            if let Some((a, _)) = s.split_once('\n').filter(|x| x.0.trim_end().ends_with(" by") || x.0.trim_end().ends_with(":= by")) {
                if to == from + 2 { put(from, to, vec![format!("{} {}", a.trim_end(), l[from + 1].trim_start())]) }
            }
        }
    }
    o
}
pub fn tail(l: &[String], b: &[(usize, usize)], k: usize, end: &str) -> Option<Edit> {
    let (from, to) = (b.get(k)?.0, b.last()?.1);
    let new = vec![format!("{}{end}", " ".repeat(far(&l[from])))];
    let (a, z) = (size(&l[from..to]), 1);
    (a > z + 2).then(|| Edit { from, to, new, gain: a - z })
}
pub fn apply(l: &[String], e: &[&Edit]) -> Vec<String> {
    let mut e = e.to_vec();
    e.sort_by_key(|x| std::cmp::Reverse(x.from));
    let mut o = l.to_vec();
    for x in e { o.splice(x.from..x.to, x.new.iter().cloned()); }
    o
}
pub fn apart(l: &[Edit]) -> Vec<&Edit> {
    let mut v: Vec<&Edit> = l.iter().collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.gain));
    let mut o: Vec<&Edit> = vec![];
    for e in v { if o.iter().all(|x| e.to <= x.from || x.to <= e.from) { o.push(e) } }
    o
}
#[cfg(test)]
mod tests { use super::*;
    const T: &str = "  have h : a = b := foo x\n  have k : b = c := by\n    simp only [p, q]\n    ring\n  rw [h]\n  rw [k]\n  constructor\n  · intro x\n    intro y\n    exact h\n  · simp [z]\n    exact k";
    #[test] fn cuts_a_proof_into_steps() {
        let l = lines(T);
        assert_eq!(text(&l), T);
        let b = blocks(&l);
        assert_eq!(b.iter().map(Vec::len).collect::<Vec<_>>(), [7, 2, 3, 2]);
        assert_eq!(blocks(&lines("  induction n with\n  | zero => simp\n  | succ n ih =>\n    rw [ih]\n    ring")).iter().map(Vec::len).collect::<Vec<_>>(), [1, 2]);
    }
    #[test] fn proposes_shorter_steps() {
        let l = lines(T);
        let all: Vec<String> = edits(&l).iter().map(|e| text(&apply(&l, &[e]))).collect();
        for s in ["have h := foo x", "rw [h, k]", "intro x y", "    simp\n    ring", "simp only [q]"] { assert!(all.iter().any(|t| t.contains(s)), "{s}") }
        assert!(all.iter().all(|t| tokens(t) < tokens(T)));
        let one = lines("  have h := foo x\n  exact bar h");
        assert!(edits(&one).iter().any(|e| text(&apply(&one, &[e])) == "  exact bar (foo x)"));
        let two = lines("  have h := foo x\n  exact bar h h");
        assert!(!edits(&two).iter().any(|e| text(&apply(&two, &[e])).contains("(foo x)")));
    }
    #[test] fn drops_types_and_new_names() {
        let c = casts(" (n : ℕ) : (n : ℝ) / (2 * (n : ℝ)) ≤ (a + 1 : ℝ)");
        assert_eq!(c.iter().map(|x| (x.2, &*x.3)).collect::<Vec<_>>(), [(0, "n"), (0, "n"), (1, "n"), (0, "(a + 1)")]);
        assert_eq!(casts("f (!₂[a, b] : Plane)")[0].3, "!₂[a, b]");
        let l = lines("  have h1 := hx\n  have h2 : (n : ℝ) ≤ 1 := foo h1\n    h1.le");
        let all: Vec<String> = edits(&l).iter().map(|e| text(&apply(&l, &[e]))).collect();
        assert!(all.iter().any(|t| t == "  have h2 : (n : ℝ) ≤ 1 := foo hx\n    hx.le") && all.iter().any(|t| t.contains("h2 : n ≤ 1")) && all.iter().any(|t| t.contains("have h2 := foo h1\n    h1.le")), "{all:?}");
    }
    #[test] fn finds_the_same_step_in_two_proofs() {
        let (a, b) = (lines("  have hc : IsClosed square := by\n    rw [h]\n    exact foo bar baz\n  exact hc"), lines("  intro x\n  · have k : IsClosed square := by\n      rw [h]\n      exact foo bar baz\n    simp"));
        let t = twins(&[&a, &b]);
        assert!(t.len() == 1 && t[0].name == "hc" && t[0].at.len() == 2 && t[0].says == " : IsClosed square := by\n  rw [h]\n  exact foo bar baz");
        assert!(twins(&[&a]).is_empty());
    }
    #[test] fn wraps_long_lines() {
        for n in 80..110 { let l = format!("  {} b c", "a".repeat(n)); assert!(wrap(&l).split_whitespace().eq(l.split_whitespace())); }
        let l = format!("  · exact foo {} (by simp {})", "abc ".repeat(24).trim_end(), "xyz ".repeat(6).trim_end());
        let w = wrap(&l);
        assert!(w.lines().count() == 2 && w.lines().all(|x| x.chars().count() <= 130) && w.split_whitespace().eq(l.split_whitespace()) && w.lines().nth(1).unwrap().starts_with("        "));
    }
    #[test] fn looks_only_at_the_part_that_changes() {
        let l = lines("  have a : p := by\n    simp\n    ring\n  have b : q := by\n    intro x\n    ring\n  constructor\n  · simp\n    rfl\n  · exact b");
        let cut = |n: usize| text(&focus(&l, &Edit { from: n, to: n + 1, new: vec![], gain: 1 }));
        assert_eq!(cut(4), "  have a : p := by\n    sorry\n  have b : q := by\n    ring\n  all_goals sorry");
        assert_eq!(cut(8), "  have a : p := by\n    sorry\n  have b : q := by\n    sorry\n  constructor\n  · rfl\n  all_goals sorry");
        assert_eq!(cut(6), "  have a : p := by\n    sorry\n  have b : q := by\n    sorry\n  · sorry\n  · sorry");
    }
    #[test] fn closes_a_block_early() {
        let l = lines(T);
        let b = blocks(&l);
        assert!(text(&apply(&l, &[&tail(&l, &b[1], 0, "grind").unwrap()])).contains("by\n    grind\n  rw"));
        let e = edits(&l);
        let a = apart(&e);
        assert!(a.len() > 1 && a.iter().enumerate().all(|(i, x)| a[..i].iter().all(|y| x.to <= y.from || y.to <= x.from)));
    }
}
