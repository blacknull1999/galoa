use super::{graph::Graph, json::{parse, V}, store};
use std::path::PathBuf;

pub const STAGES: usize = 6;
pub const STEPS: [&str; STAGES] = ["state", "solve", "lemmas", "split", "shorten", "explain"];
#[derive(Clone, Debug, Default, PartialEq)] pub struct Line { pub who: String, pub kind: String, pub text: String }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Card { pub name: String, pub title: String, pub text: String }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Mark { pub look: u8, pub at: Vec<f32> }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Dot { pub name: String, pub at: [f32; 2], pub tag: [f32; 2], pub new: bool }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Row { pub no: String, pub claim: String, pub rule: String, pub uses: String, pub marks: Vec<Mark> }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Part { pub state: String, pub given: Vec<String>, pub goal: String, pub hints: Vec<String>, pub place: Vec<String>, pub at: Vec<[f64; 2]>, pub extra: Vec<(String, String)>, pub dots: Vec<Dot>, pub marks: Vec<Mark>, pub rows: Vec<Row>, pub checked: usize }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Text { pub title: String, pub subtitle: String, pub intro: String, pub cards: Vec<Card>, pub proof: Vec<Card> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project {
    pub id: String, pub title: String, pub input: String, pub lang: usize, pub pasted: bool, pub goal: String,
    pub stage: usize, pub until: usize, pub checked: bool, pub running: bool, pub error: String,
    pub note: String, pub issues: Vec<String>,
    pub claim: String, pub code: String, pub before: usize, pub after: usize,
    pub graph: Graph, pub text: Text, pub log: Vec<Line>, pub spent: super::ai::Bill, pub model: String,
    pub geometry: Option<bool>, pub geo: Vec<Part>,
    pub files: Vec<String>,
    pub sealed: String,
    pub tongue: usize, pub told: Vec<(usize, Text)>, pub turns: Vec<(usize, String)>, pub explained: String,
    pub chat: Vec<Line>, pub settled: bool, pub talking: bool,
}
const LOG: usize = 400;
pub fn cut(s: &str, n: usize) -> String { let mut o: String = s.chars().take(n).collect(); if o.len() < s.len() { o.push('…') } o }
fn root() -> PathBuf { store::dir().join("projects") }
pub fn file(id: &str, name: &str) -> PathBuf { root().join(id).join(name) }
pub fn stamps() -> Vec<(String, Option<std::time::SystemTime>)> { std::fs::read_dir(root()).into_iter().flatten().flatten().filter_map(|e| { let id = e.file_name().to_string_lossy().into_owned(); let m = std::fs::metadata(file(&id, "project.json")).ok()?; Some((id, m.modified().ok())) }).collect() }
impl Project {
    pub fn new(input: String, lang: usize) -> Project {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let pasted = is_lean(&input);
        let title = if pasted { super::lean::plain(&input).lines().rev().find_map(|l| { let mut w = l.split_whitespace().skip_while(|w| !matches!(*w, "theorem" | "lemma")); w.next()?; w.next().map(|n| n.trim_end_matches(':').to_string()) }).unwrap_or("Lean".into()) } else { cut(input.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim(), 70) };
        Project { id: format!("{t:x}"), title, chat: vec![Line { who: "user".into(), text: input.clone(), ..Default::default() }], input, lang, pasted, settled: pasted, goal: "goal".into(), ..Default::default() }
    }
    pub fn with(text: &str, lang: usize, files: &[String]) -> Result<Project, String> {
        let (input, media) = super::files::join(text, files)?;
        let mut p = Project::new(input, lang);
        if !text.trim().is_empty() && !is_lean(text) || !media.is_empty() { p.pasted = false }
        if p.input.is_empty() { p.title = media.first().map(|f| super::files::name(f).to_string()).unwrap_or_default() }
        p.settled = p.pasted;
        p.chat[0].text = shown(&p.input, &media);
        p.files = media;
        Ok(p)
    }
    pub fn stamp(&self) -> String { super::hash::sha256(format!("{}\0{}", self.claim, self.code).as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }
    pub fn version(&self, lang: usize) -> Option<Project> {
        if lang == self.tongue { return Some(self.clone()) }
        let text = self.told.iter().find(|t| t.0 == lang)?.1.clone();
        Some(Project { title: if text.title.is_empty() { self.title.clone() } else { text.title.clone() }, text, tongue: lang, ..self.clone() })
    }
    pub fn keep(&mut self, lang: usize, t: Text) { self.told.retain(|x| x.0 != lang); self.told.push((lang, t)) }
    fn english(mut self) -> Project {
        if let Some(i) = self.told.iter().position(|t| t.0 == 0).filter(|_| self.tongue != 0) {
            let new = self.told.remove(i).1;
            let (old, was) = (std::mem::replace(&mut self.text, new), self.tongue);
            self.keep(was, old);
            self.tongue = 0;
            if !self.text.title.is_empty() { self.title = self.text.title.clone() }
        }
        self
    }
    pub fn open(id: &str) -> Option<Project> { let mut p = Project::load(&parse(&std::fs::read_to_string(root().join(id).join("project.json")).ok()?)?); p.id = id.into(); id.chars().all(|c| c.is_ascii_hexdigit()).then_some(p) }
    fn same_problem(&self, o: &Project) -> bool { let key = |p: &Project| p.input.split_whitespace().collect::<Vec<_>>().join(" "); self.pasted == o.pasted && !self.input.trim().is_empty() && self.files.is_empty() && o.files.is_empty() && key(self) == key(o) }
    pub fn twin(&self) -> Option<Project> { Project::all().into_iter().find(|o| o.id != self.id && o.stage >= STAGES && o.error.is_empty() && o.note.is_empty() && o.solved() && self.same_problem(o)) }
    pub fn adopt(&mut self, o: Project) {
        (self.title, self.goal, self.stage, self.checked, self.issues, self.claim, self.code) = (o.title, o.goal, o.stage, o.checked, o.issues, o.claim, o.code);
        (self.before, self.after, self.graph, self.text, self.geometry, self.geo, self.sealed, self.told, self.explained, self.tongue) = (o.before, o.after, o.graph, o.text, o.geometry, o.geo, o.sealed, o.told, o.explained, o.tongue);
    }
    pub fn solved(&self) -> bool { if self.geo.is_empty() { self.graph.solved() } else { self.geo.iter().all(|g| g.checked > 0) } }
    pub fn path(&self) -> &'static [usize] { if self.geo.is_empty() && self.geometry != Some(true) { &[0, 1, 2, 3, 4, 5] } else { &[0, 1, 5] } }
    pub fn dir(&self) -> PathBuf { root().join(&self.id) }
    pub fn say(&mut self, who: &str, kind: &str, text: &str) { self.log.push(Line { who: who.into(), kind: kind.into(), text: cut(text, 6000) }); if self.log.len() > LOG { self.log.drain(..LOG / 4); } }
    pub fn save(&self) -> std::io::Result<()> { store::put(&self.dir().join("project.json"), self.dump().dump().as_bytes()) }
    pub fn delete(&self) { if !self.id.is_empty() && self.id.chars().all(|c| c.is_ascii_hexdigit()) { let _ = std::fs::remove_dir_all(self.dir()); } }
    pub fn all() -> Vec<Project> {
        let mut v: Vec<Project> = std::fs::read_dir(root()).into_iter().flatten().flatten().filter_map(|e| Project::open(&e.file_name().to_string_lossy())).collect();
        v.sort_by(|a, b| (b.id.len(), &b.id).cmp(&(a.id.len(), &a.id)));
        v
    }
    pub fn dump(&self) -> V {
        let card = |c: &Card| crate::obj! { "name" => &c.name, "title" => &c.title, "text" => &c.text };
        let lines = |l: &[Line]| l.iter().map(|l| crate::arr![&l.who, &l.kind, &l.text]).collect::<Vec<_>>();
        let text = |t: &Text| crate::obj! { "title" => &t.title, "subtitle" => &t.subtitle, "intro" => &t.intro, "cards" => t.cards.iter().map(card).collect::<Vec<_>>(), "proof" => t.proof.iter().map(card).collect::<Vec<_>>() };
        let nums = |l: &[f32]| l.iter().map(|x| V::from((*x as f64 * 10.0).round() / 10.0)).collect::<Vec<_>>();
        let marks = |l: &[Mark]| l.iter().map(|m| crate::arr![m.look as usize, nums(&m.at)]).collect::<Vec<_>>();
        let strs = |l: &[String]| l.iter().map(V::from).collect::<Vec<_>>();
        let part = |g: &Part| crate::obj! { "state" => &g.state, "given" => strs(&g.given), "goal" => &g.goal, "hints" => strs(&g.hints), "place" => strs(&g.place), "at" => g.at.iter().map(|a| crate::arr![a[0], a[1]]).collect::<Vec<_>>(), "extra" => g.extra.iter().map(|e| crate::arr![&e.0, &e.1]).collect::<Vec<_>>(), "dots" => g.dots.iter().map(|d| crate::arr![&d.name, nums(&d.at), nums(&d.tag), d.new]).collect::<Vec<_>>(), "marks" => marks(&g.marks), "rows" => g.rows.iter().map(|r| crate::arr![&r.no, &r.claim, &r.rule, &r.uses, marks(&r.marks)]).collect::<Vec<_>>(), "checked" => g.checked };
        crate::obj! { "title" => &self.title, "input" => &self.input, "lang" => self.lang, "pasted" => self.pasted, "goal" => &self.goal, "stage" => self.stage, "error" => &self.error, "note" => &self.note, "issues" => self.issues.iter().map(V::from).collect::<Vec<_>>(),
            "claim" => &self.claim, "code" => &self.code, "before" => self.before, "after" => self.after, "spent" => self.spent.tokens as f64, "used" => self.spent.used.dump(), "cost" => self.spent.cost, "unpriced" => self.spent.unpriced as f64, "model" => &self.model, "graph" => self.graph.dump(),
            "text" => text(&self.text), "files" => self.files.iter().map(V::from).collect::<Vec<_>>(), "sealed" => &self.sealed, "explained" => &self.explained, "tongue" => self.tongue, "told" => self.told.iter().map(|t| crate::arr![t.0, text(&t.1)]).collect::<Vec<_>>(),
            "log" => lines(&self.log), "chat" => lines(&self.chat), "settled" => self.settled, "geometry" => self.geometry, "geo" => self.geo.iter().map(part).collect::<Vec<_>>(), "until" => self.until, "checked" => self.checked }
    }
    pub fn load(v: &V) -> Project {
        let s = |k: &str| v.s(k).to_string();
        let n = |k: &str| v.i(k).max(0) as usize;
        fn cards(v: &V) -> Vec<Card> { v.list().iter().map(|c| Card { name: c.s("name").into(), title: c.s("title").into(), text: c.s("text").into() }).collect() }
        let lines = |k: &str| -> Vec<Line> { v.get(k).list().iter().map(|l| { let g = |i: usize| l.list().get(i).map_or("", |x| x.str()).to_string(); Line { who: g(0), kind: g(1), text: g(2) } }).collect() };
        let strs = |v: &V| -> Vec<String> { v.list().iter().map(|x| x.str().into()).collect() };
        let nums = |v: &V| -> Vec<f32> { v.list().iter().map(|x| x.num().unwrap_or(0.0) as f32).collect() };
        let marks = |v: &V| -> Vec<Mark> { v.list().iter().filter_map(|m| { let l = m.list(); Some(Mark { look: l.first()?.num()? as u8, at: nums(l.get(1)?) }) }).filter(|m| matches!(m.at.len(), 3 | 4 | 6)).collect() };
        let two = |v: Option<&V>| -> [f32; 2] { v.and_then(|v| nums(v).try_into().ok()).unwrap_or_default() };
        let at = |v: &V, i: usize| v.list().get(i).map_or("", |x| x.str()).to_string();
        let part = |g: &V| Part { state: g.s("state").into(), given: strs(g.get("given")), goal: g.s("goal").into(), hints: strs(g.get("hints")), place: strs(g.get("place")), at: g.get("at").list().iter().map(|a| { let l = a.list(); [0, 1].map(|i| l.get(i).and_then(V::num).unwrap_or(0.0)) }).collect(), extra: g.get("extra").list().iter().map(|e| (at(e, 0), at(e, 1))).collect(), dots: g.get("dots").list().iter().map(|d| Dot { name: at(d, 0), at: two(d.list().get(1)), tag: two(d.list().get(2)), new: d.list().get(3) == Some(&V::Bool(true)) }).collect(), marks: marks(g.get("marks")), rows: g.get("rows").list().iter().map(|r| Row { no: at(r, 0), claim: at(r, 1), rule: at(r, 2), uses: at(r, 3), marks: r.list().get(4).map_or(vec![], &marks) }).collect(), checked: g.i("checked").max(0) as usize };
        let old = !v.has("chat");
        let text = |t: &V| Text { title: t.s("title").into(), subtitle: t.s("subtitle").into(), intro: t.s("intro").into(), cards: cards(t.get("cards")), proof: cards(t.get("proof")) };
        Project { id: String::new(), title: s("title"), input: s("input"), lang: n("lang").min(3), pasted: v.b("pasted"), goal: if s("goal").is_empty() { "goal".into() } else { s("goal") }, stage: n("stage").min(STAGES), running: false, error: s("error"), note: s("note"), issues: v.get("issues").list().iter().map(|x| x.str().into()).collect(), claim: s("claim"), code: s("code"), before: n("before"), after: n("after"), spent: super::ai::Bill { tokens: n("spent") as u64, used: super::ai::Used::load(v.get("used")), cost: v.n("cost").unwrap_or(0.0).max(0.0), unpriced: if v.has("unpriced") { n("unpriced") } else { n("spent") } as u64 }, model: s("model"), graph: Graph::load(v.get("graph")),
            text: text(v.get("text")), files: v.get("files").list().iter().map(|x| x.str().into()).collect(), sealed: s("sealed"), explained: s("explained"), tongue: if v.has("tongue") { n("tongue").min(3) } else { n("lang").min(3) }, turns: vec![], told: v.get("told").list().iter().filter_map(|x| { let l = x.list(); Some(((l.first()?.num()? as usize).min(3), text(l.get(1)?))) }).collect(),
            log: lines("log"), chat: if old { vec![Line { who: "user".into(), text: s("input"), ..Default::default() }] } else { lines("chat") }, settled: old || v.b("settled"), talking: false, geometry: match v.get("geometry") { V::Bool(b) => Some(*b), _ => None }, geo: v.get("geo").list().iter().map(part).collect(), until: n("until"), checked: v.b("checked") }.english()
    }
}
pub fn shown(s: &str, media: &[String]) -> String { std::iter::once(s.to_string()).filter(|s| !s.is_empty()).chain(media.iter().map(|f| format!("[{}]", super::files::name(f)))).collect::<Vec<_>>().join("\n") }
pub fn is_lean(s: &str) -> bool { let p = super::lean::plain(s); p.contains(":=") && p.lines().any(|l| l.split_whitespace().take(3).any(|w| matches!(w, "theorem" | "lemma"))) }
pub fn links(s: &str) -> Vec<(&str, &str)> { let (mut o, mut r) = (vec![], s); while let Some(i) = r.find("[[") { r = &r[i + 2..]; let Some(j) = r.find("]]") else { break }; o.push(r[..j].split_once('|').unwrap_or((&r[..j], &r[..j]))); r = &r[j + 2..]; } o }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn keeps_everything() {
        let mut p = Project::new("Prove that the sum of two even numbers is even".into(), 3);
        assert!(!p.pasted);
        p.graph = super::super::graph::tests::sample();
        p.text.cards.push(Card { name: "goal".into(), title: "T".into(), text: "[[Even'|even]]".into() });
        p.say("Direct", "say", "hello"); p.stage = 4; p.until = 5; p.checked = true; p.note = "n".into(); p.before = 9;
        p.files = vec!["a.png".into()]; p.sealed = "x".into(); p.told = vec![(0, p.text.clone())];
        let m = Mark { look: 4, at: vec![1.5, 2.0, 3.0] };
        p.geometry = Some(true); p.geo = vec![Part { state: "s".into(), given: vec!["g".into()], goal: "x".into(), hints: vec!["h".into()], place: vec!["order a b c".into()], at: vec![[0.1, -2.5e-7]], extra: vec![("X".into(), "y".into())], dots: vec![Dot { name: "A".into(), at: [1.0, 2.5], tag: [3.0, 4.0], new: true }], marks: vec![m.clone()], rows: vec![Row { no: "1".into(), claim: "c".into(), rule: "AA".into(), uses: "2".into(), marks: vec![m] }], checked: 7 }];
        assert!(p.solved() && p.path().len() == 3);
        let mut q = Project::load(&parse(&p.dump().dump()).unwrap());
        q.id = p.id.clone();
        assert!(q == p);
        for s in ["null", "{}", r#"{"stage":99,"log":[1,[2]],"text":{"cards":[{}]},"graph":[],"geo":[1,{"dots":[[1]],"marks":[[0,[1]],3],"rows":[[],{}]}]}"#] { let p = Project::load(&parse(s).unwrap()); assert!(p.stage <= STAGES) }
    }
    #[test] fn keeps_translations_beside_the_english_text() {
        let mut p = Project { lang: 3, title: "Sum".into(), ..Default::default() };
        p.text.title = "Sum".into();
        assert!(p.version(3).is_none() && p.version(0).unwrap().text == p.text);
        p.keep(3, Text { title: "Total".into(), ..Default::default() }); p.keep(3, Text { title: "T".into(), ..Default::default() });
        let q = p.version(3).unwrap();
        assert!(p.told.len() == 1 && (&*q.title, &*q.text.title, q.tongue) == ("T", "T", 3) && p.text.title == "Sum");
        let old = |told: &str| Project::load(&parse(&format!(r#"{{"lang":3,"title":"T","text":{{"title":"T"}},"told":{told}}}"#)).unwrap());
        assert!(old("[]").tongue == 3 && old("[]").text.title == "T");
        let q = old(r#"[[0,{"title":"Sum"}]]"#);
        assert!(q.tongue == 0 && q.title == "Sum" && q.version(3).unwrap().title == "T" && Project::load(&q.dump()).told == q.told);
    }
    #[test] fn reuses_a_solved_problem() {
        let mut old = Project::new("Prove that  1 = 1.\n".into(), 0);
        (old.stage, old.claim, old.code, old.after) = (STAGES, "c".into(), "d".into(), 7);
        old.text.title = "One".into();
        let mut new = Project::new("Prove that 1 = 1.".into(), 0);
        new.id = "b".into();
        assert!(new.same_problem(&old) && !new.same_problem(&Project::new("Prove that 1 = 2.".into(), 0)) && !Project::default().same_problem(&Project::default()));
        let mut other = new.clone(); other.lang = 2; other.adopt(old.clone());
        assert!(other.lang == 2 && other.stage == STAGES && other.tongue == 0 && other.text == old.text);
        new.adopt(old);
        assert!(new.id == "b" && new.stage == STAGES && new.code == "d" && new.after == 7 && new.text.title == "One" && new.chat.len() == 1);
    }
    #[test] fn knows_lean() { assert!(is_lean("theorem a : 1 = 1 := rfl") && is_lean("import Mathlib\n@[simp] lemma b : x := y") && !is_lean("Let a := 3. Prove the theorem") && !is_lean("-- theorem a := b")); assert_eq!(Project::new("theorem a : 1 = 1 := rfl".into(), 0).title, "a") }
    #[test] fn finds_links() { assert_eq!(links("x [[a|one]] y [[b]] [[broken"), [("a", "one"), ("b", "b")]) }
}
