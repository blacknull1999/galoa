//! Dây chuyền của một bài: phát biểu → lời giải và khung bổ đề → chứng minh bổ đề → tách chỗ kẹt → rút gọn → kiểm lại và kể bằng lời. Bước nào xong thì lưu ngay, nên dừng rồi làm tiếp được.
//! Bài hình đi đường ngắn hơn: dịch đề → bộ giải hình → kể bằng lời; bộ giải bó tay thì quay về đường của Lean.
//! Việc nào máy và Lean làm được thì không hỏi AI. Chỉ nhân Lean quyết định một chứng minh có đúng không; mô hình chỉ đề xuất.
use super::{hash, agent::{self, End, Job, Mail, Session}, ai::{self, Ai, Stop, Turn}, geo, graph::{same_claim, short, Graph, Raw, State, SOUND}, json::V, lean, project::{cut, links, Card, Project, Text, STAGES, STEPS}, prompts, chat::Room};
use std::{collections::HashSet, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Arc, Mutex}};

pub struct Run { /** Các agent, ít nhất một. */ pub ais: Vec<Arc<Ai>>, /** Agent từng lỗi: việc sau đưa cho agent khác trước. */ pub down: AtomicUsize, pub room: Arc<Room>, pub stop: Stop, pub mail: Mail }
type Res<T> = Result<T, String>;
/// Chỗ của một khai báo trong tệp: phần trước, chính nó, phần sau.
struct Slot { before: String, decl: String, after: String }
impl Slot {
    fn new(code: &str, raw: &Raw, name: &str) -> Res<Slot> {
        let d = raw.find(name).ok_or_else(|| format!("`{name}` not found"))?;
        let l: Vec<&str> = code.lines().collect();
        let (a, b) = (d.from.max(1) - 1, d.to.min(l.len()));
        if a >= b { return Err(format!("`{name}` not found")) }
        Ok(Slot { before: l[..a].join("\n"), decl: l[a..b].join("\n"), after: l[b..].join("\n") })
    }
    fn with(&self, block: &str) -> String { [&self.before, block, &self.after].into_iter().filter(|s| !s.trim().is_empty()).map(|s| s.trim_matches('\n')).collect::<Vec<_>>().join("\n\n") }
}
/// Mở đầu ghi chú "đề sai" đã được Lean xác nhận. Bài cũ không có dấu này vì khi đó chỉ là lời AI.
pub const SURE: &str = "LEAN|";
/// Phát biểu do app viết, AI chỉ được viết phần chứng minh.
fn denial(code: &str, name: &str, body: &str) -> String { format!("{}\n\ntheorem goal_is_false : ¬ (type_of% @{name}) := by\n{}\n", code.trim_end(), body.lines().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n")) }
fn denied(r: &Raw) -> Res<()> {
    let d = r.find("goal_is_false").ok_or("the theorem goal_is_false is missing")?;
    if d.axioms.iter().any(|a| !SOUND.contains(&&**a)) { return Err("the proof of the negation must be complete, without `sorry`".into()) }
    Ok(())
}
/// Tên một định lý dùng làm tên tệp.
fn tag(name: &str) -> String { short(name).chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect() }
/// Những khai báo còn bỏ trống, theo thứ tự trong tệp.
fn open(r: &Raw) -> Vec<String> { Graph::new(r, "", "goal").nodes.into_iter().filter(|n| n.state == State::Open).map(|n| n.name).collect() }
/// Ba phần của một định lý trong mã: những gì đứng trước từ khoá, phát biểu sau tên, và vị trí của `:=`.
struct Head { pre: String, says: String, end: usize }
fn head(decl: &str) -> Option<Head> {
    let p = lean::plain(decl);
    let key = ["theorem", "lemma"].iter().filter_map(|k| p.match_indices(k).map(|x| (x.0, k.len())).find(|(i, n)| !p[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') && p[i + n..].starts_with(char::is_whitespace))).min()?;
    let from = key.0 + key.1 + p[key.0 + key.1..].find(|c: char| !c.is_whitespace())?;
    let name = from + p[from..].find(|c: char| c.is_whitespace() || "([{⦃:".contains(c))?;
    let mut deep = 0;
    let end = p[name..].char_indices().find(|(i, c)| { match c { '(' | '[' | '{' | '⟨' | '⦃' => deep += 1, ')' | ']' | '}' | '⟩' | '⦄' => deep -= 1, _ => {} } deep == 0 && p[name + i..].starts_with(":=") })?.0 + name;
    // Chỉ giữ những lệnh dạng `… in`, vì phát biểu có thể cần chúng.
    let pre = p[..key.0].trim();
    let pre = pre.rfind(" in").map_or(String::new(), |i| pre[..i + 3].to_string() + "\n");
    Some(Head { pre, says: decl[name..end].trim_end().into(), end })
}
/// Đặt khối tactic `t` làm chứng minh của khai báo.
fn fit(decl: &str, t: &str) -> Option<String> { Some(format!("{} := by\n{}", decl[..head(decl)?.end].trim_end(), indent(t))) }
/// Lùi đều khối tactic hai khoảng trắng, bỏ chữ `by` thừa ở đầu.
fn indent(t: &str) -> String {
    let t = t.trim_matches('\n').trim_end();
    let s = t.trim_start();
    let t = match s.strip_prefix("by").filter(|r| r.starts_with(char::is_whitespace)) { Some(r) => r.trim_start_matches(' ').trim_matches('\n'), None => t };
    let l: Vec<&str> = t.lines().collect();
    let far = |s: &&str| s.len() - s.trim_start().len();
    let gap = l.iter().filter(|s| !s.trim().is_empty()).map(far).min().unwrap_or(0);
    // Dòng đầu dính ngay sau thẻ thì phần còn lại lùi theo chính nó.
    let rest = l.iter().skip(1).filter(|s| !s.trim().is_empty()).map(far).min().unwrap_or(0);
    let gap = if gap == 0 && l.len() > 1 && s.starts_with("by") { rest } else { gap };
    l.iter().enumerate().map(|(i, s)| if s.trim().is_empty() { String::new() } else { format!("  {}", if i == 0 { s.trim_start() } else { &s[gap.min(far(s))..] }) }).collect::<Vec<_>>().join("\n")
}
/// Mọi đoạn `<k …>…</k>`: phần thuộc tính và phần thân.
fn tags<'a>(s: &'a str, k: &str) -> Vec<(&'a str, &'a str)> {
    let (a, b, mut o, mut r) = (format!("<{k}"), format!("</{k}>"), vec![], s);
    while let Some(i) = r.find(&a) {
        r = &r[i + a.len()..];
        if !r.starts_with(['>', ' ']) { continue }
        let (Some(j), Some(e)) = (r.find('>'), r.find(&b)) else { break };
        if j < e { o.push((&r[..j], r[j + 1..e].trim_matches('\n'))) }
        r = &r[e + b.len()..];
    }
    o
}
fn one<'a>(s: &'a str, k: &str) -> &'a str { tags(s, k).first().map_or("", |x| x.1.trim()) }
fn attr<'a>(s: &'a str, k: &str) -> &'a str { s.split_once(&format!("{k}=\"")).and_then(|x| x.1.split_once('"')).map_or("", |x| x.0) }
/// Mã Lean trong câu trả lời.
fn code_in(s: &str) -> Res<String> { let c = lean::body(tags(s, "lean").last().map_or("", |x| x.1)); if c.trim().is_empty() { Err("your answer has no <lean> part".into()) } else { Ok(c) } }
/// Lời giải thành chữ có thẻ, và ngược lại. Người dùng cũng đưa lời giải của mình vào bằng dạng này.
fn write(t: &Text, goal: &str) -> String {
    let mut o = format!("<title>{}</title>\n<abstract>{}</abstract>\n<problem>{}</problem>\n", t.title, t.subtitle, t.intro);
    for c in &t.cards { o += &if c.name == goal { format!("<theorem>{}</theorem>\n", c.text) } else { format!("<def name=\"{}\" title=\"{}\">\n{}\n</def>\n", c.name, c.title, c.text) } }
    for c in &t.proof { o += &if c.name == goal { format!("<proof>\n{}\n</proof>\n", c.text) } else { format!("<lemma name=\"{}\" title=\"{}\">\n{}\n</lemma>\n", c.name, c.title, c.text) } }
    o
}
pub fn read(s: &str, goal: &str) -> Text {
    let ok = |s: &str| s.trim().replace('$', "");
    let card = |name: &str, title: &str, text: &str| Card { name: name.into(), title: ok(title), text: ok(text) };
    let many = |k: &str| tags(s, k).into_iter().map(|(a, b)| card(attr(a, "name"), attr(a, "title"), b)).collect::<Vec<_>>();
    let main = |k: &str| Some(one(s, k)).filter(|x| !x.is_empty()).map(|x| card(goal, "", x));
    // Không có thẻ nào thì cả đoạn là lời giải.
    let all = if s.contains("</proof>") { main("proof") } else { Some(card(goal, "", s)).filter(|c| !c.text.is_empty()) };
    Text { title: ok(one(s, "title")), subtitle: ok(one(s, "abstract")), intro: ok(one(s, "problem")), cards: many("def").into_iter().chain(main("theorem")).collect(), proof: many("lemma").into_iter().chain(all).collect() }
}
/// Tệp mã với chứng minh của các định lý được bỏ đi, dừng sau khai báo `last`: đủ để biết dùng được gì mà ngắn.
fn brief(code: &str, r: &Raw, last: &str) -> String {
    let l: Vec<&str> = code.lines().collect();
    let end = r.find(last).map_or(l.len(), |d| d.to.min(l.len()));
    let mut o: Vec<String> = l[..end].iter().map(|s| s.to_string()).collect();
    for d in r.decls.iter().filter(|d| d.kind == "theorem" && d.from > 0 && d.to <= end && d.from <= d.to) {
        let s = l[d.from - 1..d.to].join("\n");
        let Some(h) = head(&s) else { continue };
        if s.trim_end().ends_with("sorry") || o[d.from - 1].is_empty() { continue }
        for x in &mut o[d.from - 1..d.to] { x.clear() }
        o[d.from - 1] = s[..h.end].trim_end().into();
    }
    let mut s = o.join("\n");
    while s.contains("\n\n\n") { s = s.replace("\n\n\n", "\n\n") }
    s.trim_matches('\n').into()
}
/// Riêng phát biểu chính và những định nghĩa nó dựa vào. Tách ra không được nguyên vẹn thì giữ cả tệp.
fn claim_of(code: &str, r: &Raw, goal: &str, stop: &Stop) -> String {
    let go = || -> Option<String> {
        let l: Vec<&str> = code.lines().collect();
        let cut = |d: &super::graph::Decl| l.get(d.from.max(1) - 1..d.to.min(l.len())).map(|x| x.join("\n"));
        let g = Graph::new(r, code, goal);
        let mut need = g.chain(g.goal?);
        need.sort_by_key(|&i| g.nodes[i].from);
        let mut o: Vec<String> = need.into_iter().filter(|&i| Some(i) != g.goal).map(|i| g.nodes[i].code.clone()).collect();
        let s = cut(r.find(goal)?)?;
        o.push(format!("{} := by sorry", s[..head(&s)?.end].trim_end()));
        let o = o.join("\n\n");
        let c = lean::check(&o, true, &|| stop.on()).ok().filter(|c| c.ok)?;
        same_claim(r, c.raw.as_ref()?, goal).ok().map(|_| o)
    };
    go().unwrap_or_else(|| code.into())
}
/// Các cách tự động thử cho một phát biểu.
fn tactics(says: &str) -> Vec<String> {
    let mut o: Vec<String> = ["intros; first | omega | positivity | linarith | nlinarith", "grind", "simp_all", "norm_num at *", "aesop", "plausible"].map(String::from).into();
    // Bất đẳng thức trên số thực hay cần bình phương của các hiệu.
    let mut v: Vec<&str> = vec![];
    for (i, _) in says.match_indices(" : ℝ") { if let Some(j) = says[..i].rfind(['(', '{']) { v.extend(says[j + 1..i].split_whitespace().filter(|w| w.chars().all(char::is_alphanumeric))) } }
    v.truncate(4);
    let sq: Vec<String> = (0..v.len()).flat_map(|i| { let v = &v; std::iter::once(format!("sq_nonneg {}", v[i])).chain((i + 1..v.len()).map(move |j| format!("sq_nonneg ({} - {})", v[i], v[j]))) }).collect();
    if !sq.is_empty() { o.insert(1, format!("nlinarith [{}]", sq.join(", "))); }
    if !v.is_empty() && says.contains('/') { o.insert(2, "first | (rw [div_lt_iff₀ (by linarith)] at *; nlinarith) | (rw [lt_div_iff₀ (by linarith)] at *; nlinarith) | (field_simp; nlinarith)".into()) }
    o
}
/// Cách trả lời của người lập khung cho một định lý.
enum Plan { Cut(String, String), False(String) }

fn need(lean: bool) -> Res<()> { if lean { Ok(()) } else { Err("NO_LEAN".into()) } }
impl Run {
    pub fn edit<T>(&self, f: impl FnOnce(&mut Project) -> T) -> T { self.room.edit(f) }
    fn get(&self) -> Project { self.room.get() }
    fn note(&self, who: &str, kind: &str, text: &str) {
        // Lượt nói của mô hình kèm số token đã dùng ở đầu.
        let (n, text) = text.split_once('\u{1f}').map_or((0, text), |(n, t)| (n.parse().unwrap_or(0), t));
        let id = self.edit(|p| { p.spent += n; p.say(who, kind, text); p.id.clone() });
        super::log::add(&format!("{id} · {who}"), &format!("{kind} {text}"))
    }
    fn halt(&self) -> bool { self.stop.on() }
    /// Đưa một việc cho agent `first`; nó lỗi thì agent kế tiếp làm thay, đến khi hết agent. Mô hình nhỏ chỉ thay khi không còn ai.
    fn with<'a, T>(&'a self, first: usize, go: &mut dyn FnMut(&'a Ai) -> Res<T>) -> Res<T> {
        let n = self.ais.len();
        let mut l: Vec<usize> = (0..n).map(|i| (first + i) % n).collect();
        l.sort_by_key(|&i| (self.down.load(SeqCst) >> i & 1, i != first % n && self.ais[i].small()));
        let mut why = Err("NO_KEY".into());
        for i in l {
            why = go(&self.ais[i]);
            match &why { Err(e) if !self.halt() && e != "STOPPED" => { self.down.fetch_or(1 << i, SeqCst); self.note(&self.ais[i].title(), "", e) } _ => return why }
        }
        why
    }
    /// Agent giỏi nhất: phát biểu, giải và chia nhỏ.
    fn brain(&self) -> usize { ai::lead(&self.ais) }
    /// Bài hình khó còn sót lại: Opus qua Claude Code, không có thì agent giỏi nhất.
    fn deep(&self) -> usize { self.ais.iter().position(|a| a.tool == ai::CLAUDE && a.model.contains("opus")).unwrap_or(self.brain()) }
    /// Các agent chứng minh bổ đề, người lập khung đứng đầu.
    fn team(&self) -> Vec<usize> { let b = self.brain(); std::iter::once(b).chain((0..self.ais.len()).filter(|&i| i != b && !self.ais[i].small())).collect() }
    /// Người so phát biểu với đề: không phải người đã viết nó, khi có từ hai agent.
    fn judge_seat(&self) -> usize { let b = self.brain(); self.team().get(1).copied().or((0..self.ais.len()).find(|&i| i != b)).unwrap_or(b) }
    /// Việc chữ nghĩa thì mô hình nhỏ làm là đủ.
    fn clerk(&self) -> usize { self.ais.iter().position(|a| a.small()).unwrap_or(self.brain()) }
    /// Hỏi bằng chữ, máy chấm ngay; sai thì gửi đúng lỗi đó vào cùng cuộc nói chuyện. None là hết lượt mà chưa được.
    #[allow(clippy::too_many_arguments)]
    fn press<T>(&self, first: usize, who: &str, system: &str, q: &str, effort: &str, tries: usize, good: &dyn Fn(&str) -> Res<T>) -> Res<Option<T>> {
        self.with(first, &mut |ai| {
            let mut t = vec![ai::user(q)];
            for _ in 0..tries {
                for m in self.mail.take() { self.note(who, "steer", &m); if let Some(l) = t.last_mut() { l.text += &format!("\n\n[Message from the user]\n{m}") } }
                let r = ai.ask(system, &t, effort, &self.stop)?;
                self.note(&format!("{who} · {}", ai.title()), "say", &format!("{}\u{1f}{}", r.tokens, r.text));
                match good(&r.text) {
                    Ok(x) => return Ok(Some(x)),
                    Err(_) if self.halt() => return Err("STOPPED".into()),
                    Err(e) => { if [prompts::GEOMETRY, prompts::STEPS].contains(&system) { self.note("Geometry", "draw", &e) } else { self.note("Lean", "lean", &e) } t.push(Turn { user: false, text: r.text }); t.push(ai::user(format!("This was not accepted:\n{e}\n\nSend the corrected answer in full, in the same form."))) }
                }
            }
            Ok(None)
        })
    }
    fn check(&self, code: &str, full: bool) -> Res<lean::Check> { lean::check(code, full, &|| self.halt()) }

    pub fn go(&self) {
        self.edit(|p| { p.running = true; p.error.clear(); if p.stage >= p.until { p.until = 0 } p.model = { let mut l: Vec<String> = self.ais.iter().map(|a| a.title()).collect(); l.dedup(); l.join(", ") } });
        // Nạp Mathlib ngay từ đầu, trong lúc AI còn đang đọc đề.
        if super::ready() && self.get().stage < STAGES - 1 && self.get().geometry != Some(true) { for side in [false, true] { let stop = self.stop.clone(); std::thread::spawn(move || { let _ = lean::open(side, &|| stop.on()); }); } }
        let r = (|| loop {
            let p = self.get();
            if self.halt() || p.stage >= STAGES || p.until > 0 && p.stage >= p.until { return Ok(()) }
            // Bài hình không cần Lean. Bài khác mà máy chưa có Lean thì dừng ở đây, cài xong bấm làm tiếp.
            if p.geo.is_empty() && (p.pasted || p.stage > 0 || p.geometry == Some(false)) { need(super::ready())? }
            // Đề sai thì các bước giữa không còn gì để làm.
            if p.note.is_empty() || p.stage == 5 { match p.stage { 0 => self.formal()?, 1 => self.solve()?, 2..=4 if !p.geo.is_empty() => {} 2 => self.lemmas()?, 3 => self.branch()?, 4 => self.shorten()?, _ => self.write()? } }
            if self.halt() { return Ok(()) }
            // Bộ giải hình bó tay thì bài quay về bước đầu, đi luồng Lean.
            if self.get().stage >= p.stage { self.edit(|q| q.stage = p.stage + 1) }
        })();
        lean::rest();
        let stopped = self.halt();
        self.edit(|p| { p.running = false; if let Err(e) = r { if !stopped { p.error = e } } });
    }

    /// Đã biên dịch, giữ nguyên phát biểu của `keep`, không dùng tiên đề lạ.
    fn sound(&self, base: &Raw, c: lean::Check, keep: &[&str]) -> Res<Raw> {
        let r = match (c.ok, c.raw.clone()) { (true, Some(r)) => r, _ => return Err(c.say(5000)) };
        for k in keep { same_claim(base, &r, k)? }
        if let Some(a) = r.decls.iter().flat_map(|d| &d.axioms).find(|a| !SOUND.contains(&&***a) && *a != "sorryAx") { return Err(format!("the axiom `{a}` is not allowed")) }
        Ok(r)
    }
    fn raw(&self, code: &str) -> Res<Raw> { let c = self.check(code, true)?; match (c.ok, c.raw.clone()) { (true, Some(r)) => Ok(r), _ => Err(c.say(1500)) } }
    /// Các định lý còn trống của bản đang có.
    fn holes(&self) -> Res<Vec<String>> { Ok(open(&self.raw(&self.get().code)?)) }
    fn keep(&self, code: &str) -> Res<()> { let r = self.raw(code)?; self.edit(|p| { p.graph = Graph::new(&r, code, &p.goal); p.code = code.into() }); Ok(()) }
    /// Điều để lại về một định lý, qua cả những lần dừng rồi chạy tiếp: phản ví dụ của nó (`false`).
    fn left(&self, name: &str) -> Option<String> { std::fs::read_to_string(self.get().dir().join(format!("{}.false", tag(name)))).ok() }
    fn refute(&self, name: &str, why: &str) {
        self.note("Lean", "wrong", &format!("{}: {why}", short(name)));
        if name == self.get().goal {
            // Nói cả đề sai là chuyện lớn: chỉ nhận khi Lean chứng minh được phủ định. Không được thì coi như chưa giải ra, và không hỏi lại lần nữa.
            if self.get().log.iter().any(|l| l.text == "DOUBT|") { return }
            match self.disprove(name, why) { Ok(true) => self.edit(|p| p.note = format!("{SURE}{}", cut(why, 600))), _ if self.halt() => {} _ => self.note("Lean", "", "DOUBT|") }
        } else { let _ = std::fs::write(self.get().dir().join(format!("{}.false", tag(name))), cut(why, 1500)); }
    }

    /// Biến phản ví dụ của AI thành chứng minh Lean cho phủ định của `name`.
    fn disprove(&self, name: &str, why: &str) -> Res<bool> {
        let code = self.get().code;
        let good = |s: &str| {
            let body = tags(s, "lean").last().map_or("", |x| x.1).trim_matches(['\n', '\r']).to_string();
            if body.trim().is_empty() { return Err("your answer has no <lean> part".to_string()) }
            denied(&self.sound(&self.raw(&code)?, self.check(&denial(&code, name, &body), true)?, &[name])?)
        };
        Ok(self.press(self.brain(), "Prover", prompts::PROVE, &prompts::disprove(&code, name, why), "medium", 3, &good)?.is_some())
    }

    // 1. Đề bài thành phát biểu Lean, rồi người khác dịch ngược để so với đề.
    fn formal(&self) -> Res<()> {
        let p = self.get();
        if p.pasted {
            let code = lean::body(&p.input);
            let r = self.raw(&code)?;
            let g = Graph::new(&r, &code, "goal");
            let name = g.goal.map(|i| g.nodes[i].name.clone()).ok_or("NO_THEOREM")?;
            let claim = claim_of(&code, &r, &name, &self.stop);
            return Ok(self.edit(|p| { p.goal = name; p.claim = claim; p.code = code; p.graph = g }));
        }
        if !p.files.is_empty() {
            let r = self.with(self.clerk(), &mut |ai| ai.read(&p.files, &self.stop))?;
            self.note("Reader", "read", &format!("{}\u{1f}{}", r.tokens, r.text));
            self.edit(|p| {
                if p.input.is_empty() { p.title = cut(r.text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim(), 70) }
                p.input = format!("{}\n\n{}", p.input, r.text.trim()).trim().into();
                p.files.clear();
            });
        }
        if self.figure()? { return Ok(()) }
        need(super::ready())?;
        let ask = prompts::formal(&self.get().input);
        let good = |s: &str| -> Res<(String, Raw)> {
            let code = code_in(s)?;
            let c = self.check(&code, true)?;
            let r = c.raw.clone().filter(|_| c.ok).ok_or_else(|| c.say(5000))?;
            if r.find("goal").is_none_or(|d| d.kind != "theorem") { return Err("the file must end with `theorem goal`".into()) }
            if open(&r) != ["goal"] { return Err("exactly one `sorry` is expected, as the proof of `goal`".into()) }
            if r.decls.iter().flat_map(|d| &d.axioms).any(|a| !SOUND.contains(&&**a) && a != "sorryAx") { return Err("extra axioms are not allowed".into()) }
            Ok((code, r))
        };
        // Một mình agent dẫn đầu dịch: đo trên 186 đề ProofNet# không câu nào lệch, nên không tốn lượt đối chiếu. Agent khác chỉ thay khi nó bí.
        let mut got = None;
        for who in [self.brain(), self.judge_seat()] { if got.is_none() { got = self.press(who, "Statement", prompts::STATE, &ask, "medium", 6, &good)? } }
        let (code, r) = got.ok_or("NO_STATEMENT")?;
        // Điều kiện AI thêm vì đề thiếu hoặc sai thì phải cho người dùng thấy.
        let more = code.lines().filter_map(|l| l.trim().strip_prefix("-- added:")).map(|l| l.trim().to_string()).collect();
        Ok(self.edit(|p| { p.graph = Graph::new(&r, &code, "goal"); p.claim = code.clone(); p.code = code; p.issues = more; p.checked = true }))
    }
    /// Bài hình thì dịch sang ngôn ngữ dựng hình, vẽ thử ngay để bắt lỗi dịch. `false` là bài này đi luồng Lean.
    fn figure(&self) -> Res<bool> {
        let p = self.get();
        if p.geometry == Some(false) { return Ok(false) }
        let l = self.press(self.brain(), "Statement", prompts::GEOMETRY, &prompts::geometry(&p.input, &geo::words()), "medium", 5, &|s| geo::read(s, &self.stop))?.unwrap_or_default();
        let on = !l.is_empty();
        self.edit(|p| { p.geometry = Some(on); if on { p.claim = l.iter().map(|g| &*g.state).collect::<Vec<_>>().join("\n"); p.checked = true } p.geo = l });
        Ok(on)
    }
    /// Tìm chứng minh cho từng ý của bài hình. Có ý không ra thì cả bài quay lại luồng Lean.
    fn prove(&self) -> Res<()> {
        for (i, mut g) in self.get().geo.into_iter().enumerate() {
            if g.checked > 0 { continue }
            let t = std::time::Instant::now();
            // Bộ kiểm không đồng ý cũng coi như chưa chứng minh được.
            let try_with = |g: &mut _, step| geo::prove(g, step, &self.stop).unwrap_or_else(|e| { self.note("Geometry", "", &e); false });
            let mut r = false;
            for step in geo::STEPS { if !r && !self.halt() { r = try_with(&mut g, step) } }
            // Tự tìm không ra thì AI đoán điểm phụ từ đề, chứng minh vẫn là việc của máy.
            if !r && !self.halt() {
                self.note("Geometry", "", &format!("NO_POINTS|{} ({} s)", g.goal, t.elapsed().as_secs()));
                let p = self.get();
                if let Some(q) = self.press(self.deep(), "Planner", prompts::STEPS, &prompts::steps(&p.input, &g.state, &g.place.join("\n"), &geo::words()), "medium", 3, &|s| geo::plan(s, &g, &self.stop)).unwrap_or_else(|e| { if !self.halt() { self.note("Geometry", "", &e) } None }) { (g, r) = (q, true) }
            }
            if self.halt() { return Ok(()) }
            if !r {
                self.note("Geometry", "", &format!("NO_PROOF|{} ({} s)", g.goal, t.elapsed().as_secs()));
                return Ok(self.edit(|p| { p.geo.clear(); p.claim.clear(); (p.geometry, p.checked, p.stage) = (Some(false), false, 0) }));
            }
            self.note("Geometry", "pass", &format!("{}: {:.1} s, {} + {} ✓{}", g.goal, t.elapsed().as_secs_f64(), g.rows.iter().filter(|r| matches!(&*r.rule, "given" | "made")).count(), g.rows.iter().filter(|r| !matches!(&*r.rule, "given" | "made")).count(), g.extra.iter().map(|e| format!("\n{}: {}", e.0, e.1)).collect::<String>()));
            self.edit(|p| p.geo[i] = g);
        }
        Ok(())
    }
    /// Phát biểu có đúng là đề không. Trả về các chỗ lệch.
    fn judge(&self) -> Res<Vec<String>> {
        let p = self.get();
        let good = |v: &V| if matches!(v.get("ok"), V::Bool(_)) { Ok(()) } else { Err("`ok` is missing".into()) };
        let (v, n) = self.with(self.judge_seat(), &mut |ai| agent::typed(ai, prompts::GRADER, &prompts::faithful(&p.input, &p.claim), "medium", &self.stop, &good))?;
        let mut bad: Vec<String> = if v.b("ok") { vec![] } else { v.get("issues").list().iter().map(|x| x.str().to_string()).collect() };
        if !v.b("ok") && bad.is_empty() { bad.push("?".into()) }
        self.note("Grader", if bad.is_empty() { "pass" } else { "grade" }, &format!("{n}\u{1f}{}\n{}", v.s("says"), bad.join("\n")));
        Ok(bad)
    }

    // 2. Lời giải bằng lời và khung bổ đề, trong một lượt hỏi. Bài dễ thì các cách tự động của Lean làm xong mà không tốn lượt nào.
    fn solve(&self) -> Res<()> {
        if !self.get().geo.is_empty() { return self.prove() }
        let goal = self.get().goal;
        if !self.holes()?.contains(&goal) { return Ok(()) }
        self.auto(false)?;
        if self.halt() || !self.get().note.is_empty() || !self.holes()?.contains(&goal) { return Ok(()) }
        // Cả hai agent đều chưa lập được khung thì bước tách nhánh sẽ thử tiếp trên chính định lý chính.
        for who in self.team().into_iter().take(2) { if let Some(x) = self.plan(who, &goal, "", 6)? { return self.apply(vec![(goal, x)]) } }
        Ok(())
    }
    /// Lập khung cho định lý `name`: các bổ đề nhỏ và chứng minh của nó từ các bổ đề đó.
    fn plan(&self, who: usize, name: &str, more: &str, tries: usize) -> Res<Option<Plan>> {
        let p = self.get();
        let base = self.raw(&p.code)?;
        let slot = Slot::new(&p.code, &base, name)?;
        let top = name == p.goal;
        let was = open(&base);
        let gone: Vec<&String> = was.iter().filter(|n| self.left(n).is_some()).collect();
        let good = |s: &str| -> Res<Plan> {
            let no = one(s, "false");
            if !no.is_empty() { return Ok(Plan::False(no.into())) }
            let b = code_in(s)?;
            let r = self.sound(&base, self.check(&slot.with(&b), true)?, &[&p.goal, name])?;
            if open(&r).iter().any(|n| n == name) { return Err(format!("`{name}` itself must be proved from the lemmas, without `sorry`")) }
            let says = |r: &Raw, n: &str| r.find(n).map(|d| d.sig.split_once(':').map_or("", |x| x.1.trim()).to_string());
            if let Some(n) = open(&r).iter().find(|n| !was.contains(n) && says(&r, n) == says(&base, name)) { return Err(format!("the lemma `{n}` only repeats `{name}`")) }
            let g = Graph::new(&r, "", name);
            if let Some(n) = g.goal.map(|i| g.reach(&[i], |j| g.next(j))).unwrap_or_default().into_iter().find(|&i| gone.iter().any(|n| **n == g.nodes[i].name)) { return Err(format!("`{}` is false and must not be used", g.nodes[n].name)) }
            Ok(Plan::Cut(b, s.into()))
        };
        let ask = prompts::outline(if top && !p.pasted { &p.input } else { "" }, &brief(&p.code, &base, name), name, top.then(|| prompts::LANGS[p.lang.min(3)]), more);
        self.press(who, &format!("{} · {}", if top { "Planner" } else { "Splitter" }, short(name)), prompts::PLAN, &ask, if top { "high" } else { "medium" }, tries, &good)
    }
    /// Đặt các khung vừa lập vào tệp. Khung của cả bài mang theo lời giải bằng lời.
    fn apply(&self, l: Vec<(String, Plan)>) -> Res<()> {
        let mut put = vec![];
        for (n, x) in l { match x { Plan::False(w) => self.refute(&n, &w), Plan::Cut(b, s) => { if n == self.get().goal { self.tell(read(&s, &n)) } put.push((n, b)) } } }
        self.fill(put).map(|_| ())
    }
    /// Nhận lời giải bằng lời.
    fn tell(&self, t: Text) { self.edit(|p| { if !t.title.is_empty() { p.title = t.title.clone() } p.text = t }) }

    /// Thay các khai báo bằng khối mới rồi biên dịch một lần cho tất cả; khối nào có lỗi thì bỏ riêng khối đó. Trả về lỗi của những khối bị bỏ.
    fn fill(&self, mut put: Vec<(String, String)>) -> Res<Vec<(String, String)>> {
        let mut bad = vec![];
        let p = self.get();
        let base = self.raw(&p.code)?;
        let l: Vec<&str> = p.code.lines().collect();
        put.retain(|x| base.find(&x.0).is_some_and(|d| d.from > 0 && d.to <= l.len()));
        while !put.is_empty() {
            put.sort_by_key(|x| base.find(&x.0).map(|d| d.from));
            let (mut out, mut at, mut from): (Vec<&str>, Vec<(usize, usize)>, usize) = (vec![], vec![], 0);
            for (n, b) in &put { let d = base.find(n).unwrap(); out.extend(&l[from..d.from - 1]); let a = out.len() + 1; out.extend(b.trim_matches('\n').lines()); at.push((a, out.len())); from = d.to; }
            out.extend(&l[from..]);
            let new = out.join("\n");
            let keep: Vec<&str> = std::iter::once(&*p.goal).chain(put.iter().map(|x| &*x.0)).collect();
            let err = match self.check(&new, true) {
                Err(e) if self.halt() => return Err(e),
                Err(e) => vec![(None, e)],
                Ok(c) if c.ok => match self.sound(&base, c, &keep).and_then(|r| match open(&r).into_iter().find(|n| put.iter().any(|x| x.0 == *n)) { Some(n) => Err(format!("`{n}` still contains `sorry`")), None => Ok(()) }) { Ok(()) => { self.keep(&new)?; return Ok(bad) } Err(e) => vec![(None, e)] },
                Ok(c) => c.msgs.iter().filter(|m| m.level == "error").map(|m| (at.iter().position(|a| (a.0..=a.1).contains(&m.line)), format!("line {}: {}", m.line, m.text.trim()))).collect(),
            };
            let hit: HashSet<usize> = err.iter().filter_map(|e| e.0).collect();
            if hit.is_empty() {
                // Không rõ lỗi của ai: đặt từng khối một.
                if put.len() == 1 { let (n, _) = put.remove(0); bad.push((n, cut(&err.into_iter().map(|e| e.1).collect::<Vec<_>>().join("\n"), 2500))); break }
                for x in put { bad.extend(self.fill(vec![x])?) }
                return Ok(bad)
            }
            for i in (0..put.len()).rev().filter(|i| hit.contains(i)) { let (n, _) = put.remove(i); bad.push((n, cut(&err.iter().filter(|e| e.0 == Some(i)).map(|e| &*e.1).collect::<Vec<_>>().join("\n"), 2500))) }
        }
        Ok(bad)
    }
    /// Thử nhiều cách cho nhiều khai báo trong một lần biên dịch: mỗi cách là một bản sao đổi tên đặt ngay trước bản gốc. Mỗi kết quả là chứng minh dùng được, hoặc lỗi.
    fn probe(&self, code: &str, base: &Raw, list: &[(String, Vec<String>)], beats: usize, side: bool) -> Res<Vec<Vec<Res<String>>>> {
        let l: Vec<&str> = code.lines().collect();
        let mut put: Vec<(usize, usize, String)> = vec![];
        for (i, (n, ts)) in list.iter().enumerate() {
            let Some((d, h)) = base.find(n).filter(|d| d.from > 0 && d.to <= l.len()).and_then(|d| Some((d, head(&l[d.from - 1..d.to].join("\n"))?))) else { continue };
            for (j, t) in ts.iter().enumerate() { put.push((d.from, i * 100 + j, format!("{}set_option maxHeartbeats {beats} in\ntheorem try_{i}_{j}{}{} := by\n{}", h.pre, if h.says.starts_with(char::is_whitespace) { "" } else { " " }, h.says, indent(t)))) }
        }
        put.sort_by_key(|x| (x.0, x.1));
        let (mut out, mut at, mut from) = (vec![], vec![], 0);
        for (line, key, s) in &put { out.extend(&l[from..line - 1]); from = line - 1; let a = out.len() + 1; out.extend(s.lines()); at.push((a, out.len(), *key)); out.push(""); }
        out.extend(&l[from..]);
        let new = out.join("\n");
        let c = if side { lean::check_aside(&new, false, &|| self.halt()) } else { self.check(&new, false) }?;
        let mut o: Vec<Vec<Res<String>>> = list.iter().map(|x| x.1.iter().map(|_| Err(String::new())).collect()).collect();
        for (a, b, key) in at {
            let (i, j) = (key / 100, key % 100);
            let m: Vec<_> = c.msgs.iter().filter(|m| (a..=b).contains(&m.line)).collect();
            o[i][j] = match m.iter().find(|m| m.level == "error" || m.text.contains("sorry")) {
                Some(m) => Err(m.text.clone()),
                // `exact?` trả lời bằng câu nên dùng.
                None => match m.iter().find_map(|m| m.text.split_once("Try this:")) { Some((_, s)) => { let s = s.trim(); Ok(s.strip_prefix('[').and_then(|s| s.split_once(']')).map_or(s, |x| x.1).trim().into()) } None => Ok(list[i].1[j].clone()) },
            };
        }
        Ok(o)
    }
    /// Lean tự chứng minh những định lý còn trống. `deep` thì chỗ nào chưa xong được tra thêm trong Mathlib. Bắt được phản ví dụ thì ghi lại.
    fn auto(&self, deep: bool) -> Res<()> {
        for last in [false, true] {
            if last && !deep || self.halt() { break }
            let code = self.get().code;
            let r = self.raw(&code)?;
            let l: Vec<&str> = code.lines().collect();
            let todo: Vec<(String, Vec<String>)> = open(&r).into_iter().filter(|n| self.left(n).is_none()).filter_map(|n| { let d = r.find(&n)?; let h = head(&l.get(d.from.max(1) - 1..d.to)?.join("\n"))?; Some((n, if last { vec!["exact?".into()] } else { tactics(&h.says) })) }).collect();
            if todo.is_empty() { break }
            // Hai Lean cùng làm, mỗi lần vài bổ đề. Riêng `exact?` rất tốn bộ nhớ nên chỉ một Lean chạy.
            let (next, got) = (Mutex::new(todo.chunks(if last { 4 } else { 5 })), Mutex::new(vec![]));
            std::thread::scope(|s| for side in [true, false].into_iter().take(if last { 1 } else { 2 }) { let (next, got, code, r) = (&next, &got, &code, &r); s.spawn(move || while let Some(g) = { let x = next.lock().unwrap_or_else(|e| e.into_inner()).next(); x } {
                match self.probe(code, r, g, if last { 200_000 } else { 20_000 }, side) { Ok(o) => got.lock().unwrap_or_else(|e| e.into_inner()).extend(g.iter().map(|x| x.0.clone()).zip(o)), Err(e) => { if self.halt() { return } self.note("Lean", "lean", &e) } }
            }); });
            let mut put = vec![];
            for (n, o) in got.into_inner().unwrap_or_default() {
                let slot = Slot::new(&code, &r, &n)?;
                if let Some(e) = o.iter().filter_map(|x| x.as_ref().err()).find(|e| e.contains("counter-example")) { self.refute(&n, e) }
                else if let Some(b) = o.iter().filter_map(|x| x.as_ref().ok()).find(|t| *t != "plausible").and_then(|t| fit(&slot.decl, t)) { put.push((n, b)) }
            }
            let (n, all) = (put.len(), todo.len());
            let bad = self.fill(put)?;
            self.note("Lean", "tidy", &format!("{} / {all}", n - bad.len()));
        }
        lean::rest();
        Ok(())
    }
    // 3. Chứng minh các bổ đề: Lean tự làm trước, phần còn lại chia cho các agent.
    fn lemmas(&self) -> Res<()> { self.auto(true)?; self.batch() }
    /// Chia các bổ đề còn trống cho các agent, hỏi cùng lúc, mỗi agent một lượt cho cả phần của mình; Lean chấm chung, chỉ bài sai mới gửi lại kèm lỗi.
    fn batch(&self) -> Res<()> {
        let todo: Vec<String> = self.holes()?.into_iter().filter(|n| self.left(n).is_none()).collect();
        if todo.is_empty() || self.halt() { return Ok(()) }
        let p = self.get();
        let r = self.raw(&p.code)?;
        let team = self.team();
        let each = todo.len().div_ceil(team.len()).max(1);
        let mut work: Vec<(usize, Vec<Turn>, Vec<String>)> = todo.chunks(each).zip(&team).map(|(l, &who)| (who, vec![ai::user(prompts::prove(&brief(&p.code, &r, &l[l.len() - 1]), &l.join(", ")))], l.to_vec())).collect();
        for effort in ["low", "medium", "medium"] {
            let fail = Mutex::new(None);
            let got: Vec<(String, String)> = std::thread::scope(|s| {
                let l: Vec<_> = work.iter_mut().filter(|w| !w.2.is_empty()).map(|w| { let fail = &fail; s.spawn(move || {
                    for m in self.mail.take() { self.note("Prover", "steer", &m); if let Some(l) = w.1.last_mut() { l.text += &format!("\n\n[Message from the user]\n{m}") } }
                    let mut who = String::new();
                    match self.with(w.0, &mut |ai| { who = format!("Prover · {}", ai.title()); ai.ask(prompts::PROVE, &w.1, effort, &self.stop) }) {
                        Ok(r) => { self.note(&who, "say", &format!("{}\u{1f}{}", r.tokens, r.text)); w.1.push(Turn { user: false, text: r.text.clone() }); r.text }
                        Err(e) => { *fail.lock().unwrap_or_else(|e| e.into_inner()) = Some(e); String::new() }
                    }
                }) }).collect();
                l.into_iter().map(|t| t.join().unwrap_or_default()).collect::<Vec<_>>()
            }).iter().flat_map(|s| {
                for (a, w) in tags(s, "false") { if let Some(n) = todo.iter().find(|n| *n == attr(a, "name")) { self.refute(n, w.trim()) } }
                tags(s, "proof").into_iter().map(|(a, b)| (attr(a, "name").to_string(), b.to_string())).collect::<Vec<_>>()
            }).collect();
            if self.halt() { return Err("STOPPED".into()) }
            if got.is_empty() { if let Some(e) = fail.into_inner().unwrap_or_default() { return Err(e) } }
            let code = self.get().code;
            let r = self.raw(&code)?;
            let (mut put, mut bad) = (vec![], vec![]);
            for (n, t) in got {
                let word = |w: &str| lean::plain(&t).split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
                if !todo.contains(&n) || put.iter().any(|x: &(String, String)| x.0 == n) || !open(&r).contains(&n) { continue }
                // Mã bị chặn hay còn bỏ trống thì trả lại ngay, để không làm hỏng cả lượt.
                if word("sorry") { bad.push((n, "`sorry` is not allowed".into())) } else if let Err(e) = lean::guard(&t) { bad.push((n, e)) } else if let Some(b) = fit(&Slot::new(&code, &r, &n)?.decl, &t) { put.push((n, b)) }
            }
            bad.extend(self.fill(put)?);
            let open: Vec<String> = self.holes()?.into_iter().filter(|n| self.left(n).is_none()).collect();
            for (_, t, l) in &mut work {
                l.retain(|n| open.contains(n));
                if l.is_empty() { continue }
                let why: String = l.iter().map(|n| format!("`{n}`:\n{}\n\n", bad.iter().find(|b| b.0 == *n).map_or("no proof was given", |b| &b.1))).collect();
                let s = format!("Everything else was accepted. These failed:\n\n{why}Send new proofs for these only, in the same form.");
                if t.last().is_some_and(|t| t.user) { continue }
                self.note("Lean", "lean", &why);
                t.push(ai::user(s));
            }
            if work.iter().all(|w| w.2.is_empty()) { break }
        }
        Ok(())
    }
    // 4. Chỗ nào còn kẹt thì tách thành nhánh nhỏ, làm xong nhánh rồi quay lên. Bổ đề sai thì lập lại khung của định lý dùng nó.
    fn branch(&self) -> Res<()> {
        for depth in 0..6 {
            self.mend()?;
            if self.halt() || !self.get().note.is_empty() { return Ok(()) }
            let todo: Vec<String> = self.holes()?.into_iter().filter(|n| self.left(n).is_none()).collect();
            if todo.is_empty() { break }
            // Tách hai lần mà vẫn kẹt thì cho agent tự thử với Lean, rồi mới tách tiếp.
            let hand = depth % 3 == 2;
            let (next, got, fail) = (AtomicUsize::new(0), Mutex::new(vec![]), Mutex::new(None));
            std::thread::scope(|s| for who in self.team() { let (next, got, fail, todo) = (&next, &got, &fail, &todo); s.spawn(move || while let Some(n) = todo.get(next.fetch_add(1, SeqCst)) {
                if self.halt() { return }
                match if hand { self.craft(who, n) } else { self.plan(who, n, "", 4) } { Ok(Some(x)) => got.lock().unwrap_or_else(|e| e.into_inner()).push((n.clone(), x)), Ok(None) => {} Err(e) => *fail.lock().unwrap_or_else(|e| e.into_inner()) = Some(e) }
            }); });
            if self.halt() { return Ok(()) }
            let got = got.into_inner().unwrap_or_default();
            if got.is_empty() { if let Some(e) = fail.into_inner().unwrap_or_default() { return Err(e) } }
            self.apply(got)?;
            self.lemmas()?;
        }
        self.mend()?;
        if self.halt() || !self.get().note.is_empty() || self.holes()?.is_empty() { Ok(()) } else { Err("OPEN".into()) }
    }
    /// Bổ đề có phản ví dụ thì bỏ đi, và định lý dùng nó được lập khung lại.
    fn mend(&self) -> Res<()> {
        for _ in 0..4 {
            let p = self.get();
            let g = Graph::new(&self.raw(&p.code)?, &p.code, &p.goal);
            let bad: Vec<usize> = g.nodes.iter().enumerate().filter(|(_, n)| n.state == State::Open && self.left(&n.name).is_some()).map(|x| x.0).collect();
            let names: Vec<String> = bad.iter().map(|&i| g.nodes[i].name.clone()).collect();
            if bad.is_empty() || self.halt() { return Ok(()) }
            let mut up: Vec<usize> = bad.iter().flat_map(|&i| g.users(i)).collect();
            up.sort(); up.dedup();
            for i in up {
                let n = &g.nodes[i].name;
                let why: String = bad.iter().filter(|&&j| g.next(i).contains(&j)).filter_map(|&j| Some(format!("\n- {}: {}", g.nodes[j].name, self.left(&g.nodes[j].name)?))).collect();
                match self.plan(self.brain(), n, &format!("\nAn earlier attempt used lemmas that are false; do not use them and do not repeat their mistake:{why}"), 6)? { Some(x) => self.apply(vec![(n.clone(), x)])?, None => return Err("OPEN".into()) }
                if !self.get().note.is_empty() { return Ok(()) }
            }
            // Không còn ai dùng thì bổ đề sai được bỏ khỏi tệp.
            let p = self.get();
            let mut g = Graph::new(&self.raw(&p.code)?, &p.code, &p.goal);
            for n in &mut g.nodes { n.same = None; n.used = n.used || self.left(&n.name).is_none() }
            let new = tidy(&p.code, &g, true);
            if self.raw(&new).is_ok() { self.keep(&new)?; let l = self.holes()?; for n in names.iter().filter(|n| !l.contains(n)) { let _ = std::fs::remove_file(p.dir().join(format!("{}.false", tag(n)))); } }
        }
        Ok(())
    }
    /// Một agent có công cụ tự thử với Lean cho tới khi xong.
    fn craft(&self, who: usize, name: &str) -> Res<Option<Plan>> {
        let p = self.get();
        let base = self.raw(&p.code)?;
        let slot = Slot::new(&p.code, &base, name)?;
        let has = |b: &str, w: &str| lean::plain(b).split(|c: char| c.is_whitespace() || c == ':').any(|x| x == w);
        let whole = |b: &str| has(b, short(name)) && !has(b, "sorry");
        let tryit = |b: &str| { let c = if has(b, short(name)) { slot.with(b) } else { format!("{}\n\n{b}", slot.before) }; self.check(&c, false).map_or_else(|e| e, |c| c.say(6000)) };
        let accept = |b: &str| { let r = self.sound(&base, self.check(&slot.with(b), true)?, &[&p.goal, name])?; let was = open(&base); match open(&r).into_iter().find(|n| n == name || !was.contains(n)) { Some(n) => Err(format!("`{n}` still contains `sorry`")), None => Ok(()) } };
        let mut s = Session::open(p.dir().join(format!("{}.jsonl", tag(name))));
        if s.list.is_empty() { s.add("user", &prompts::stuck(&brief(&p.code, &base, name), name, &slot.decl)); }
        let end = self.with(who, &mut |ai| {
            let me = format!("Prover · {}", ai.title());
            let note = |k: &str, t: &str| self.note(&me, k, t);
            match (Job { ai, system: prompts::worker(), effort: "medium", most: 14, stop: self.stop.child(), mail: self.mail.clone(), note: &note, whole: &whole }).run(&mut s, &tryit, &accept) { End::Failed(e) => Err(e), e => Ok(e) }
        })?;
        Ok(match end { End::Done(b) => Some(Plan::Cut(b, String::new())), End::Wrong(w) => Some(Plan::False(w)), _ => None })
    }

    // 5. Rút gọn, chỉ khi cả bài đã xong, bài nào cũng vậy và không cần AI: bỏ mã chết, bản trùng, rồi thay chứng minh dài bằng một lệnh tự động ngắn hơn.
    fn shorten(&self) -> Res<()> {
        let p = self.get();
        if !self.holes()?.is_empty() { return Ok(()) }
        self.edit(|q| { let n = lean::tokens(&p.code); (q.before, q.after) = (if q.before == 0 { n } else { q.before }, n) });
        self.sweep()?;
        let code = self.get().code;
        let r = self.raw(&code)?;
        let long = |n: &str| Slot::new(&code, &r, n).ok().and_then(|s| { let h = head(&s.decl)?; Some((lean::tokens(&s.decl[h.end..]), s, h)) });
        let list: Vec<(String, Vec<String>)> = self.get().graph.nodes.iter().filter(|n| n.kind == "theorem").filter_map(|n| { let (size, _, h) = long(&n.name)?; let t: Vec<String> = tactics(&h.says).into_iter().filter(|t| t != "plausible" && lean::tokens(t) + 2 < size).collect(); (!t.is_empty()).then(|| (n.name.clone(), t)) }).collect();
        let mut put = vec![];
        for g in list.chunks(5) {
            if self.halt() { return Ok(()) }
            let Ok(o) = self.probe(&code, &r, g, 20_000, false) else { continue };
            for ((n, _), o) in g.iter().zip(o) { if let Some((t, (_, s, _))) = o.into_iter().flatten().min_by_key(|t| lean::tokens(t)).zip(long(n)) { if let Some(b) = fit(&s.decl, &t) { put.push((n.clone(), b)) } } }
        }
        self.fill(put)?;
        self.sweep()?;
        let q = self.get();
        self.note("Lean", "tidy", &format!("{} → {}", q.before, lean::tokens(&q.code)));
        self.edit(|p| p.after = lean::tokens(&p.code));
        Ok(())
    }
    /// Bỏ mã chết và gộp bản trùng cho tới khi không còn gì để bỏ.
    fn sweep(&self) -> Res<()> {
        for _ in 0..4 {
            let p = self.get();
            let base = self.raw(&p.code)?;
            let new = tidy(&p.code, &Graph::new(&base, &p.code, &p.goal), !p.pasted);
            if new == p.code || self.check(&new, true).and_then(|c| self.sound(&base, c, &[&p.goal])).is_err() { break }
            self.keep(&new)?;
        }
        Ok(())
    }

    // 6. Một tiến trình Lean mới hoàn toàn kiểm lại kết quả; chưa qua lần kiểm đó thì bài chưa xong. Cùng lúc lo phần lời nếu còn thiếu.
    fn write(&self) -> Res<()> {
        let p = self.get();
        if !p.geo.is_empty() { return self.words() }
        let seal: String = hash::sha256(format!("{}\0{}", p.claim, p.code).as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        if p.sealed == seal { return self.words() }
        let (base, r) = (self.raw(&p.claim)?, self.raw(&p.code)?);
        self.edit(|p| p.graph = Graph::new(&r, &p.code, &p.goal));
        let (sound, told, same) = std::thread::scope(|s| {
            let sure = s.spawn(|| self.sound(&base, lean::check_fresh(&p.code, &|| self.halt())?, &[&p.goal]).map(|_| ()));
            let same = (!p.checked && !p.pasted).then(|| s.spawn(|| self.judge()));
            let told = self.words();
            (sure.join().unwrap_or_else(|_| Err("CRASH".into())), told, same.map(|t| t.join().unwrap_or_else(|_| Err("CRASH".into()))))
        });
        sound?;
        self.edit(|p| p.sealed = seal);
        if let Some(bad) = same { let bad = bad?; self.edit(|p| { p.issues = bad; p.checked = true }) }
        told
    }
    /// Lời giải thường đã viết cùng lúc với khung. Đổi thứ tiếng thì dịch; chưa có lời (dán mã Lean, hoặc Lean tự giải) thì mới nhờ kể.
    fn words(&self) -> Res<()> {
        let p = self.get();
        let lang = prompts::LANGS[p.lang.min(3)];
        let clean = |s: &str| if s.contains('\\') || s.contains('$') { Err("no LaTeX: use Unicode".to_string()) } else { Ok(()) };
        if p.told.iter().any(|t| t.1 == p.text) && !p.text.proof.is_empty() {
            let good = |s: &str| { clean(s)?; let t = read(s, &p.goal); let same = |a: &[Card], b: &[Card]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.name == b.name && !b.text.is_empty()); if t.title.is_empty() || !same(&p.text.cards, &t.cards) || !same(&p.text.proof, &t.proof) { return Err("some tags are missing or changed".into()) } Ok(t) };
            let t = self.press(self.clerk(), "Writer", prompts::TURN, &prompts::turn(&write(&p.text, &p.goal), lang), "low", 3, &good)?.ok_or("SHAPE")?;
            self.tell(t);
        } else if p.text.proof.is_empty() && p.note.is_empty() {
            let good = |s: &str| { clean(s)?; let t = read(s, &p.goal); if t.title.is_empty() || !s.contains("</proof>") || t.cards.iter().all(|c| c.name != p.goal) { return Err("a tag is missing".into()) } Ok(t) };
            let (sys, ask) = if p.geo.is_empty() { (prompts::TELL, prompts::tell(if p.pasted { "" } else { &p.input }, &p.code, lang)) } else { (prompts::TELL_GEOMETRY, prompts::tell_geometry(&p.input, &geo::script(&p.geo), lang)) };
            let t = self.press(self.brain(), "Writer", sys, &ask, "low", 3, &good)?.ok_or("SHAPE")?;
            self.tell(t);
        }
        // Liên kết tới bổ đề đã được rút gọn mất thì chỉ giữ chữ.
        self.edit(|p| { let g = &p.graph; for c in p.text.cards.iter_mut().chain(&mut p.text.proof) { let dead: Vec<(String, String)> = links(&c.text).into_iter().filter(|l| !l.0.starts_with("h:") && g.find(l.0).is_none() && !g.ext.iter().any(|e| e.name == l.0)).map(|l| (l.0.into(), l.1.into())).collect(); for (a, b) in dead { c.text = c.text.replace(&format!("[[{a}|{b}]]"), &b).replace(&format!("[[{a}]]"), &b) } } });
        Ok(())
    }
}
/// Đưa đầu vào của người dùng vào thẳng bước `step`: phát biểu cho bước giải, khung bổ đề cho hai bước giữa, chứng minh hoàn chỉnh cho hai bước cuối. Lean kiểm ngay, sai thì báo và không đổi gì.
/// Bài đã có phát biểu thì mã mới phải chứng minh đúng phát biểu đó.
pub fn feed(p: &mut Project, step: usize, code: &str, words: &str) -> Res<()> {
    let code = lean::body(code);
    let c = lean::check(&code, true, &|| false)?;
    let r = c.raw.clone().filter(|_| c.ok).ok_or_else(|| c.say(4000))?;
    let g = Graph::new(&r, &code, &p.goal);
    let goal = g.goal.map(|i| g.nodes[i].name.clone()).ok_or("NO_THEOREM")?;
    if let Some(a) = r.decls.iter().flat_map(|d| &d.axioms).find(|a| !SOUND.contains(&&***a) && *a != "sorryAx") { return Err(format!("the axiom `{a}` is not allowed")) }
    if step >= 4 && !open(&r).is_empty() { return Err(format!("step {} needs a finished proof, but `sorry` is left in {}", STEPS[step], open(&r).join(", "))) }
    if step > 1 && !p.claim.is_empty() {
        let was = lean::check(&p.claim, true, &|| false)?.raw.ok_or("CRASH")?;
        same_claim(&was, &r, &p.goal)?;
    } else { (p.claim, p.checked, p.issues) = (claim_of(&code, &r, &goal, &Stop::default()), false, vec![]); p.goal = goal }
    if !words.trim().is_empty() { p.text = read(words, &p.goal); p.told.clear() } else if step < 5 { p.text = Text::default(); p.told.clear() }
    if !p.text.title.is_empty() { p.title = p.text.title.clone() }
    (p.graph, p.code, p.stage) = (g, code, step);
    (p.geometry, p.geo) = (Some(false), vec![]);
    (p.before, p.after) = (0, 0);
    p.error.clear(); p.note.clear(); p.sealed.clear();
    Ok(())
}
/// Bỏ khai báo không ai dùng và gộp bản trùng ngay trong mã. Kết quả luôn phải được biên dịch lại.
fn tidy(code: &str, g: &Graph, dead: bool) -> String {
    let mut l: Vec<Option<String>> = code.lines().map(|s| Some(s.to_string())).collect();
    let mut to = vec![];
    for (i, n) in g.nodes.iter().enumerate() {
        if n.same.is_some() || dead && !n.used {
            if n.from == 0 || n.to > l.len() { continue }
            for x in &mut l[n.from - 1..n.to] { *x = None }
            if n.same.is_some() { to.push((short(&n.name).to_string(), short(&g.nodes[g.root(i)].name).to_string())) }
        }
    }
    let mut s = l.into_iter().flatten().collect::<Vec<_>>().join("\n");
    for (a, b) in to { s = rename(&s, &a, &b) }
    while s.contains("\n\n\n") { s = s.replace("\n\n\n", "\n\n") }
    s.trim_matches('\n').into()
}
fn rename(s: &str, a: &str, b: &str) -> String {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '\'' | '!' | '?');
    let (mut o, mut at) = (String::new(), 0);
    for (i, _) in s.match_indices(a) { if i < at || s[..i].chars().next_back().is_some_and(|c| word(c) || c == '.') || s[i + a.len()..].chars().next().is_some_and(word) { continue } o += &s[at..i]; o += b; at = i + a.len(); }
    o + &s[at..]
}
#[cfg(test)]
#[path = "../../tests/mau/flow.rs"] pub mod tests;
