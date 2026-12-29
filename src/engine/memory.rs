use super::{json::parse, project::cut};
use std::{fs, io::Write, path::{Path, PathBuf}};

const ROOM: usize = 24_000;
const LEVELS: [(usize, usize, usize); 4] = [(12_000, 4, 2_500), (8_000, 3, 1_200), (4_000, 2, 600), (1_500, 1, 200)];
#[derive(Clone, Debug, PartialEq)] pub struct Event { pub kind: String, pub name: String, pub text: String, pub made: Vec<String> }
pub struct Memory { path: PathBuf }
pub struct Scene<'a> { pub goal: &'a str, pub plan: String, pub said: Vec<String>, pub done: Vec<String>, pub open: Vec<String> }

impl Memory {
    pub fn of(dir: &Path) -> Memory { Memory { path: dir.join("all.memory") } }
    pub fn clear(&self) { let _ = fs::remove_file(&self.path); }
    pub fn add(&self, kind: &str, name: &str, text: &str, made: &[String]) {
        if let Some(d) = self.path.parent() { let _ = fs::create_dir_all(d); }
        let line = crate::obj! { "kind" => kind, "name" => name, "text" => text.trim(), "made" => made.iter().map(crate::engine::json::V::from).collect::<Vec<_>>() }.dump() + "\n";
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&self.path) { let _ = f.write_all(line.as_bytes()); }
    }
    pub fn list(&self) -> Vec<Event> {
        fs::read_to_string(&self.path).unwrap_or_default().lines().filter_map(parse).map(|v| Event { kind: v.s("kind").into(), name: v.s("name").into(), text: v.s("text").into(), made: v.get("made").list().iter().map(|x| x.str().into()).collect() }).collect()
    }
    pub fn last(&self, name: &str) -> Option<String> { self.list().into_iter().rev().find(|e| e.name == name && ["hard", "failed", "stuck", "unsplit"].contains(&&*e.kind)).map(|e| e.kind) }
    pub fn recall(&self, scene: &Scene, names: &[String]) -> String {
        let l = self.list();
        if l.is_empty() && scene.plan.trim().is_empty() { return String::new() }
        let mut o = String::new();
        for (i, level) in LEVELS.iter().enumerate() { o = page(&l, scene, names, *level); if o.len() <= ROOM || i + 1 == LEVELS.len() { break } }
        cut(&o, ROOM)
    }
}
fn chain<'a>(l: &'a [Event], name: &str) -> Vec<&'a Event> {
    let (mut o, mut at): (Vec<&Event>, String) = (vec![], name.into());
    while let Some(e) = l.iter().rev().find(|e| e.kind == "split" && e.made.contains(&at) && !o.iter().any(|x| x.name == e.name)) { o.push(e); at = e.name.clone() }
    o.reverse();
    o
}
fn page(l: &[Event], scene: &Scene, names: &[String], (plan, most, clip): (usize, usize, usize)) -> String {
    let list = |v: &[String]| v.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ");
    let mut o = format!("## Objective\nProve `{}`. Now: {}.\n", scene.goal, list(names));
    if !scene.plan.trim().is_empty() { o += &format!("\n## Plan of the whole proof\n{}\n", cut(scene.plan.trim(), plan)) }
    if !scene.said.is_empty() { o += "\n## What the user said\n"; for s in &scene.said { o += &format!("- {}\n", cut(s, clip.min(600))) } }
    let mut why: Vec<&Event> = vec![];
    for n in names { for e in chain(l, n) { if !why.contains(&e) { why.push(e) } } }
    if !why.is_empty() { o += "\n## Decisions\n"; for e in why { o += &format!("- `{}` was cut into {}: {}\n", e.name, list(&e.made), cut(&e.text, clip)) } }
    o += &format!("\n## Work state\n- Proved: {}\n- Open: {}\n", if scene.done.is_empty() { "nothing yet".into() } else { list(&scene.done) }, list(&scene.open));
    let wrong: Vec<&Event> = l.iter().filter(|e| e.kind == "false").collect();
    if !wrong.is_empty() { o += "\n## False statements, never to be used again\n"; for e in wrong.iter().rev().take(most * 3) { o += &format!("- `{}`: {}\n", e.name, cut(&e.text, clip / 2)) } }
    let advice: String = names.iter().filter_map(|n| l.iter().rev().find(|e| e.kind == "advice" && e.name == *n)).map(|e| format!("- `{}`: {}\n", e.name, cut(&e.text, clip))).collect();
    if !advice.is_empty() { o += "\n## Advice from the lead\n"; o += &advice }
    let mut tried = String::new();
    for n in names {
        let mut v: Vec<&Event> = l.iter().filter(|e| e.name == *n && ["hard", "failed", "stuck", "unsplit"].contains(&&*e.kind)).rev().take(most).collect();
        v.reverse();
        for e in v { tried += &format!("- `{n}`, {}: {}\n", match &*e.kind { "hard" => "put aside as too long for one answer", "failed" => "a proof was rejected", "stuck" => "work with Lean ended without a proof", _ => "no way to cut it was accepted" }, cut(&e.text, clip)) }
    }
    if !tried.is_empty() { o += "\n## Earlier attempts, oldest first\n"; o += &tried }
    o
}
#[cfg(test)]
mod tests { use super::*;
    fn mem(tag: &str) -> Memory { let d = std::env::temp_dir().join(format!("{}-memory-{tag}-{}", crate::ID, std::process::id())); let _ = fs::remove_dir_all(&d); Memory::of(&d) }
    fn scene(plan: &str) -> Scene<'static> { Scene { goal: "goal", plan: plan.into(), said: vec!["use induction".into()], done: vec!["a".into()], open: vec!["b".into(), "b_1".into()] } }
    #[test] fn a_small_lemma_knows_the_whole_plan() {
        let m = mem("plan");
        assert_eq!(m.recall(&scene(""), &["b".into()]), "");
        m.add("split", "goal", "two halves", &["a".into(), "b".into()]);
        m.add("split", "b", "by induction", &["b_1".into()]);
        m.add("split", "a", "elsewhere", &["a_1".into()]);
        m.add("failed", "b_1", "line 3: unknown name", &[]);
        m.add("false", "c", "fails at 0", &[]);
        m.add("advice", "b_1", "old advice", &[]);
        m.add("advice", "b_1", "try two steps", &[]);
        assert_eq!(m.last("b_1").as_deref(), Some("failed"));
        assert!(m.last("b").is_none());
        let s = m.recall(&scene("First fold, then count."), &["b_1".into()]);
        let at = |w: &str| s.find(w).unwrap_or_else(|| panic!("{w} is missing in {s}"));
        assert!(at("First fold") < at("two halves") && at("two halves") < at("by induction") && at("by induction") < at("fails at 0") && at("fails at 0") < at("unknown name"));
        assert!(!s.contains("elsewhere") && !s.contains("old advice") && s.contains("try two steps") && s.contains("use induction"));
        m.clear();
        assert!(m.list().is_empty());
        let _ = fs::remove_dir_all(m.path.parent().unwrap());
    }
    #[test] fn a_long_memory_is_shortened_and_keeps_the_newest() {
        let m = mem("long");
        for i in 0..40 { m.add("failed", "b", &format!("try {i} {}", "é".repeat(9_000)), &[]); }
        let s = m.recall(&scene(&"word ".repeat(9_000)), &["b".into()]);
        assert!(s.chars().count() <= ROOM + 1 && s.contains("try 39") && !s.contains("try 5 ") && s.contains("Work state"));
        let _ = fs::remove_dir_all(m.path.parent().unwrap());
    }
    #[test] fn a_circle_of_splits_ends() {
        let m = mem("circle");
        m.add("split", "a", "x", &["b".into()]); m.add("split", "b", "y", &["a".into()]);
        assert!(m.recall(&scene(""), &["a".into()]).contains("was cut into"));
        let _ = fs::remove_dir_all(m.path.parent().unwrap());
    }
}
