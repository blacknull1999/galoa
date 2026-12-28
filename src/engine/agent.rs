//! Vòng lặp của một ghế, theo kiểu pi: lõi nhỏ, vài công cụ, lịch sử là cây trong tệp JSONL nên rẽ nhánh và mở lại được; lời dặn chen vào giữa chừng tới sau lượt đang chạy; dài quá thì tóm tắt.
use super::{ai::{Ai, Stop, Turn}, json::{parse, V}, lean, prompts, tools::Door};
use std::{fs, io::Write, path::PathBuf, sync::{Arc, Mutex}};

const FULL: usize = 240_000; // dài hơn mức này thì tóm tắt phần cũ
#[derive(Clone, Debug, PartialEq)] pub struct Entry { pub id: usize, pub parent: Option<usize>, pub kind: String, pub text: String }
/// Lịch sử của một ghế. Không xoá gì: tóm tắt hay rẽ nhánh đều là mục mới trỏ về mục cũ.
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
    /// Cuộc nói chuyện gửi cho mô hình: từ bản tóm tắt gần nhất tới lá, hai lượt cùng vai liền nhau thì gộp.
    pub fn turns(&self) -> Vec<Turn> {
        let mut o: Vec<Turn> = vec![];
        for e in self.walk() { let user = e.kind != "assistant"; match o.last_mut() { Some(t) if t.user == user => { t.text += "\n\n"; t.text += &e.text } _ => o.push(Turn { user, text: e.text.clone() }) } }
        o
    }
}

