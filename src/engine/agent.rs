use super::{ai::{Ai, Stop, Turn}, json::{parse, V}, lean, prompts, tools::Door};
use std::{fs, io::Write, path::PathBuf, sync::{Arc, Mutex}};

const GRACE: std::time::Duration = std::time::Duration::from_secs(20);
const FULL: usize = 400_000;
const KEEP: usize = 40_000;
const CLIP: usize = 1_500;
const MARK: &str = "\n\n<checkpoint>\n";
fn ends(s: &str, n: usize) -> String { let c = s.chars().count(); if c <= 2 * n { return s.into() } format!("{}\n[… {} characters left out …]\n{}", s.chars().take(n).collect::<String>(), c - 2 * n, s.chars().skip(c - n).collect::<String>()) }
fn over(e: &str) -> bool { let e = e.to_lowercase(); ["prompt is too long", "context length", "context window", "context_length", "maximum context"].iter().any(|w| e.contains(w)) }
#[derive(Clone, Debug, PartialEq)] pub struct Entry { pub id: usize, pub parent: Option<usize>, pub kind: String, pub text: String }
pub struct Session { path: PathBuf, pub list: Vec<Entry>, pub leaf: Option<usize> }
impl Session {
    pub fn open(path: PathBuf) -> Session {
        let list: Vec<Entry> = fs::read_to_string(&path).unwrap_or_default().lines().filter_map(parse).enumerate().map(|(i, v)| Entry { id: i, parent: v.n("parent").map(|p| p as usize).filter(|p| *p < i), kind: v.s("kind").into(), text: v.s("text").into() }).collect();
        let leaf = list.last().map(|e| e.id);
        Session { path, list, leaf }
    }
    pub fn add(&mut self, kind: &str, text: &str) -> usize {
        let id = self.list.len();
        let e = Entry { id, parent: self.leaf, kind: kind.into(), text: text.into() };
        if let Some(d) = self.path.parent() { let _ = fs::create_dir_all(d); }
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&self.path) { let _ = writeln!(f, "{}", crate::obj! { "id" => id, "parent" => e.parent, "kind" => kind, "text" => text }.dump()); }
        self.list.push(e);
        self.leaf = Some(id);
        id
    }
    fn walk(&self) -> Vec<&Entry> { let (mut v, mut at) = (vec![], self.leaf); while let Some(e) = at.and_then(|i| self.list.get(i)) { v.push(e); if e.kind == "summary" { break } at = e.parent } v.reverse(); v }
    pub fn close(self) { let _ = fs::remove_file(&self.path); }
    pub fn owed(&self) -> Option<String> { self.leaf.and_then(|i| self.list.get(i)).filter(|e| e.kind == "assistant").map(|e| e.text.clone()) }
    fn size(&self) -> usize { self.walk().iter().map(|e| e.text.len()).sum() }
    fn parts(&self) -> (String, Vec<&Entry>, Vec<&Entry>) {
        let mut l = self.walk();
        if l.is_empty() { return Default::default() }
        let head = l.remove(0);
        let (first, old) = head.text.split_once(MARK).map_or((head.text.clone(), false), |x| (x.0.into(), true));
        let (mut at, mut n) = (l.len(), 0);
        while at > 0 && n + l[at - 1].text.len() <= KEEP { at -= 1; n += l[at].text.len(); }
        let tail = l.split_off(at);
        if old { l.insert(0, head) }
        (first, l, tail)
    }
    fn script(l: &[&Entry], level: usize) -> String {
        l.iter().filter_map(|e| {
            let t = if e.kind == "summary" { e.text.split_once(MARK).map_or(&*e.text, |x| x.1) } else { &e.text };
            Some(match (&*e.kind, level) { ("result", 0) => format!("[result]\n{}", ends(t, CLIP / 2)), ("result", _) => return None, ("assistant", 1..) => format!("[assistant]\n{}", ends(t, CLIP)), ("summary", _) => t.into(), (k, _) => format!("[{k}]\n{t}") })
        }).collect::<Vec<_>>().join("\n\n")
    }
    fn checkpoint(&mut self, words: Option<&str>) {
        let (first, body, tail) = self.parts();
        let recent = tail.iter().map(|e| format!("[{}]\n{}", e.kind, e.text)).collect::<Vec<_>>().join("\n\n");
        let old = match words { Some(w) => w.trim().to_string(), None => { let s = Session::script(&body, 0); if s.len() <= FULL / 2 { s } else { ends(&Session::script(&body, 1), FULL / 8) } } };
        let text = format!("{first}{MARK}{old}\n</checkpoint>\n\n<recent>\n{recent}\n</recent>\nThe checkpoint holds the earlier part of your own work, the recent part follows word for word. Go on from there.");
        self.add("summary", &text);
    }
    pub fn turns(&self) -> Vec<Turn> {
        let mut o: Vec<Turn> = vec![];
        for e in self.walk() { let user = e.kind != "assistant"; match o.last_mut() { Some(t) if t.user == user => { t.text += "\n\n"; t.text += &e.text } _ => o.push(Turn { user, text: e.text.clone() }) } }
        o
    }
}

