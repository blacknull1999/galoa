use super::{agent, ai, beat, chat::Room, elsewhere, flow::{self, clean, read, write, Run}, log, project::{self, links, Card, Text}, prompts, rest, store, Hub};
use std::sync::Arc;
type Res<T> = Result<T, String>;

impl Run {
    pub fn turn(&self, lang: usize) -> Res<()> {
        let p = self.get();
        let (name, mut veil) = (prompts::LANGS[lang.min(3)], Veil::default());
        let from = veil.hide(&write(&p.text, &p.goal));
        let one = |x: &str| self.piece(x, &veil, name);
        let one = &one;
        let to: Vec<Res<String>> = std::thread::scope(|s| split(&from).into_iter().map(|x| s.spawn(move || one(x))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap_or_else(|_| Err("CRASH".into()))).collect());
        let to = to.into_iter().collect::<Res<Vec<_>>>()?.join("\n");
        let t = read(&veil.show(&to)?, &p.goal);
        mirrors(&p.text, &t)?;
        if self.stop.on() { return Err("STOPPED".into()) }
        self.edit(|q| if q.text == p.text { q.keep(lang, t) });
        Ok(())
    }
    fn piece(&self, from: &str, veil: &Veil, lang: &str) -> Res<String> {
        let good = |s: &str| { let s = s[s.find('<').unwrap_or(0)..].trim(); veil.fits(from, s)?; Ok(s.to_string()) };
        let mut to = self.press(self.clerk(), "Writer", prompts::TURN, &prompts::turn(from, lang), "low", 3, &good)?.ok_or("SHAPE")?;
        let good = |s: &str| if s.contains("</fix>") || s.trim().trim_matches(['*', '.']) == "OK" { Ok(fixes(s)) } else { Err("SHAPE".to_string()) };
        let (mut asked, mut used) = (0, 0);
        for turn in 0..ROUNDS {
            let bad = odd(from, &to);
            if turn > 0 && !bad.iter().any(|b| b.hard) || self.stop.on() { break }
            let says = bad.iter().map(|b| b.says.clone()).collect::<Vec<_>>().join("\n");
            let some = |k: usize| { let mut l: Vec<&str> = bad.iter().filter(|b| b.hard).map(|b| if k == 0 { &*b.from } else { &*b.to }).collect(); l.dedup(); l.join("\n\n") };
            let ask = if turn == 0 { prompts::proof(from, &to, &says, lang) } else { prompts::proof(&some(0), &some(1), &says, lang) };
            let l = self.press(if turn + 1 < ROUNDS { self.clerk() } else { self.brain() }, "Reviewer", prompts::PROOF, &ask, "low", 1, &good).unwrap_or_else(|e| { log::add("translate", &format!("review: {e}")); None }).unwrap_or_default();
            let (next, n) = mend(from, to, veil, &l);
            (to, asked, used) = (next, asked + l.len(), used + n);
        }
        let left = odd(from, &to);
        log::add("translate", &format!("review: {asked} corrections, {used} used; {} formulas out of place, {} signs in the words differ", left.iter().filter(|b| b.hard).count(), left.iter().filter(|b| !b.hard).count()));
        Ok(to)
    }
}
impl Hub {
    pub fn turn(&self, room: Arc<Room>, lang: usize) {
        let p = room.get();
        if p.stage < project::STAGES || p.text.title.is_empty() || p.version(lang).is_some() || p.turns.iter().any(|t| t.0 == lang && t.1.is_empty()) { return }
        room.edit(|p| { p.turns.retain(|t| t.0 != lang); p.turns.push((lang, String::new())) });
        let stop = ai::Stop::default();
        { let mut l = self.live.lock().unwrap_or_else(|e| e.into_inner()); if l.contains_key(&p.id) || room.gone() { return } if elsewhere(&p.id) { drop(l); room.edit(|p| { p.turns.retain(|t| t.0 != lang); p.turns.push((lang, "ELSEWHERE".into())) }); return } beat(&p.id); l.insert(p.id.clone(), (stop.clone(), agent::Mail::default())); }
        let live = self.live.clone();
        std::thread::spawn(move || {
            let next = |r: &Room| r.get().turns.iter().find(|t| t.1.is_empty()).map(|t| t.0);
            loop {
                while let Some(lang) = next(&room) {
                    let r = flow::Run { ais: ai::Ai::clerks(ai::Ai::all(&store::load("ai.json"))), down: Default::default(), room: room.clone(), stop: stop.clone(), mail: Default::default(), next: Default::default() };
                    let e = if stop.on() { Err("STOPPED".into()) } else { std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.turn(lang))).unwrap_or_else(|_| Err("CRASH".into())) };
                    if let Err(e) = &e { log::add("translate", e) }
                    room.edit(|p| { p.turns.retain(|t| t.0 != lang); if let Err(e) = e { p.say("Writer", "", &e); p.turns.push((lang, e)) } });
                }
                let mut l = live.lock().unwrap_or_else(|e| e.into_inner());
                if next(&room).is_none() { l.remove(&p.id); drop(l); rest(&p.id); return }
            }
        });
    }
    pub fn clear(&self, room: &Room) { let p = room.get(); if p.turns.iter().any(|t| t.1.is_empty()) { self.halt(&p.id); self.rest(&p.id) } }
}
fn fixes(s: &str) -> Vec<(String, String)> {
    let part = |s: &str, k: &str| -> Option<String> { Some(s.split_once(&format!("<{k}>"))?.1.split_once(&format!("</{k}>"))?.0.trim().to_string()) };
    s.split("<fix>").skip(1).filter_map(|x| { let x = x.split_once("</fix>")?.0; Some((part(x, "old")?, part(x, "new")?)) }).filter(|x| !x.0.is_empty() && x.0 != x.1).collect()
}
const PIECE: usize = 3_500;
fn split(s: &str) -> Vec<&str> {
    let n = (s.len() / PIECE).clamp(1, 6);
    let ends: Vec<usize> = TAGS.iter().flat_map(|k| { let k = format!("</{k}>"); s.match_indices(&k).map(|x| x.0 + x.1.len()).collect::<Vec<_>>() }).collect();
    let mut cuts: Vec<usize> = (1..n).filter_map(|i| ends.iter().copied().filter(|e| !s[*e..].trim().is_empty()).min_by_key(|e| e.abs_diff(s.len() * i / n))).collect();
    cuts.sort_unstable(); cuts.dedup();
    let mut at = 0;
    cuts.into_iter().chain([s.len()]).map(|c| { let x = s[at..c].trim(); at = c; x }).collect()
}
fn frame(s: &str) -> (Vec<String>, Vec<String>, usize) {
    let tags = s.match_indices('<').filter_map(|(i, _)| { let r = &s[i + 1..]; let w = r.trim_start_matches('/'); TAGS.iter().find(|k| w.strip_prefix(**k).is_some_and(|t| t.starts_with(['>', ' '])))?; let r = &r[..r.find('>')?]; Some(match r.split_once(" title=\"") { Some((a, b)) => format!("{a} {}", b.trim_end_matches('"').is_empty()), None => r.into() }) }).collect();
    let mut ends: Vec<String> = links(s).iter().map(|l| l.0.to_string()).collect();
    ends.sort_unstable();
    (tags, ends, s.lines().filter(|l| l.trim() == "---").count())
}
const ROUNDS: usize = 3;
fn mend(from: &str, mut to: String, veil: &Veil, l: &[(String, String)]) -> (String, usize) {
    let off = |t: &str| odd(from, t).iter().fold((0, 0), |o, b| if b.hard { (o.0 + b.by, o.1) } else { (o.0, o.1 + b.by) });
    let mut n = 0;
    for (old, new) in l {
        if to.matches(old.as_str()).count() != 1 { continue }
        let next = to.replacen(old.as_str(), new, 1);
        if veil.fits(from, &next).is_ok() && off(&next) <= off(&to) { (to, n) = (next, n + 1) }
    }
    (to, n)
}
struct Odd { says: String, from: String, to: String, by: usize, hard: bool }
fn blocks(s: &str) -> Vec<(String, &str)> {
    let mut ends: Vec<usize> = TAGS.iter().flat_map(|k| s.match_indices(&format!("</{k}>")).map(|x| x.0).collect::<Vec<_>>()).collect();
    ends.sort_unstable();
    let mut at = 0;
    ends.into_iter().map(|e| { let x = s[at..e].find('>').map_or("", |i| &s[at + i + 1..e]); let head = s[at..e].find('<').map_or("", |i| s[at + i + 1..e].split('>').next().unwrap_or("")); at = e + s[e..].find('>').map_or(0, |i| i + 1); (head.split(" title=").next().unwrap_or("").to_string(), x) }).collect()
}
fn odd(from: &str, to: &str) -> Vec<Odd> {
    let marks = |s: &str| -> Vec<String> { let (mut l, mut r) = (vec![], s); while let Some(i) = r.find('#') { r = &r[i + 1..]; let n = r.bytes().take_while(u8::is_ascii_digit).count(); if n > 0 && r[n..].starts_with('#') { l.push(format!("#{}#", &r[..n])); r = &r[n + 1..] } } l.sort_unstable(); l };
    let mut o = vec![];
    for ((name, x), (_, y)) in blocks(from).into_iter().zip(blocks(to)) {
        let lines = |s: &str| s.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect::<Vec<_>>();
        let (l, m) = (lines(x), lines(y));
        let pairs: Vec<(String, String)> = if l.len() == m.len() { l.into_iter().zip(m).collect() } else { vec![(x.into(), y.into())] };
        for (x, y) in pairs {
            let mut all: Vec<(String, usize, usize)> = { let (p, q) = (marks(&x), marks(&y)); let mut k: Vec<&String> = p.iter().chain(&q).collect(); k.sort_unstable(); k.dedup(); k.into_iter().map(|k| (k.clone(), p.iter().filter(|z| *z == k).count(), q.iter().filter(|z| *z == k).count())).collect() };
            all.extend("=<>≤≥≠≈≡∣∤∈∉⊆⊂∪∩∅∑∏∫√∞↦∀∃+×⌊⌋⌈⌉".chars().map(|c| (c.to_string(), x.matches(c).count(), y.matches(c).count())));
            for (k, n, m) in all { if n != m { o.push(Odd { says: format!("{name}: `{k}` occurs {n} times in the original and {m} times in the translation of the line that begins \"{}\"", y.chars().take(40).collect::<String>()), from: x.clone(), to: y.clone(), by: n.abs_diff(m), hard: k.starts_with('#') }) } }
        }
    }
    o
}
#[derive(Default)] struct Veil { list: Vec<String> }
const SIGNS: &str = "=<>≤≥≠≈≡∣∤∈∉⊆⊂∪∩∅∑∏∫√∞↦→∀∃+−×·∘/^_|⌊⌋⌈⌉∂⋯…";
const NAMES: [&str; 14] = ["max", "min", "sup", "inf", "sin", "cos", "tan", "log", "exp", "gcd", "round", "dim", "diam", "mod"];
const SHORT: [&str; 20] = ["is", "if", "or", "so", "by", "to", "of", "in", "on", "at", "an", "as", "be", "we", "it", "no", "do", "th", "nd", "st"];
const TAGS: [&str; 7] = ["title", "abstract", "problem", "theorem", "def", "lemma", "proof"];
const LEAST: usize = 8;
fn bond(c: char) -> bool { "=<>≤≥≠≈≡∈∉⊆⊂".contains(c) }
fn kind(w: &str) -> (bool, bool) {
    if w.chars().all(|c| c == '-' || !c.is_alphanumeric() && !SIGNS.contains(c)) { return (false, false) }
    let math = w.split(|c: char| !c.is_alphabetic()).all(|r| { let mut c = r.chars(); match (c.next(), c.next()) { (None, _) => true, (Some(x), None) => x.is_ascii() || matches!(x, 'α'..='ω' | 'Α'..='Ω' | 'ℂ'..='ℤ') || x as u32 > 0x1D3FF, _ => NAMES.contains(&r) || r.chars().all(|x| matches!(x, 'ₐ'..='ₜ')) || r.len() == 2 && w.contains(['(', '/', '_', '^', '|']) && r.bytes().all(|b| b.is_ascii_lowercase()) && !SHORT.contains(&r) } });
    (math, math && w.chars().any(|c| SIGNS.contains(c)))
}
impl Veil {
    fn fits(&self, from: &str, to: &str) -> Res<()> { clean(&self.show(to)?)?; if frame(from) != frame(to) { return Err("a tag, a title, a [[name|phrase]] link or a `---` line is missing or changed".into()) } Ok(()) }
    fn mark(&mut self, s: &str) -> String { let i = self.list.iter().position(|x| x == s).unwrap_or_else(|| { self.list.push(s.into()); self.list.len() - 1 }); format!("#{}#", i + 1) }
    fn hide(&mut self, s: &str) -> String {
        let (mut o, mut r) = (String::new(), s);
        while !r.is_empty() {
            let tag = |i: &usize| { let t = r[i + 1..].trim_start_matches('/'); TAGS.iter().any(|k| t.strip_prefix(k).is_some_and(|t| t.starts_with(['>', ' ']))) };
            let next = [r.match_indices('<').map(|x| x.0).find(tag), r.find("[["), r.find("]]")].into_iter().flatten().min().unwrap_or(r.len());
            o += &self.plain(&r[..next]);
            r = &r[next..];
            if r.starts_with('<') { let n = r.find('>').map_or(r.len(), |i| i + 1); o += &r[..n]; r = &r[n..] }
            else if r.starts_with("]]") { o += "]]"; r = &r[2..] }
            else if let Some(x) = r.strip_prefix("[[") { let n = x.find(['|', ']']).unwrap_or(x.len()); o += "[["; o += &self.mark(&x[..n]); r = &x[n..]; if let Some(x) = r.strip_prefix('|') { o.push('|'); r = x } }
        }
        o
    }
    fn plain(&mut self, s: &str) -> String {
        let mut o = String::new();
        for line in s.split_inclusive('\n') {
            let mut words: Vec<(usize, usize)> = vec![];
            for (i, c) in line.char_indices() { if c.is_whitespace() { continue } match words.last_mut() { Some(w) if w.1 == i => w.1 += c.len_utf8(), _ => words.push((i, i + c.len_utf8())) } }
            let (mut at, mut i) = (0, 0);
            while i < words.len() {
                let first = i;
                let (mut strong, mut tied) = (false, false);
                while i < words.len() {
                    let w = &line[words[i].0..words[i].1];
                    let k = kind(w);
                    if !k.0 { break }
                    (strong, tied, i) = (strong || k.1, tied || w.chars().any(bond), i + 1);
                    let part = &line[words[first].0..words[i - 1].1];
                    let shut = [('(', ')'), ('[', ']'), ('{', '}')].iter().all(|p| part.matches(p.0).count() <= part.matches(p.1).count());
                    if tied && shut && w.ends_with([',', ';']) || w.ends_with('.') { break }
                }
                if i == first { i += 1; continue }
                let mut from = first;
                if matches!(&line[words[from].0..words[from].1], "a" | "A" | "I") && from + 1 < i && !line[words[from + 1].0..].starts_with(|c| SIGNS.contains(c)) { from += 1 }
                let (a, mut b) = (words[from].0, words[i - 1].1);
                loop {
                    let x = &line[a..b];
                    let open = |p: char, q: char| x.ends_with(q) && x.matches(q).count() > x.matches(p).count();
                    if !(x.ends_with([',', '.', ';', ':']) || open('(', ')') || open('[', ']')) { break }
                    b -= 1;
                }
                if !strong || b - a < LEAST { continue }
                o += &line[at..a];
                o += &self.mark(&line[a..b]);
                at = b;
            }
            o += &line[at..];
        }
        o
    }
    fn show(&self, s: &str) -> Res<String> {
        let (mut o, mut r) = (String::new(), s);
        while let Some(i) = r.find('#') {
            o += &r[..i];
            r = &r[i + 1..];
            let n = r.bytes().take_while(u8::is_ascii_digit).count();
            if n == 0 || !r[n..].starts_with('#') { o.push('#'); continue }
            o += r[..n].parse::<usize>().ok().and_then(|k| self.list.get(k.checked_sub(1)?)).ok_or(format!("there is no #{}# in the original", &r[..n]))?;
            r = &r[n + 1..];
        }
        Ok(o + r)
    }
}
fn parts(t: &Text) -> Vec<(&str, &str)> { [("abstract", &*t.subtitle), ("problem", &*t.intro)].into_iter().chain(t.cards.iter().chain(&t.proof).map(|c| (&*c.name, &*c.text))).collect() }
fn mirrors(a: &Text, b: &Text) -> Res<()> {
    let ends = |s: &str| { let mut l: Vec<String> = links(s).iter().map(|l| l.0.to_string()).collect(); l.sort_unstable(); (l, s.lines().filter(|l| l.trim() == "---").count()) };
    let named = |x: &[Card], y: &[Card]| x.len() == y.len() && x.iter().zip(y).all(|(x, y)| x.name == y.name && x.title.is_empty() == y.title.is_empty());
    if b.title.is_empty() || !named(&a.cards, &b.cards) || !named(&a.proof, &b.proof) { return Err("some tags or titles are missing or changed".into()) }
    for ((name, x), (_, y)) in parts(a).into_iter().zip(parts(b)) {
        if x.trim().is_empty() != y.trim().is_empty() { return Err(format!("{name}: the text is missing")) }
        if ends(x) != ends(y) { return Err(format!("{name}: a [[name|phrase]] link or a `---` line is missing or changed")) }
    }
    Ok(())
}
#[cfg(test)]
mod tests { use super::*;
    use super::super::{flow::tests::{fake, gpt, last}, project::{Project, STAGES}};
    use std::sync::mpsc::channel;
    #[test] fn splits_a_long_text_between_its_parts() {
        let one = |n: usize| format!("<lemma name=\"l{n}\" title=\"T\">{}</lemma>\n", "word ".repeat(300));
        let s = format!("<title>T</title>\n{}<proof>P</proof>\n", (0..12).map(one).collect::<String>());
        let l = split(&s);
        assert!(l.len() == 5 && l.iter().all(|x| x.starts_with('<') && x.ends_with('>') && x.len() < 2 * PIECE) && l.join("\n").split_whitespace().eq(s.split_whitespace()));
        assert_eq!(split("<proof>P</proof>").len(), 1);
        assert_eq!(frame("<lemma name=\"a\" title=\"One\">x [[#1#|y]]\n---\nz</lemma>"), frame("<lemma name=\"a\" title=\"Một\">u [[#1#|v]]\n---\nw</lemma>"));
        assert!(frame("<title>x</title>") != frame("<title>x"));
    }
    #[test] fn hides_formulas_from_the_translator() {
        let mut v = Veil::default();
        let s = "<lemma name=\"a1\" title=\"A map\">\n(b) For all i, j < N and a map f with |f(x) − f(y)| ≤ L·|x − y|, by [[dd_le|d_{n} ≤ 1/(2n)]], a x_{0} (see x ∈ [0, 1]) one-dimensional.\n:: max(L, 0) ≤ H^{1}(∂ f(Q)),\n---\nIf 0 ≤ s < 1, then |f(x) − f(y)| ≤ L·|x − y|. So x ∈ Q.\n</lemma>";
        let h = v.hide(s);
        assert_eq!(h, "<lemma name=\"a1\" title=\"A map\">\n(b) For all #1# and a map f with #2#, by [[#3#|#4#]], a x_{0} (see #5#) one-dimensional.\n:: #6#,\n---\nIf #7#, then #2#. So x ∈ Q.\n</lemma>", "{:?}", v.list);
        assert_eq!(v.show(&h).unwrap(), s);
        assert!(v.show("#99#").is_err() && v.show("# 3 #x#").unwrap() == "# 3 #x#");
        for s in ["", "#", "[[", "[[a", "<title", "x ≤ ", ")))) ≤ ≤ ≤ ≤", "ở ≤ ế, …… :: --- ≤≤≤≤≤≤.", "[[a|b ≤ c_{1} + 2"] { let mut v = Veil::default(); let h = v.hide(s); assert_eq!(v.show(&h).unwrap(), s) }
    }
    #[test] fn translates_with_one_question_and_checks_it() {
        let card = |t: &str, s: &str| Card { name: "goal".into(), title: t.into(), text: s.into() };
        let a = Text { title: "Sum".into(), subtitle: String::new(), intro: "Let n ≥ 1.".into(), cards: vec![card("", "For n ≥ 1 we have n + n = 2n.")], proof: vec![card("", "By [[a1|the lemma]].\n---\nDone.")] };
        let good = Text { title: "Tổng".into(), intro: "Cho n ≥ 1.".into(), cards: vec![card("", "Với n ≥ 1 ta có n + n = 2n.")], proof: vec![card("", "Theo [[a1|bổ đề]].\n---\nXong.")], ..Default::default() };
        assert_eq!(mirrors(&a, &good), Ok(()));
        let bad = |f: &dyn Fn(&mut Text)| { let mut t = good.clone(); f(&mut t); t };
        assert!(mirrors(&a, &bad(&|t| t.proof[0].text = "Theo [[a2|bổ đề]].\n---\nXong.".into())).unwrap_err().contains("link"));
        assert!(mirrors(&a, &bad(&|t| t.proof[0].text = "Theo [[a1|bổ đề]]. Xong.".into())).is_err() && mirrors(&a, &bad(&|t| t.intro.clear())).is_err() && mirrors(&a, &bad(&|t| { t.cards.clear(); })).is_err());
        let off = bad(&|t| t.cards[0].text = "Với n > 1 ta có n + n = 2n.".into());
        assert!(mirrors(&a, &off).is_ok());
        let (from, wrong, fix) = (write(&a, "goal"), write(&off, "goal"), |x: &str, y: &str| (x.to_string(), y.to_string()));
        assert!(odd(&from, &write(&good, "goal")).is_empty() && odd(&from, &wrong).len() == 2);
        assert_eq!(mend(&from, wrong, &Veil::default(), &[fix("Với n > 1", "Với n ≥ 1"), fix("Cho n ≥ 1", "Cho n > 1")]), (write(&good, "goal"), 1));
        let l = odd("<problem>By #1# and #2#.\n\nThen #1#.</problem><proof>P.</proof>", "<problem>#2# 与 #2#。\n\n则 #1#。</problem><proof>P.</proof>");
        assert!(l.len() == 2 && l.iter().all(|b| b.hard && b.from == "By #1# and #2#."), "{:?}", l.iter().map(|b| &b.says).collect::<Vec<_>>());
        let off = bad(&|t| t.proof[0].text.clear());
        let mut v = Veil::default();
        let _ = v.hide(&write(&a, "goal"));
        let (wrong, right) = (v.hide(&write(&off, "goal")), v.hide(&write(&good, "goal")));
        let cfg = crate::obj! { "base" => fake(move |v| { let (q, n) = last(v); if v.s("instructions").contains("You review translations") { assert!(q.contains("Let n ≥ 1.") && q.contains("Cho n ≥ 1.")); return "<fix><old>Xong.</old><new>Đã xong.</new></fix>\n<fix><old>Cho n ≥ 1.</old><new>Cho n > 1.</new></fix>\n<fix><old>absent</old><new>x</new></fix>".into() } assert!(v.s("instructions").contains("You translate mathematical texts") && (n > 0 || q.contains("Vietnamese"))); if n == 0 { wrong.clone() } else { right.clone() } }), "key" => crate::engine::store::Secret::new("test-key".into()).lock().unwrap() };
        let (out, _rx) = channel();
        let p = Project { id: format!("fed{:x}", std::process::id()), stage: STAGES, goal: "goal".into(), title: "Sum".into(), text: a.clone(), ..Default::default() };
        p.delete();
        let r = Run { ais: vec![gpt(&cfg)], down: Default::default(), room: Arc::new(Room::new(p, out, || {})), stop: Default::default(), mail: Default::default(), next: Default::default() };
        r.turn(3).unwrap();
        let p = r.get();
        p.delete();
        assert!(p.text == a && p.told == [(3, bad(&|t| t.proof[0].text = t.proof[0].text.replace("Xong", "Đã xong")))] && p.stage == STAGES && !p.running);
    }
}
