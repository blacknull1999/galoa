//! Nói chuyện về một bài. Mô hình trả lời như chat thường; khi đề đã đủ dữ kiện nó tự ra lệnh giải, đang giải thì chuyển lời dặn cho hội đồng.
use super::{ai::{Ai, Reply, Stop, Turn}, project::{cut, Line, Project, STAGES}, prompts, Event};
use std::sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc::Sender, Arc, Mutex};

/// Chỗ duy nhất giữ một bài đang mở: người chat và dây chuyền giải cùng sửa ở đây nên không đè lên nhau.
pub struct Room { p: Mutex<Project>, /** Bài đã xoá thì không ghi lại nữa. */ gone: AtomicBool, /** Lượt trả lời đang chạy. */ pub talk: Mutex<Option<Stop>>, out: Sender<Event>, wake: fn() }
impl Room {
    pub fn new(p: Project, out: Sender<Event>, wake: fn()) -> Room { Room { p: Mutex::new(p), gone: AtomicBool::new(false), talk: Mutex::new(None), out, wake } }
    pub fn get(&self) -> Project { self.p.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    /// Sửa, lưu, rồi báo giao diện; báo khi còn giữ khoá để tin cũ không tới sau tin mới.
    pub fn edit<T>(&self, f: impl FnOnce(&mut Project) -> T) -> T {
        let mut p = self.p.lock().unwrap_or_else(|e| e.into_inner());
        let t = f(&mut p);
        if !self.gone.load(SeqCst) { let _ = p.save(); let _ = self.out.send(Event::Project(Arc::new(p.clone()))); (self.wake)() }
        t
    }
    pub fn delete(&self) { let p = self.p.lock().unwrap_or_else(|e| e.into_inner()); self.gone.store(true, SeqCst); p.delete() }
    pub fn gone(&self) -> bool { self.gone.load(SeqCst) }
}

#[derive(Debug, Default, PartialEq)] pub struct Answer { pub text: String, /** Đề đã chốt, bắt đầu giải. */ pub solve: Option<String>, /** Đề đó là bài hình. */ pub geometry: Option<bool>, /** Lời dặn cho hội đồng. */ pub hint: Option<String>, /** Câu hỏi, mỗi gợi ý trả lời một dòng bắt đầu bằng `- `. */ pub ask: Option<String>, /** Đề chuẩn chờ người dùng chốt. */ pub form: Option<String> }
/// Tách lời nói khỏi các lệnh `@solve`, `@geometry` (cũng là giải, cho bài hình), `@tell`, `@ask`, `@form`, mỗi lệnh kết thúc bằng `@end`.
pub fn orders(s: &str) -> Answer {
    let (mut a, mut l) = (Answer::default(), s.lines());
    while let Some(x) = l.next() {
        let Some((k, rest)) = ["@solve", "@geometry", "@tell", "@ask", "@form"].iter().find_map(|k| x.trim().strip_prefix(k).filter(|r| !r.starts_with(char::is_alphanumeric)).map(|r| (*k, r.trim()))) else { if x.trim() != "@end" { a.text += x; a.text.push('\n') } continue };
        let (mut b, mut open) = (String::new(), true);
        for y in std::iter::once(rest).chain(l.by_ref()) { if let Some((z, _)) = y.split_once("@end") { b += z; open = false } else { b += y; b.push('\n') } if !open { break } }
        let b = b.trim().to_string();
        if k == "@solve" || k == "@geometry" { a.geometry = Some(k == "@geometry") } else if b.is_empty() { continue }
        *(match k { "@solve" | "@geometry" => &mut a.solve, "@tell" => &mut a.hint, "@ask" => &mut a.ask, _ => &mut a.form }) = Some(b);
    }
    a.text = a.text.trim().into();
    a
}
/// Tình trạng của bài, đưa cho mô hình để nó trả lời đúng.
fn state(p: &Project) -> String {
    if !p.settled { return "not started; the problem is not settled yet".into() }
    let step = ["formal statement", "solving and cutting into lemmas", "proving the lemmas", "splitting what is stuck", "shortening", "final check and prose", "finished"][p.stage.min(STAGES)];
    let mut s = format!("problem: {}\nstep: {step} ({})\n", cut(&p.input, 3000), if p.running { "running" } else if p.stage >= STAGES { "done" } else { "stopped" });
    if !p.error.is_empty() { s += &format!("error: {}\n", cut(&p.error, 400)) }
    if !p.note.is_empty() { s += &match p.note.strip_prefix(super::flow::SURE) { Some(w) => format!("the formal statement is false, Lean has proved its negation: {}\n", cut(w, 600)), None => format!("a model claimed that the statement is false, nothing has verified that: {}\n", cut(&p.note, 600)) } }
    if !p.geo.is_empty() { s += &format!("geometry problem, handled by the geometry prover instead of Lean; proved and re-checked in full: {}\n{}\n", p.solved(), cut(&super::geo::script(&p.geo), 8000)) }
    if !p.code.is_empty() { s += &format!("accepted by the Lean kernel in full: {}\nLean file:\n{}\n", p.graph.solved(), cut(&p.code, 6000)) }
    if p.stage >= STAGES { for c in &p.text.proof { s += &format!("prose of {}: {}\n", c.name, cut(&c.text, 2500)) } }
    else { for l in p.log.iter().rev().take(8).rev() { s += &format!("[{} {}] {}\n", l.who, l.kind, cut(&l.text, 300)) } }
    s
}
fn turns(p: &Project) -> Vec<Turn> {
    let mut o: Vec<Turn> = vec![];
    for l in p.chat.iter().skip(p.chat.len().saturating_sub(60)).filter(|l| l.kind != "error") {
        let (user, text) = (l.who == "user", if matches!(&*l.kind, "go" | "ask" | "form") { format!("@{}\n{}\n@end", if l.kind == "go" { if p.geometry == Some(true) { "geometry" } else { "solve" } } else { &l.kind }, l.text) } else { cut(&l.text, 12_000) });
        match o.last_mut() { Some(t) if t.user == user => { t.text += "\n\n"; t.text += &text } None if !user => {} _ => o.push(Turn { user, text }) }
    }
    if let Some(t) = o.last_mut() { t.text = format!("<state>\n{}\n</state>\n\n{}", state(p).trim(), t.text) }
    o
}
/// Trả lời tin mới nhất. Tệp kèm được chép ra chữ trước, một lần, và nằm lại trong câu của người dùng.
/// Agent đầu lỗi thì agent sau trả lời thay. `aloud` là câu trả lời sẽ được đọc to.
pub fn reply(ais: &[Arc<Ai>], room: &Room, stop: &Stop, aloud: bool) -> Result<Answer, String> {
    let first = |go: &dyn Fn(&Ai) -> Result<Reply, String>| { let mut why = None; let k = super::ai::lead(ais); for a in ais.iter().skip(k).chain(ais.iter().take(k)) { match go(a) { Err(e) if !stop.on() => { why.get_or_insert(e); } r => return r } } Err(why.unwrap_or_else(|| "NO_KEY".into())) };
    let p = room.get();
    if !p.files.is_empty() {
        let r = first(&|ai| ai.read(&p.files, stop))?;
        room.edit(|p| { p.files.clear(); p.spent += r.tokens; if let Some(l) = p.chat.iter_mut().rev().find(|l| l.who == "user") { l.text = format!("{}\n\n{}", l.text, r.text.trim()) } });
    }
    let p = room.get();
    let Reply { text, tokens, .. } = first(&|ai| ai.ask(&(prompts::chat(prompts::LANGS[p.lang.min(3)]) + if aloud { prompts::ALOUD } else { "" }), &turns(&p), "low", stop))?;
    room.edit(|p| p.spent += tokens);
    Ok(orders(&text))
}
impl Project {
    pub fn tell(&mut self, who: &str, kind: &str, text: &str) { if !text.trim().is_empty() { self.chat.push(Line { who: who.into(), kind: kind.into(), text: text.trim().into() }) } }
    /// Số tin người dùng đã gửi.
    pub fn asks(&self) -> usize { self.chat.iter().filter(|l| l.who == "user").count() }
    /// Chốt đề. Người dùng chỉ gửi một tin thì giữ nguyên văn, không dùng bản viết lại; `s` rỗng là lấy đề chuẩn vừa đưa ra, chưa có thì gom mọi tin.
    pub fn settle(&mut self, s: &str) {
        let form = self.chat.iter().rev().find(|l| l.kind == "form").map(|l| l.text.clone()).filter(|_| s.is_empty());
        let s = form.as_deref().unwrap_or(s);
        let mine: Vec<&str> = self.chat.iter().filter(|l| l.who == "user").map(|l| l.text.as_str()).collect();
        let one = mine.len() < 2 && form.is_none();
        self.input = if one || s.is_empty() { mine.join("\n\n") } else { s.into() };
        if !one { self.title = cut(self.input.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim(), 70); let s = self.input.clone(); self.tell("ai", "go", &s) }
        self.settled = true;
    }
    /// Đổi đề giữa chừng: giữ cuộc nói chuyện, bỏ mọi thứ đã làm cho đề cũ.
    pub fn restart(&mut self, s: &str) {
        for f in std::fs::read_dir(self.dir()).into_iter().flatten().flatten() { if f.path().extension().is_some_and(|e| e == "jsonl" || e == "false") { let _ = std::fs::remove_file(f.path()); } }
        let mut p = Project::new(s.into(), self.lang);
        (p.id, p.chat, p.talking, p.spent, p.pasted, p.settled) = (self.id.clone(), std::mem::take(&mut self.chat), self.talking, self.spent, false, true);
        p.tell("ai", "go", s);
        *self = p;
    }
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn reads_orders() {
        assert_eq!(orders("Xin chào!\nEmail a@solve.vn"), Answer { text: "Xin chào!\nEmail a@solve.vn".into(), ..Default::default() });
        let a = orders("Rõ rồi.\n\n@solve\nCho n.\nChứng minh n = n.\n@end\n@tell dùng quy nạp @end\nChờ nhé.");
        assert_eq!((&*a.text, a.solve.as_deref(), a.hint.as_deref()), ("Rõ rồi.\n\nChờ nhé.", Some("Cho n.\nChứng minh n = n."), Some("dùng quy nạp")));
        assert_eq!(orders("@solve\nthiếu kết thúc").solve.unwrap(), "thiếu kết thúc");
        let a = orders("Còn thiếu một chỗ.\n@ask\nn lấy ở đâu?\n- ℕ\n- ℤ\n@end");
        assert!(a.text == "Còn thiếu một chỗ." && a.ask.unwrap() == "n lấy ở đâu?\n- ℕ\n- ℤ" && orders("@form\nCho n ∈ ℕ.\n@end").form.unwrap() == "Cho n ∈ ℕ.");
        let a = orders("Bài hình.\n@geometry\nCho tam giác ABC.\n@end");
        assert!(a.geometry == Some(true) && a.solve.unwrap() == "Cho tam giác ABC." && orders("@solve\nx\n@end").geometry == Some(false) && orders("chào").geometry.is_none());
        assert!(orders("@tell @end").hint.is_none() && orders("@solved x").solve.is_none());
    }
    #[test] fn settles_the_problem() {
        let mut p = Project::with("Chứng minh 1 = 1", 3, &[]).unwrap();
        assert!(!p.settled && p.asks() == 1);
        let mut q = p.clone();
        q.settle("bản viết lại"); // một tin thì giữ nguyên văn của người dùng
        assert!(q.settled && q.input == "Chứng minh 1 = 1" && q.chat.len() == 1);
        p.tell("ai", "", "Trên tập nào?"); p.tell("user", "", "Số thực");
        let mut q = p.clone(); q.tell("ai", "form", "Đề chuẩn"); q.settle(""); assert!(q.input == "Đề chuẩn" && q.settled); // bấm nút chốt
        p.settle("Chứng minh 1 = 1 trong ℝ");
        assert!(p.input == "Chứng minh 1 = 1 trong ℝ" && p.title == p.input && p.chat.last().unwrap().kind == "go");
        let t = turns(&p);
        assert!(t.len() == 4 && t[0].user && t[3].text.contains("@solve") && t[3].text.contains("<state>"));
        p.stage = 3; p.code = "x".into(); p.restart("Đề khác");
        assert!(p.stage == 0 && p.code.is_empty() && p.settled && p.input == "Đề khác" && p.chat.len() == 5);
        assert!(Project::with("theorem a : 1 = 1 := rfl", 0, &[]).unwrap().settled);
    }
}