#[derive(Clone, Debug, PartialEq)] pub enum Move { Lean(String), Search(String), Read(String), Done(String), Wrong(String) }
pub fn moves(s: &str) -> Vec<Move> {
    let s = s.replace("@end", "\n@end\n");
    let (mut o, mut l) = (vec![], s.lines());
    while let Some(x) = l.next() {
        let Some((k, rest)) = x.trim().strip_prefix('@').map(|x| x.split_once(char::is_whitespace).unwrap_or((x, ""))) else { continue };
        let rest = rest.trim().to_string();
        match k {
            "search" => o.push(Move::Search(rest)),
            "read" => o.push(Move::Read(rest)),
            "lean" | "done" | "false" => {
                let mut b = if rest.is_empty() { String::new() } else { rest + "\n" };
                for y in l.by_ref() { if y.trim() == "@end" { break } b += y; b.push('\n') }
                o.push(match k { "lean" => Move::Lean(lean::body(&b)), "done" => Move::Done(lean::body(&b)), _ => Move::Wrong(b.trim().into()) });
            }
            _ => {}
        }
    }
    o
}

fn written(s: &str) -> Vec<Move> {
    let m: Vec<Move> = moves(s).into_iter().take(6).collect();
    if !m.is_empty() { return m }
    s.split("```lean").skip(1).filter_map(|b| b.split("```").next()).filter(|b| ["theorem ", "lemma "].iter().any(|w| b.contains(w))).last().map(|b| Move::Lean(lean::body(b))).into_iter().collect()
}

#[derive(Clone, Default)] pub struct Mail(Arc<Mutex<Vec<String>>>);
impl Mail { pub fn put(&self, s: String) { self.0.lock().unwrap_or_else(|e| e.into_inner()).push(s) } pub fn take(&self) -> Vec<String> { std::mem::take(&mut self.0.lock().unwrap_or_else(|e| e.into_inner())) } }
pub type Note<'a> = &'a (dyn Fn(&str, &str) + Sync);
pub struct Job<'a> { pub ai: &'a Ai, pub system: String, pub effort: &'a str, pub most: usize, pub stop: Stop, pub mail: Mail, pub note: Note<'a>, pub whole: &'a (dyn Fn(&str) -> bool + Sync) }
#[derive(Debug, PartialEq)] pub enum End { Done(String), Wrong(String), Tired(String), Failed(String) }