#[derive(Clone, Debug, PartialEq)] pub enum Move { Lean(String), Search(String), Read(String), Done(String), Wrong(String) }
/// Đọc các việc mô hình muốn làm: `@lean`, `@search`, `@read`, `@done`, `@false`, khối nhiều dòng kết thúc bằng `@end`.
pub fn moves(s: &str) -> Vec<Move> {
    let s = s.replace("@end", "\n@end\n"); // AI hay viết dính chữ khác vào `@end`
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

/// Việc nằm trong lời của agent; không có lệnh nào thì lấy khối mã Lean cuối cùng nếu nó chứng minh một thứ gì đó.
fn written(s: &str) -> Vec<Move> {
    let m: Vec<Move> = moves(s).into_iter().take(6).collect();
    if !m.is_empty() { return m }
    s.split("```lean").skip(1).filter_map(|b| b.split("```").next()).filter(|b| ["theorem ", "lemma "].iter().any(|w| b.contains(w))).last().map(|b| Move::Lean(lean::body(b))).into_iter().collect()
}

/// Lời dặn chen giữa chừng, và chỗ ghi lại diễn biến.
#[derive(Clone, Default)] pub struct Mail(Arc<Mutex<Vec<String>>>);
impl Mail { pub fn put(&self, s: String) { self.0.lock().unwrap_or_else(|e| e.into_inner()).push(s) } pub fn take(&self) -> Vec<String> { std::mem::take(&mut self.0.lock().unwrap_or_else(|e| e.into_inner())) } }
pub type Note<'a> = &'a (dyn Fn(&str, &str) + Sync);
pub struct Job<'a> { pub ai: &'a Ai, pub system: String, pub effort: &'a str, pub most: usize, pub stop: Stop, pub mail: Mail, pub note: Note<'a>, /** Đoạn `@lean` nào đã là bài hoàn chỉnh thì nộp luôn, khỏi đợi mô hình nói thêm một lượt. */ pub whole: &'a (dyn Fn(&str) -> bool + Sync) }
#[derive(Debug, PartialEq)] pub enum End { Done(String), Wrong(String), Tired(String), Failed(String) }

impl Job<'_> {
    /// Chạy tới khi `accept` nhận một bài nộp, hết lượt, bị dừng hoặc mô hình cho là đề sai. `tryit` chạy thử mã giữa chừng.
    pub fn run(&self, s: &mut Session, tryit: &dyn Fn(&str) -> String, accept: &dyn Fn(&str) -> Result<(), String>) -> End {
        if self.ai.hands() { return self.work(s, tryit, accept) }
        let mut best = (String::new(), 0);
        for left in (0..self.most).rev() {
            for m in self.mail.take() { (self.note)("steer", &m); s.add("steer", &format!("[Message from the user]\n{m}")); }
            if let Err(e) = self.fit(s) { return End::Failed(e) }
            let r = match self.ai.ask(&self.system, &s.turns(), self.effort, &self.stop) { Ok(r) => r, Err(e) => return End::Failed(e) };
            s.add("assistant", &r.text);
            (self.note)("say", &format!("{}\u{1f}{}", r.tokens, r.text));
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
    /// Làm một việc; `best` giữ bài khá nhất và số lần tìm liền nhau không ra gì. Err là xong hẳn: bài được nhận, hoặc mô hình cho là đề sai.
    fn step(&self, m: Move, best: &mut (String, usize), tryit: &dyn Fn(&str) -> String, accept: &dyn Fn(&str) -> Result<(), String>) -> Result<String, End> {
        Ok(match m {
            Move::Lean(c) if (self.whole)(&c) && accept(&c).is_ok() => { (self.note)("pass", ""); return Err(End::Done(c)) }
            Move::Lean(c) => { let m = tryit(&c); best.0 = c; (self.note)("lean", &m); format!("[lean]\n{m}") }
            Move::Search(q) => { let l = lean::search(&q, 14); best.1 = if l.is_empty() { best.1 + 1 } else { 0 }; (self.note)("search", &format!("{q}: {}", l.len())); format!("[search {q}]\n{}", if l.is_empty() { if best.1 > 2 { prompts::DRY.into() } else { "nothing found; try fewer or other words".into() } } else { l.join("\n") }) }
            Move::Read(n) => { let c = format!("#check @{n}\n#print {n}"); let m = if n.chars().all(|c| c.is_alphanumeric() || "_.'«»".contains(c)) { tryit(&c) } else { "not a name".into() }; (self.note)("read", &n); format!("[read {n}]\n{m}") }
            Move::Done(c) => match accept(&c) { Ok(()) => { (self.note)("pass", ""); return Err(End::Done(c)) } Err(e) => { best.0 = c; (self.note)("lean", &e); format!("[done: rejected]\n{e}") } },
            Move::Wrong(w) => return Err(End::Wrong(w)),
        })
    }
    /// Agent có harness tự lo vòng lặp và gọi thẳng công cụ của app; app trả lời từng lần gọi, chen lời dặn vào cuối kết quả, và dừng nó ngay khi Lean nhận bài.
    /// Lịch sử vẫn ghi vào cùng một cây, nên vòng sau agent khác đọc tiếp được.
    fn work(&self, s: &mut Session, tryit: &dyn Fn(&str) -> String, accept: &dyn Fn(&str) -> Result<(), String>) -> End {
        let door = match Door::open() { Ok(d) => d, Err(e) => return End::Failed(e) };
        let hands = |t: &str| t.replace(prompts::TOOLS, prompts::HANDS);
        let system = hands(&self.system);
        let (mut best, mut left, mut end, mut idle) = ((String::new(), 0), self.most * 3, None, 0);
        // Agent tự dừng khi chưa có gì được nhận thì nhắc làm tiếp, nhiều nhất hai lần.
        loop {
            for m in self.mail.take() { (self.note)("steer", &m); s.add("steer", &format!("[Message from the user]\n{m}")); }
            if let Err(e) = self.fit(s) { return End::Failed(e) }
            let turns: Vec<Turn> = s.turns().into_iter().map(|t| Turn { user: t.user, text: hands(&t.text) }).collect();
            let leg = self.stop.child();
            let r = self.ai.work(&system, &turns, self.effort, &door.url(), &leg, &mut || door.serve(&mut |name, x| {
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
                    Err(e) => { end = Some(e); leg.now(); "accepted".into() }
                };
                s.add("result", &out);
                out
            }));
            if let Some(e) = end { return e }
            let r = match r { Ok(r) => r, Err(e) => return End::Failed(e) };
            s.add("assistant", &r.text);
            (self.note)("say", &format!("{}\u{1f}{}", r.tokens, r.text));
            // Có agent viết bài ra chữ thay vì gọi công cụ: vẫn đem cho Lean chấm, và lượt chữ có việc để làm thì không tính là đã bỏ cuộc.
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
    fn fit(&self, s: &mut Session) -> Result<(), String> { if s.turns().iter().map(|t| t.text.len()).sum::<usize>() > FULL { self.shrink(s) } else { Ok(()) } }
    fn shrink(&self, s: &mut Session) -> Result<(), String> {
        let mut t = s.turns();
        if let Some(l) = t.last_mut().filter(|l| l.user) { l.text += "\n\n"; l.text += prompts::SHRINK } else { t.push(super::ai::user(prompts::SHRINK)) }
        let first = t.first().map(|t| t.text.chars().take(30_000).collect::<String>()).unwrap_or_default();
        let r = self.ai.ask(&self.system, &t, "low", &self.stop)?;
        s.add("summary", &format!("{first}\n\n[Summary of the work so far]\n{}", r.text));
        (self.note)("shrink", "");
        Ok(())
    }
}
/// Hỏi một câu cần trả lời bằng JSON; sai dạng thì hỏi lại một lần.
pub fn typed(ai: &Ai, system: &str, q: &str, effort: &str, stop: &Stop, good: &dyn Fn(&V) -> Result<(), String>) -> Result<(V, u64), String> {
    let (mut t, mut spent, mut last) = (vec![super::ai::user(q)], 0, String::new());
    for _ in 0..3 {
        let r = ai.ask(system, &t, effort, stop)?;
        spent += r.tokens;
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
        assert_eq!(written("```lean\ntheorem a : b := c\n```\nrồi\n```lean\ntheorem x : a := b\n```\nxong"), [Move::Lean("theorem x : a := b".into())]);
        assert!(written("Bí. ```lean\n#check a\n```").is_empty() && written("@done\nabc\n@end").len() == 1);
    }
    #[test] fn reads_moves() {
        let m = moves("Nghĩ…\n@search add comm\n@lean\n```lean\nimport Mathlib\ntheorem x : a := b\n```\n@end\n@read Nat.add_comm\n@done\nabc\n");
        assert_eq!(m, [Move::Search("add comm".into()), Move::Lean("theorem x : a := b".into()), Move::Read("Nat.add_comm".into()), Move::Done("abc".into())]);
        assert!(moves("@[simp] theorem\nemail@x").is_empty());
    }
    #[test] fn history_is_a_tree() {
        let p = std::env::temp_dir().join(format!("{}-cay-{}.jsonl", crate::ID, std::process::id()));
        let _ = fs::remove_file(&p);
        let mut s = Session::open(p.clone());
        let a = s.add("user", "đề"); s.add("assistant", "hướng 1"); s.leaf = Some(a); s.add("steer", "thử khác"); s.add("assistant", "hướng 2");
        assert_eq!(s.turns().iter().map(|t| &*t.text).collect::<Vec<_>>(), ["đề\n\nthử khác", "hướng 2"]);
        let s = Session::open(p.clone()); // mở lại từ tệp
        assert!(s.list.len() == 4 && s.turns().len() == 2);
        let mut s = s; s.add("summary", "tóm"); assert_eq!(s.turns().len(), 1);
        fs::remove_file(p).unwrap();
    }
}