pub fn fit(ai: &Ai, system: &str, s: &mut Session, stop: &Stop) -> Result<bool, String> { if s.size() <= FULL { return Ok(false) } shrink(ai, system, s, stop).map(|_| true) }
fn shrink(ai: &Ai, system: &str, s: &mut Session, stop: &Stop) -> Result<(), String> {
    let light = Session::script(&s.parts().1, 0).len() <= FULL / 2;
    let words = if light { None } else {
        let mut t = s.turns();
        if let Some(l) = t.last_mut().filter(|l| l.user) { l.text += "\n\n"; l.text += prompts::SHRINK } else { t.push(super::ai::user(prompts::SHRINK)) }
        match ai.ask(system, &t, "low", stop) { Ok(r) => Some(r.text), Err(e) if e == "STOPPED" => return Err(e), Err(_) => None }
    };
    s.checkpoint(words.as_deref());
    Ok(())
}
pub fn talk(ai: &Ai, system: &str, s: &mut Session, effort: &str, stop: &Stop) -> Result<super::ai::Reply, String> {
    if let Some(text) = s.owed() { return Ok(super::ai::Reply { text, ..Default::default() }) }
    fit(ai, system, s, stop)?;
    let r = match ai.ask(system, &s.turns(), effort, stop) { Err(e) if over(&e) => { shrink(ai, system, s, stop)?; ai.ask(system, &s.turns(), effort, stop) } r => r }?;
    s.add("assistant", &r.text);
    Ok(r)
}

impl Job<'_> {
    pub fn run(&self, s: &mut Session, tryit: &dyn Fn(&str) -> String, accept: &dyn Fn(&str) -> Result<(), String>) -> End {
        if self.ai.hands() { return self.work(s, tryit, accept) }
        let (mut best, mut full) = ((String::new(), 0), false);
        for left in (0..self.most).rev() {
            for m in self.mail.take() { (self.note)("steer", &m); s.add("steer", &format!("[Message from the user]\n{m}")); }
            if let Err(e) = self.fit(s) { return End::Failed(e) }
            let r = match self.ai.ask(&self.system, &s.turns(), self.effort, &self.stop) { Ok(r) => r, Err(e) if over(&e) && !full => { full = true; if let Err(e) = self.shrink(s) { return End::Failed(e) } continue } Err(e) => return End::Failed(e) };
            full = false;
            s.add("assistant", &r.text);
            (self.note)("say", &format!("{}\u{1f}{}", r.used.all(), r.text));
            let mut out = String::new();
            let todo = moves(&r.text);
            if todo.is_empty() { out = prompts::NO_MOVE.into() }
            for m in todo.into_iter().take(6) {
                if self.stop.on() { return End::Failed("STOPPED".into()) }
                match self.step(m, &mut best, tryit, accept) { Ok(t) => { out += &t; out += "\n\n" } Err(e) => { if let End::Done(_) = e { s.add("result", "[accepted]"); } return e } }
            }
            s.add("result", &format!("{}\n({left} turns left)", out.trim()));
        }
        End::Tired(best.0)
    }
    fn step(&self, m: Move, best: &mut (String, usize), tryit: &dyn Fn(&str) -> String, accept: &dyn Fn(&str) -> Result<(), String>) -> Result<String, End> {
        Ok(match m {
            Move::Lean(c) if (self.whole)(&c) && accept(&c).is_ok() => { (self.note)("pass", ""); return Err(End::Done(c)) }
            Move::Lean(c) => { let m = tryit(&c); best.0 = c; (self.note)("lean", &m); format!("[lean]\n{m}") }
            Move::Search(q) => { let l = super::mathlib::search(&q, 14); best.1 = if l.is_empty() { best.1 + 1 } else { 0 }; (self.note)("search", &format!("{q}: {}", l.len())); format!("[search {q}]\n{}", if l.is_empty() { if best.1 > 2 { prompts::DRY.into() } else { "nothing found; try fewer or other words".into() } } else { l.join("\n") }) }
            Move::Read(n) => { let c = format!("#check @{n}\n#print {n}"); let m = if n.chars().all(|c| c.is_alphanumeric() || "_.'«»".contains(c)) { tryit(&c) } else { "not a name".into() }; (self.note)("read", &n); format!("[read {n}]\n{m}") }
            Move::Done(c) => match accept(&c) { Ok(()) => { (self.note)("pass", ""); return Err(End::Done(c)) } Err(e) => { best.0 = c; (self.note)("lean", &e); format!("[done: rejected]\n{e}") } },
            Move::Wrong(w) => return Err(End::Wrong(w)),
        })
    }
    fn work(&self, s: &mut Session, tryit: &dyn Fn(&str) -> String, accept: &dyn Fn(&str) -> Result<(), String>) -> End {
        let door = match Door::open() { Ok(d) => d, Err(e) => return End::Failed(e) };
        let hands = |t: &str| t.replace(prompts::TOOLS, prompts::HANDS);
        let system = hands(&self.system);
        let (mut best, mut left, mut end, mut idle, mut full, mut faults) = ((String::new(), 0), self.most * 3, None, 0, false, 0);
        loop {
            for m in self.mail.take() { (self.note)("steer", &m); s.add("steer", &format!("[Message from the user]\n{m}")); }
            if let Err(e) = self.fit(s) { return End::Failed(e) }
            let turns: Vec<Turn> = s.turns().into_iter().map(|t| Turn { user: t.user, text: hands(&t.text) }).collect();
            let leg = self.stop.child();
            let mut won = None;
            let r = self.ai.work(&system, &turns, self.effort, &door.url(), &leg, &mut || { if won.is_some_and(|t: std::time::Instant| t.elapsed() > GRACE) { leg.now() } door.serve(&mut |name, x| {
                if end.is_some() || leg.on() { return "Stop now.".into() }
                if left == 0 { return "No tool calls are left. Stop, and say in two sentences where you are stuck.".into() }
                left -= 1;
                let x = x.trim();
                let (m, said) = match name {
                    "search" => (Move::Search(x.into()), format!("@search {x}")),
                    "read" => (Move::Read(x.into()), format!("@read {x}")),
                    "lean" => (Move::Lean(lean::body(x)), format!("@lean\n{x}\n@end")),
                    "done" => (Move::Done(lean::body(x)), format!("@done\n{x}\n@end")),
                    _ => (Move::Wrong(x.into()), format!("@false\n{x}\n@end")),
                };
                s.add("assistant", &said);
                if matches!(name, "lean" | "done") { (self.note)("say", &said) }
                let out = match self.step(m, &mut best, tryit, accept) {
                    Ok(mut t) => { for m in self.mail.take() { (self.note)("steer", &m); t += &format!("\n\n[Message from the user]\n{m}") } t }
                    Err(e) => { end = Some(e); won = Some(std::time::Instant::now()); "Accepted. The work is finished: reply with the single word done and call no more tools.".into() }
                };
                s.add("result", &out);
                out
            }) });
            if let Some(e) = end { return e }
            let r = match r { Ok(r) => r, Err(e) if over(&e) && !full => { full = true; if let Err(e) = self.shrink(s) { return End::Failed(e) } continue } Err(e) if super::ai::pause(&e, faults, &self.stop) => { faults += 1; continue } Err(e) => return End::Failed(e) };
            (full, faults) = (false, 0);
            s.add("assistant", &r.text);
            (self.note)("say", &format!("{}\u{1f}{}", r.used.all(), r.text));
            let mut out = String::new();
            for m in written(&r.text) {
                if left == 0 { break }
                if self.stop.on() { return End::Failed("STOPPED".into()) }
                left -= 1;
                match self.step(m, &mut best, tryit, accept) { Ok(t) => { out += &t; out += "\n\n" } Err(e) => { if let End::Done(_) = e { s.add("result", "[accepted]"); } return e } }
            }
            if left == 0 { break }
            if out.is_empty() { idle += 1; if idle == 3 { break } s.add("steer", prompts::GO_ON); } else { s.add("result", &format!("{}\n{}", out.trim(), prompts::BY_HAND)); }
        }
        End::Tired(best.0)
    }
    fn fit(&self, s: &mut Session) -> Result<(), String> { if fit(self.ai, &self.system, s, &self.stop)? { (self.note)("shrink", ""); } Ok(()) }
    fn shrink(&self, s: &mut Session) -> Result<(), String> { shrink(self.ai, &self.system, s, &self.stop)?; (self.note)("shrink", ""); Ok(()) }

}
pub fn typed(ai: &Ai, system: &str, q: &str, effort: &str, stop: &Stop, good: &dyn Fn(&V) -> Result<(), String>) -> Result<(V, u64), String> {
    let (mut t, mut spent, mut last) = (vec![super::ai::user(q)], 0, String::new());
    for _ in 0..3 {
        let r = ai.ask(system, &t, effort, stop)?;
        spent += r.used.all();
        match super::ai::json(&r.text).ok_or("no JSON object found".to_string()).and_then(|v| good(&v).map(|_| v)) {
            Ok(v) => return Ok((v, spent)),
            Err(e) => { last = e.clone(); t.push(Turn { user: false, text: r.text }); t.push(super::ai::user(format!("Your answer was not usable: {e}. Reply with the full corrected JSON object only."))) }
        }
    }
    Err(format!("SHAPE|{last}"))
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn splits_glued_moves() { assert_eq!(moves("@lean\na\n@endby\nx @end@done\nb @end").len(), 2) }
    #[test] fn reads_a_proof_written_as_text() {
        assert_eq!(written("```lean\ntheorem a : b := c\n```\nthen\n```lean\ntheorem x : a := b\n```\ndone"), [Move::Lean("theorem x : a := b".into())]);
        assert!(written("Stuck. ```lean\n#check a\n```").is_empty() && written("@done\nabc\n@end").len() == 1);
    }
    #[test] fn reads_moves() {
        let m = moves("Thinking…\n@search add comm\n@lean\n```lean\nimport Mathlib\ntheorem x : a := b\n```\n@end\n@read Nat.add_comm\n@done\nabc\n");
        assert_eq!(m, [Move::Search("add comm".into()), Move::Lean("theorem x : a := b".into()), Move::Read("Nat.add_comm".into()), Move::Done("abc".into())]);
        assert!(moves("@[simp] theorem\nemail@x").is_empty());
    }
    #[test] fn a_long_session_keeps_the_task_and_the_newest_work() {
        let p = std::env::temp_dir().join(format!("{}-long-{}.jsonl", crate::ID, std::process::id()));
        let _ = fs::remove_file(&p);
        let mut s = Session::open(p.clone());
        s.add("user", "the task");
        for i in 0..60 { s.add("assistant", &format!("idea {i};")); s.add("result", &format!("answer {i}; {} last {i};", "x".repeat(9_000))); }
        assert!(s.size() > FULL);
        s.checkpoint(None);
        let t = s.turns();
        assert!(t.len() == 1 && s.size() < FULL / 2 && t[0].text.starts_with("the task") && ["idea 0;", "answer 0;", "last 0;", "idea 59;"].iter().all(|w| t[0].text.contains(w)));
        assert!(t[0].text.contains(&format!("answer 59; {} last 59;", "x".repeat(9_000))));
        s.add("assistant", "new idea");
        s.checkpoint(Some("the summary"));
        let t = s.turns();
        assert!(t[0].text.starts_with("the task") && t[0].text.matches("<checkpoint>").count() == 1 && t[0].text.contains("the summary") && t[0].text.contains("new idea") && !t[0].text.contains("idea 0;"));
        assert_eq!(Session::open(p.clone()).turns(), t);
        fs::remove_file(p).unwrap();
        assert!(over("Claude Code: Prompt is too long") && !over("no answer"));
    }
    #[test] fn history_is_a_tree() {
        let p = std::env::temp_dir().join(format!("{}-cay-{}.jsonl", crate::ID, std::process::id()));
        let _ = fs::remove_file(&p);
        let mut s = Session::open(p.clone());
        let a = s.add("user", "problem"); s.add("assistant", "idea 1"); s.leaf = Some(a); s.add("steer", "try another"); s.add("assistant", "idea 2");
        assert_eq!(s.turns().iter().map(|t| &*t.text).collect::<Vec<_>>(), ["problem\n\ntry another", "idea 2"]);
        let s = Session::open(p.clone());
        assert!(s.list.len() == 4 && s.turns().len() == 2);
        let mut s = s; s.add("summary", "short"); assert_eq!(s.turns().len(), 1);
        fs::remove_file(p).unwrap();
    }
}
