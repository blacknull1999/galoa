//! Trang của một bài: chat, bài đọc, bản đồ, hội đồng, mã Lean. Ba khung nhìn (lời văn, đồ thị, mã) cùng nổi bật một khai báo khi rê hay bấm vào nó ở bất kỳ đâu.
use super::{app::*, canvas::*, font::Lay, geom::*, kit::*, lang::{self, t}, map::{self, Plan}, rich::Rich, theme::Theme};
use crate::engine::{graph::{short, Graph, State, SOUND}, project::{links, Card, Project}, setup::VERSION};
use std::{hash::{DefaultHasher, Hash, Hasher}, rc::Rc};

const CLUSTERS: [u32; 8] = [0xff2b5bc7, 0xff2a7a4a, 0xff9a6409, 0xff8a3fa0, 0xff0e7c86, 0xffb0413e, 0xff5b6b1f, 0xff6a5acd];
fn kind(g: &Graph, i: usize, th: &Theme) -> u32 { if g.nodes[i].kind == "theorem" { th.blue } else { th.green } }
fn state(g: &Graph, i: usize, th: &Theme) -> u32 { match g.nodes[i].state { State::Proven => th.on, State::Waiting => th.amber, State::Open => th.red } }
/// Tên các giả thiết mà lời văn nhắc tới.
fn hyps(p: &Project) -> Vec<String> { let mut v: Vec<String> = p.text.cards.iter().filter(|c| c.name == p.goal).flat_map(|c| links(&c.text)).filter_map(|l| l.0.strip_prefix("h:").map(String::from)).collect(); v.sort(); v.dedup(); v }
/// Màu, việc và độ nổi bật của một liên kết, trong lời văn hay trong mã.
fn look<'a>(p: &'a Project, th: Theme, hot: Act) -> impl Fn(&str) -> (u32, Act, bool) + 'a {
    move |n| {
        if let Some(i) = p.graph.find(n) { return (kind(&p.graph, i, &th), Act::Decl(i), hot == Act::Decl(i)) }
        let h = n.strip_prefix("h:").unwrap_or(n);
        if p.graph.ext.iter().any(|e| e.name == n) { return (th.dim, Act::Nothing, false) }
        (th.amber, Act::Hyp(h.into()), hot == Act::Hyp(h.into()))
    }
}
/// Cột chữ đang được xếp từ trên xuống.
pub struct Col { pub x: f32, pub w: f32, pub y: f32, pub view: R }
impl Col {
    pub fn put(&mut self, u: &mut Ui, l: &Lay, c: u32) { if self.y + l.h > self.view.y && self.y < self.view.b { u.c.draw(l, self.x, self.y, c) } self.y += l.h }
    pub fn say(&mut self, u: &mut Ui, s: &str, f: Font, c: u32) { let l = u.c.lay(s, f, self.w, 99); self.put(u, &l, c) }
    /// Đầu mục của bài đọc.
    pub fn head(&mut self, u: &mut Ui, s: &str, c: u32) { self.y += 26.0; self.say(u, s, serif(21), c); self.y += 8.0 }
    /// Nhãn nhỏ chữ đều, viết hoa.
    pub fn tag(&mut self, u: &mut Ui, s: &str) { let c = u.th.dim; self.say(u, &s.to_uppercase(), mono(11), c); self.y += 6.0 }
}

/// Những điều cần biết về lời giải mà không thuộc lời giải: cảnh báo, và nhân Lean đã kiểm tra tới đâu.
fn notes(p: &Project) -> Vec<(&'static str, String)> {
    let g = &p.graph;
    let mut o = vec![];
    if !p.note.is_empty() { o.push(("warn", match p.note.strip_prefix(crate::engine::flow::SURE) { Some(w) => lang::with(lang::DENIED, w), None => lang::with(lang::FALSE, &p.note) })) }
    o.extend(p.issues.iter().map(|s| ("warn", lang::with(lang::MAYBE, s))));
    if p.stage >= 6 && !p.geo.is_empty() && p.solved() { o.push(("check", format!("{} {}", lang::with(lang::GEO_YES, &p.geo.iter().map(|g| g.checked).sum::<usize>().to_string()), lang::with(lang::GEO_AI, &p.model)))) }
    if p.stage >= 6 && !g.nodes.is_empty() {
        let ax: Vec<&str> = g.axioms.iter().map(|a| a.as_str()).filter(|a| SOUND.contains(a)).collect();
        let s = if g.solved() { lang::with(lang::KERNEL_YES, VERSION) } else { lang::with(lang::KERNEL_NO, &g.open().len().to_string()) };
        let cut = if p.before > p.after && p.after > 0 { format!(" {} → {}.", p.before, lang::with(lang::TOKENS, &p.after.to_string())) } else { String::new() };
        o.push(("check", format!("{s}{cut} {} {}", lang::with(lang::AXIOMS, &if ax.is_empty() { t(lang::NONE).into() } else { ax.join(", ") }), if p.text.proof.is_empty() { String::new() } else { lang::with(lang::BY_AI, &p.model) })));
    }
    o
}
impl App {
    pub fn project(&mut self, u: &mut Ui, r: R, p: &Project) {
        let th = u.th;
        // Năm trang của bài, rồi nhật ký của cả app.
        u.c.fill(rc(r.x, 0.0, r.w(), TOP), 0.0, th.side);
        let mut x = r.x + 14.0 + self.lead();
        for (i, s) in lang::TABS.iter().enumerate().take(if crate::os::WEB { 5 } else { 6 }).filter(|x| p.geo.is_empty() || !matches!(x.0, 2 | 4)) {
            let l = u.c.lay(t(*s), med(14), 200.0, 1);
            let q = rc(x, 10.0, l.w + 22.0, 28.0);
            if self.tab == i { u.c.fill(q, 14.0, th.off) } else if u.over(q) { u.c.fill(q, 14.0, th.hover) }
            u.c.draw(&l, x + 11.0, 10.0 + (28.0 - l.h) / 2.0, th.ink);
            u.zone(q, Act::Tab(i));
            x += q.w() + 4.0;
        }
        u.c.fill(rc(r.x, TOP, r.w(), 1.0), 0.0, th.line);
        let body = R { y: TOP + 1.0, ..r };
        if !p.geo.is_empty() && matches!(self.tab, 1 | 2 | 4) { return self.geometry(u, body, p) }
        match self.tab { 0 => self.chat(u, body, p), 1 => self.read(u, body, p), 2 => self.chart(u, body, p), 3 => self.council(u, body, p), 4 => self.lean(u, body, p), _ => self.logs(u, body) }
    }
    /// Tiến độ của một bài: đường ngang sáu mốc là sáu bước, mũi tên ở cuối, rồi nút vuông dừng hoặc chạy tiếp, rồi nút ba chấm. Tên bài ở bên trái.
    fn track(&mut self, u: &mut Ui, q: R, p: &Project) {
        let th = u.th;
        let y = q.b - 30.0;
        // Tâm hai nút nằm đúng trên đường ngang.
        let mid = y + 6.0;
        // Tên bài, bấm vào thì mở bài đó.
        let name = rc(q.x, mid - 12.0, (q.w() * 0.22).min(140.0), 24.0);
        let mine = self.cur().is_some_and(|c| c.id == p.id);
        u.zone(name, Act::Pick(p.id.clone()));
        u.c.line(&crate::engine::paper::flat(&p.title), text(11), name, 0.0, if mine || u.over(name) { th.ink } else { th.dim });
        let m = rc(q.r - 24.0, mid - 12.0, 24.0, 24.0);
        u.icon("dots", m, th.dim, Act::Menu(p.id.clone()));
        let s = rc(m.x - 28.0, mid - 12.0, 24.0, 24.0);
        if p.stage < 6 {
            u.c.fill(s, 12.0, if p.running { th.off } else { th.accent });
            if u.over(s) { u.c.fill(s, 12.0, th.hover) }
            u.c.icon(if p.running { "stop" } else { "play" }, 12.0, s, if p.running { th.ink } else { th.on_ink });
            u.zone(s, if p.running { Act::Halt(p.id.clone()) } else { Act::Go(p.id.clone()) });
        }
        let l: Vec<(usize, Lay)> = p.path().iter().map(|&i| (i, u.c.lay(t(lang::STAGES[i]), text(11), 200.0, 1))).collect();
        let n = l.len() - 1;
        // Mốc đầu và mốc cuối lùi vào nửa chữ, để chữ dưới mốc không tràn ra ngoài.
        let (from, end) = (name.r + 14.0 + l[0].1.w / 2.0, s.x - 10.0);
        let gap = (end - l[n].1.w.max(32.0) / 2.0 - from) / n as f32;
        u.c.fill(rc(from, mid - 1.0, end - from, 2.0), 1.0, th.line);
        for k in [-4.0, 4.0] { u.c.stroke((end - 4.0, mid + k), (end, mid), 2.0, if p.stage >= 6 { th.on } else { th.line }) }
        let to = if p.stage >= 6 { end - from } else { gap * l.iter().filter(|s| s.0 < p.stage).count() as f32 };
        if to > 0.0 { u.c.fill(rc(from, mid - 1.0, to, 2.0), 1.0, th.on) }
        for (k, (i, l)) in l.iter().enumerate() {
            let (x, i) = (from + gap * k as f32, *i);
            let (done, now) = (i < p.stage, i == p.stage && p.running);
            let b = R { x: (x - gap / 2.0).max(name.r + 4.0), y: y - 2.0, r: (x + gap / 2.0).min(s.x - 4.0), b: q.b };
            let dot = if now || u.over(b) && p.settled { 5.0 } else { 3.5 };
            if now { u.c.fill(rc(x - 8.0, mid - 8.0, 16.0, 16.0), 8.0, fade(th.accent, 0.2)) }
            u.c.fill(rc(x - dot, mid - dot, dot * 2.0, dot * 2.0), dot, if now { th.accent } else if done { th.on } else { th.dim });
            u.c.draw(l, x - l.w / 2.0, y + 15.0, if now { th.accent } else if done { th.green } else { th.dim });
            if p.settled { u.zone(b, Act::Step(p.id.clone(), i)) }
        }
    }
    /// Ô nhập ở đáy trang, dùng cho Chat và Hội đồng. Trả về mép trên của nó, kể cả hàng tệp kèm.
    fn writer(&mut self, u: &mut Ui, r: R, x: f32, w: f32) -> f32 {
        let th = u.th;
        let line = self.edit.height(1, 5) / self.s;
        let b = rc(x, r.b - line - 40.0, w, line + 24.0);
        let extra = self.extras(u, rc(x, b.y - 36.0, w, 28.0));
        u.c.fill(b, 14.0, th.card);
        u.c.frame(b, 14.0, 1.0, th.line);
        let q = rc(b.r - 40.0, b.b - 40.0, 32.0, 32.0);
        self.typing(u, Field::Steer, rc(b.x + 48.0, b.y + 12.0, w - 134.0, line));
        self.helpers(u, b.x + 8.0, q);
        self.fire(u, q);
        b.y - if extra { 44.0 } else { 8.0 }
    }
    // Khung chat: cuộc nói chuyện ở trên, rồi tiến độ của mọi bài, rồi ô nhập.
    fn chat(&mut self, u: &mut Ui, r: R, p: &Project) {
        let th = u.th;
        let w = (r.w() - 60.0).min(760.0);
        let x = r.x + (r.w() - w) / 2.0;
        let low = self.writer(u, r, x, w);
        let l = self.tasks();
        // Chỉ một đường mà đúng là của bài đang mở thì không cần ghi tên.
        let step = 40.0;
        let long = step * l.len() as f32;
        let wide = w.min(630.0);
        // Nhiều bài quá thì phần tiến độ tự cuộn, không lấn cuộc nói chuyện.
        let v = rc(r.x, 0.0, r.w(), long.min(((r.h() - 300.0).max(step) / step).floor().min(3.0) * step));
        let v = R { y: low - v.b, b: low, ..v };
        let up = self.roll(v, "bars", long);
        let old = u.c.clip(v);
        for (i, q) in l.iter().enumerate() { let q0 = rc(x + (w - wide) / 2.0, v.y + step * i as f32 - up, wide, step - 3.0); if q0.y >= v.y - 1.0 && q0.b <= v.b + 1.0 { self.track(u, q0, q) } }
        u.c.unclip(old);
        self.bar(u, v, "bars", false);

        // Tin mới nhất dừng cách phần tiến độ một khoảng.
        let v = R { y: r.y, b: v.y - 20.0, ..r };
        // Xếp từ dưới lên, tin mới nhất ở dưới cùng.
        let up = self.up.get("chat").copied().unwrap_or(0.0);
        let old = u.c.clip(v);
        let (mut y, mut long) = (v.b - 6.0 + up, 20.0);
        if p.stage >= 6 && !p.talking {
            let q = rc(x, y - 44.0, w, 44.0);
            let (c, s) = self.status(p, u);
            if q.y >= v.y && q.b <= v.b {
                u.c.fill(q, 12.0, th.card); u.c.frame(q, 12.0, 1.0, th.line);
                u.c.fill(rc(q.x + 16.0, q.y + 18.0, 8.0, 8.0), 4.0, c);
                if u.over(q) { u.c.fill(q, 12.0, th.hover) }
                u.c.line(&s, text(14), rc(q.x + 34.0, q.y, w * 0.5, 44.0), 0.0, th.ink);
                u.c.line(t(lang::SEE), text(14), rc(q.x + w * 0.5, q.y, w * 0.5 - 40.0, 44.0), 1.0, th.accent);
                u.c.icon("right", 15.0, rc(q.r - 32.0, q.y, 18.0, 44.0), th.accent);
                u.zone(q, Act::Tab(1));
            }
            y -= 58.0; long += 58.0;
        }
        let tail = if p.talking { Some(("ai", "wait", "…".to_string())) } else if !p.error.is_empty() { Some(("ai", "error", p.error.clone())) } else { None };
        for (who, kind, s) in tail.into_iter().chain(notes(p).into_iter().rev().map(|(k, s)| ("ai", k, s))).chain(p.chat.iter().rev().take(200).map(|l| (l.who.as_str(), l.kind.as_str(), l.text.clone()))) {
            let user = who == "user";
            let s = if kind == "error" { lang::error(&s) } else { s };
            // Đề chuẩn và câu hỏi có khung; mỗi gợi ý trả lời là một dòng bấm được, khi đó là tin cuối.
            let go = matches!(kind, "go" | "ask" | "form");
            let last = !p.settled && !p.talking && p.chat.last().is_some_and(|l| l.kind == kind && l.text == s);
            let (s, picks): (String, Vec<String>) = if kind == "ask" { let f = |l: &str| l.trim().strip_prefix("- ").map(String::from); (s.lines().filter(|l| f(l).is_none()).collect::<Vec<_>>().join("\n"), s.lines().filter_map(f).collect()) } else { (s, vec![]) };
            let picks: Vec<(String, Lay)> = picks.into_iter().map(|s| { let l = u.c.lay(&s, text(14), w - 70.0, 4); (s, l) }).collect();
            let more: f32 = picks.iter().map(|x| x.1.h + 22.0).sum::<f32>() + if kind == "form" && last { 42.0 } else { 0.0 };
            let l = self.prose(u, &s, if go { 2 } else { 0 }, if go { 16.0 } else { 15.0 }, if user { w * 0.8 - 28.0 } else if go { w - 36.0 } else { w });
            let h = l.0.h + if user { 16.0 } else if go { 44.0 + more } else { 4.0 };
            y -= h; long += h + 14.0;
            if y < v.b && y + h > v.y {
                let c = match kind { "error" => th.red, "wait" | "check" => th.dim, "warn" => th.amber, _ => th.ink };
                let look = |_: &str| (c, Act::Nothing, false);
                if user { let q = rc(x + w - l.0.w - 28.0, y, l.0.w + 28.0, h); u.c.fill(q, 14.0, th.off); u.rich(&l.0, q.x + 14.0, y + 9.0, c, v, &look) }
                else if go { let q = rc(x, y, w, h); u.c.fill(q, 10.0, th.card); u.c.frame(q, 10.0, 1.0, th.line); u.c.line(t(match kind { "ask" => lang::QUESTION, "form" => lang::FORM, _ => lang::PROBLEM }), med(13), rc(x + 18.0, y + 10.0, w - 36.0, 18.0), 0.0, th.accent); u.rich(&l.0, x + 18.0, y + 34.0, c, v, &look);
                    let mut y = y + 38.0 + l.0.h;
                    for (s, l) in &picks {
                        let b = rc(x + 14.0, y, w - 28.0, l.h + 16.0);
                        u.c.fill(b, 8.0, th.off); if last && u.over(b) { u.c.fill(b, 8.0, th.hover) }
                        u.c.draw(l, b.x + 14.0, b.y + 8.0, if last { th.ink } else { th.dim });
                        if last && b.y >= v.y && b.b <= v.b { u.zone(b, Act::Reply(s.clone())) }
                        y = b.b + 6.0;
                    }
                    if kind == "form" && last && y >= v.y && y + 28.0 <= v.b { u.pill(q.r - 14.0, y, t(lang::SETTLE), true, Act::Go(p.id.clone())); } }
                else { u.rich(&l.0, x, y + 2.0, c, v, &look) }
            }
            y -= 14.0;
        }
        u.c.unclip(old);
        if self.roll(v, "chat", long) != up { u.m.busy = true }
        self.bar(u, v, "chat", true);
    }

    // Bài đọc bên trái, đồ thị và mã của khai báo đang chọn bên phải.
    fn read(&mut self, u: &mut Ui, r: R, p: &Project) {
        let (th, g) = (u.th, &p.graph);
        let side = (r.w() * 0.34).clamp(230.0, 380.0);
        let v = rc(r.x, r.y, r.w() - side, r.h());
        let hot = self.hot();
        let up = { let most = self.long.get("read").copied().unwrap_or(0.0); let x = self.up.entry("read").or_insert(0.0); *x = x.clamp(0.0, most.max(0.0)); *x };
        let w = (v.w() - 72.0).min(660.0);
        let mut c = Col { x: v.x + (v.w() - w) / 2.0, w, y: v.y + 30.0 - up, view: v };
        let top = c.y;
        self.marks.clear();
        let old = u.c.clip(v);
        let see = look(p, th, hot);
        let mut eq = 0;
        let rich = |me: &mut App, u: &mut Ui, c: &mut Col, s: &str, size: f32, eq: &mut usize| { let l = me.numbered(u, s, 2, size, c.w, eq); u.rich(&l.0, c.x, c.y, th.ink, v, &see); c.y += l.0.h };
        // Bản PDF và TeX, khi mọi bước đã kết thúc.
        let room = if self.printed(p) { 170.0 } else { 0.0 };
        if room > 0.0 && c.y > v.y && u.live { super::sheet::buttons(u, c.x + c.w, c.y + 6.0); }
        let title = if p.text.title.is_empty() { &p.title } else { &p.text.title };
        c.w -= room; c.say(u, &crate::engine::paper::flat(title), serif(32), th.ink); c.w += room;
        if !p.text.subtitle.is_empty() { c.y += 4.0; c.say(u, &crate::engine::paper::flat(&p.text.subtitle), Font { size: 18, face: 3 }, th.dim) }
        c.y += 14.0;
        // Trang này chỉ có lời giải; nhận xét và cảnh báo nằm ở Chat. Riêng lỗi của nút vừa bấm thì báo tại chỗ.
        if !self.said.is_empty() { let l = u.c.lay(&lang::error(&self.said), text(13), c.w, 6); c.put(u, &l, th.red); c.y += 8.0 }
        if !p.pasted { c.head(u, t(lang::PROBLEM), th.ink); rich(self, u, &mut c, if p.text.intro.is_empty() { &p.input } else { &p.text.intro }, 17.0, &mut eq) }
        let (goal, defs): (Vec<&Card>, Vec<&Card>) = p.text.cards.iter().partition(|k| k.name == p.goal);
        if !defs.is_empty() {
            c.head(u, t(lang::DEFS), th.ink);
            for k in defs {
                let Some(i) = g.find(&k.name) else { continue };
                self.marks.push((i, c.y - top));
                self.heading(u, &mut c, g, i, &k.title);
                rich(self, u, &mut c, &k.text, 17.0, &mut eq);
                c.y += 10.0;
            }
        }
        if let (Some(k), Some(i)) = (goal.first(), g.goal) {
            c.head(u, t(lang::RESULT), th.ink);
            self.marks.push((i, c.y - top));
            // Khẳng định nằm trong khung có viền, chấm xanh ở đầu.
            let inner = Col { x: c.x + 22.0, w: c.w - 44.0, y: c.y + 18.0, view: v };
            let l = self.numbered(u, &k.text, 2, 18.0, inner.w, &mut eq);
            let q = rc(c.x, c.y, c.w, l.0.h + 66.0);
            u.c.fill(q, 6.0, th.card);
            u.c.frame(q, 6.0, 1.0, if self.hot() == Act::Decl(i) { th.blue } else { th.line });
            u.c.fill(rc(inner.x, inner.y + 9.0, 8.0, 8.0), 4.0, th.blue);
            let lay = u.c.lay(t(lang::THEOREM), Font { size: 18, face: 3 }, inner.w, 1);
            u.c.draw(&lay, inner.x + 16.0, inner.y, th.ink);
            u.rich(&l.0, inner.x, inner.y + 30.0, th.ink, v, &see);
            c.y = q.b + 8.0;
        }
        // Chưa có lời văn thì hiện phát biểu Lean của ba luồng.
        let told = !p.text.proof.is_empty();
        let live: Vec<usize> = g.live().collect();
        let of = |f: &dyn Fn(usize) -> bool| -> Vec<usize> { let mut l: Vec<usize> = live.iter().copied().filter(|&i| g.nodes[i].kind == "theorem" && f(i)).collect(); l.sort_by_key(|&i| (g.nodes[i].depth, g.nodes[i].from)); l };
        let main = |i: usize| Some(i) == g.goal;
        for (name, list) in [(lang::LEMMAS, of(&|i| !main(i) && g.nodes[i].state == State::Proven)), (lang::OPEN, of(&|i| g.nodes[i].state == State::Open)), (lang::WAITING, of(&|i| !main(i) && g.nodes[i].state == State::Waiting)), (lang::PROOF, of(&|i| main(i) && g.nodes[i].state != State::Open))] {
            // Có lời giải rồi thì chỉ kể những phần có lời; các bổ đề nằm trong đồ thị bên phải.
            let list: Vec<usize> = list.into_iter().filter(|&i| !told || g.nodes[i].state == State::Open || p.text.proof.iter().any(|k| k.name == g.nodes[i].name)).collect();
            if list.is_empty() { continue }
            c.head(u, t(name), if name == lang::OPEN { th.red } else { th.ink });
            for i in list {
                if !main(i) { self.marks.push((i, c.y - top)) }
                let k = p.text.proof.iter().find(|k| k.name == g.nodes[i].name);
                self.heading(u, &mut c, g, i, k.map_or("", |k| &k.title));
                match k { Some(k) => { rich(self, u, &mut c, &k.text, 17.0, &mut eq) } None => { let l = self.code(u, p, &g.nodes[i].sig, 13.0, c.w, &[]); u.rich(&l.0, c.x, c.y, th.ink, v, &see); c.y += l.0.h } }
                c.y += 10.0;
            }
        }
        c.y += 60.0;
        u.c.unclip(old);
        let long = c.y - top + 30.0;
        // Nội dung vừa ngắn đi thì vẽ thêm một lần cho đúng chỗ.
        if self.roll(v, "read", long) != up { u.m.busy = true }
        self.bar(u, v, "read", false);
        self.panel(u, rc(v.r, r.y, side, r.h()), p);
    }
    fn heading(&mut self, u: &mut Ui, c: &mut Col, g: &Graph, i: usize, title: &str) {
        let (th, name) = (u.th, short(&g.nodes[i].name));
        let l = u.c.lay(&if title.is_empty() { name.to_string() } else { crate::engine::paper::flat(title) }, Font { size: 17, face: 3 }, c.w - 20.0, 3);
        if self.hot() == Act::Decl(i) { u.c.fill(rc(c.x - 10.0, c.y - 3.0, c.w + 20.0, l.h + 6.0), 6.0, fade(kind(g, i, &th), 0.12)) }
        u.c.fill(rc(c.x, c.y + l.step / 2.0 - 4.0, 8.0, 8.0), 4.0, if g.nodes[i].state == State::Proven { kind(g, i, &th) } else { state(g, i, &th) });
        u.c.draw(&l, c.x + 16.0, c.y, th.ink);
        let q = rc(c.x, c.y, c.w, l.h);
        if q.y > c.view.y && q.b < c.view.b { u.zone(q, Act::Decl(i)) }
        c.y += l.h + 5.0;
    }
    /// Đồ thị phát biểu và mã Lean gốc, đứng yên khi bài đọc cuộn.
    fn panel(&mut self, u: &mut Ui, r: R, p: &Project) {
        let (th, g) = (u.th, &p.graph);
        u.c.fill(rc(r.x, r.y, 1.0, r.h()), 0.0, th.line);
        let Some(goal) = g.goal else { u.c.line(t(lang::EMPTY), text(14), r, 0.5, th.dim); return };
        let mut c = Col { x: r.x + 16.0, w: r.w() - 32.0, y: r.y + 16.0, view: r };
        c.say(u, t(lang::GRAPH), med(13), th.ink);
        c.y += 6.0;
        // Chú giải.
        let mut x = c.x;
        for (s, k) in [(lang::TH, th.blue), (lang::DF, th.green)] { u.c.fill(rc(x, c.y + 5.0, 7.0, 7.0), 3.5, k); x += u.c.line(t(s), text(12), rc(x + 12.0, c.y, 140.0, 17.0), 0.0, th.dim) + 24.0 }
        u.c.stroke((x, c.y + 8.5), (x + 14.0, c.y + 8.5), 1.2, th.dim);
        u.c.line(t(lang::MENTIONS), text(12), rc(x + 19.0, c.y, (r.r - x - 25.0).max(0.0), 17.0), 0.0, th.dim);
        c.y += 28.0;
        let set = g.chain(goal);
        let plan = self.plan(u, g, &set, true, 30.0);
        let half = r.h() * 0.46;
        let k = (c.w / plan.w.max(1.0)).min(half / plan.h.max(1.0)).min(1.0);
        let at = (c.x + (c.w - plan.w * k) / 2.0, c.y);
        let hot = self.hot();
        self.draw(u, g, &plan, (at.0, at.1, k), r, &|i| (kind(g, i, &th), if hot == Act::Decl(i) { 2 } else { 1 }), Act::Jump);
        c.y += plan.h * k + 20.0;
        // Mã Lean gốc của khai báo đang chỉ tới, không có thì của định lý chính.
        let i = match &hot { Act::Decl(i) if *i < g.nodes.len() => *i, _ => goal };
        u.c.fill(rc(r.x, c.y, r.w(), 1.0), 0.0, th.line);
        c.y += 12.0;
        u.c.line(short(&g.nodes[i].name), mono(12), rc(c.x, c.y, c.w * 0.6, 18.0), 0.0, kind(g, i, &th));
        u.c.line(&format!("{} {}–{}", t(lang::LINES), g.nodes[i].from, g.nodes[i].to), text(12), rc(c.x + c.w * 0.6, c.y, c.w * 0.4, 18.0), 1.0, th.dim);
        let v = rc(r.x + 1.0, c.y + 24.0, r.w() - 1.0, r.b - c.y - 24.0);
        let h = if i == goal { hyps(p) } else { vec![] };
        let l = self.code(u, p, &g.nodes[i].code, 12.0, c.w, &h);
        let up = self.roll(v, "info", l.0.h + 20.0);
        let old = u.c.clip(v);
        u.rich(&l.0, c.x, v.y - up, th.ink, v, &look(p, th, hot));
        u.c.unclip(old);
        self.bar(u, v, "info", false);
    }

    fn plan(&mut self, u: &mut Ui, g: &Graph, set: &[usize], says: bool, gap: f32) -> Rc<Plan> {
        let mut h = DefaultHasher::new();
        (says, set, gap.to_bits()).hash(&mut h);
        for n in &g.nodes { (&n.name, &n.uses, &n.says, n.same).hash(&mut h) }
        let next = |i: usize| -> Vec<usize> { if says { g.nodes[i].says.iter().map(|&j| g.root(j)).filter(|&j| j != i).collect() } else { g.next(i) } };
        self.plans.entry(h.finish()).or_insert_with(|| Rc::new(map::plan(set, &next, &mut |i| u.c.lay(short(&g.nodes[i].name), mono(12), 170.0, 1).w + 30.0, gap))).clone()
    }
    /// Vẽ đồ thị ở chỗ `at` (dời, phóng). `tone` cho màu và mức: 0 mờ, 1 thường, 2 nổi.
    fn draw(&mut self, u: &mut Ui, g: &Graph, p: &Plan, at: (f32, f32, f32), view: R, tone: &dyn Fn(usize) -> (u32, u8), act: fn(usize) -> Act) {
        let (th, k) = (u.th, at.2);
        let place = |r: R| R { x: at.0 + r.x * k, y: at.1 + r.y * k, r: at.0 + r.r * k, b: at.1 + r.b * k };
        let spot = |i: usize| p.at.iter().find(|a| a.0 == i).map(|a| place(a.1));
        let old = u.c.clip(view);
        // Cạnh mờ trước, cạnh nổi sau để nằm trên.
        for strong in [false, true] { for &(a, b) in &p.lines {
            let on = tone(a).1 == 2 && tone(b).1 > 0 || tone(b).1 == 2 && tone(a).1 > 0;
            if on != strong { continue }
            let (Some(q), Some(z)) = (spot(a), spot(b)) else { continue };
            let (s, e) = (((q.x + q.r) / 2.0, q.b), ((z.x + z.r) / 2.0, z.y - 2.0));
            if s.1.max(e.1) < view.y || s.1.min(e.1) > view.b { continue }
            let c = if on { tone(b).0 } else { blend(th.bg, th.dim, if tone(a).1 == 0 || tone(b).1 == 0 { 0.15 } else { 0.4 }) };
            let (n, bend) = (14, (e.1 - s.1) * 0.5);
            let at = |i: usize| { let t = i as f32 / n as f32; let v = 1.0 - t; let f = |a: f32, b: f32, c: f32, d: f32| v * v * v * a + 3.0 * v * v * t * b + 3.0 * v * t * t * c + t * t * t * d; (f(s.0, s.0, e.0, e.0), f(s.1, s.1 + bend, e.1 - bend, e.1)) };
            let w = if on { 1.8 } else { 1.1 };
            for i in 0..n { u.c.stroke(at(i), at(i + 1), w, c) }
            let h = 4.0 * k.max(0.7);
            u.c.stroke((e.0 - h, e.1 - h), e, w, c); u.c.stroke((e.0 + h, e.1 - h), e, w, c);
        } }
        for &(i, r) in &p.at {
            let q = place(r);
            if q.b < view.y || q.y > view.b || q.r < view.x || q.x > view.r { continue }
            let (c, level) = tone(i);
            let main = Some(i) == g.goal;
            u.c.slide(q, 7.0 * k, blend(th.bg, th.card, if level == 0 { 0.3 } else { 1.0 }));
            u.c.slide(q, 7.0 * k, fade(c, [0.04, 0.1, 0.24][level as usize]));
            if level == 2 || main { u.c.frame(q, 7.0 * k, if level == 2 { 1.8 } else { 1.0 }, c) }
            let ink = if level == 0 { fade(th.dim, 0.5) } else { th.ink };
            let d = 7.0 * k;
            u.c.slide(rc(q.x + 9.0 * k, (q.y + q.b) / 2.0 - d / 2.0, d, d), d / 2.0, if level == 0 { fade(c, 0.4) } else { c });
            let size = (12.0 * k).round();
            if size >= 6.0 { u.c.line(short(&g.nodes[i].name), mono(size as u16), rc(q.x + 20.0 * k, q.y, q.w() - 22.0 * k, q.h()), 0.0, ink); }
            let seen = R { x: q.x.max(view.x), y: q.y.max(view.y), r: q.r.min(view.r), b: q.b.min(view.b) };
            if seen.r > seen.x && seen.b > seen.y { u.zone(seen, act(i)) }
        }
        u.c.unclip(old);
    }
    // Bản đồ: mọi khai báo, kéo và phóng được, bên phải là chi tiết.
    fn chart(&mut self, u: &mut Ui, r: R, p: &Project) {
        let (th, g) = (u.th, &p.graph);
        let side = 270.0;
        let v = rc(r.x, r.y, r.w() - side, r.h());
        if g.goal.is_none() { u.c.line(t(lang::EMPTY), text(15), r, 0.5, th.dim); return }
        self.areas.push((v, "map"));
        u.zone(v, Act::Pan);
        let set: Vec<usize> = if self.dead { (0..g.nodes.len()).collect() } else { g.live().collect() };
        let plan = self.plan(u, g, &set, false, 52.0);
        let fit = { let k = ((v.w() - 60.0) / plan.w.max(1.0)).min((v.h() - 60.0) / plan.h.max(1.0)).clamp(0.15, 1.25); ((v.w() - plan.w * k) / 2.0, (v.h() - plan.h * k) / 2.0, k) };
        let a = *self.at.get_or_insert(fit);
        // Lưới nền dời theo bản đồ, dải tầng xen kẽ.
        let old = u.c.clip(v);
        let cell = 28.0 * a.2.max(0.5);
        let grid = blend(th.bg, th.line, 0.45);
        let mut x = v.x + a.0.rem_euclid(cell); while x < v.r { u.c.fill(rc(x, v.y, 1.0, v.h()), 0.0, grid); x += cell }
        let mut y = v.y + a.1.rem_euclid(cell); while y < v.b { u.c.fill(rc(v.x, y, v.w(), 1.0), 0.0, grid); y += cell }
        u.c.unclip(old);
        let hot = self.hot();
        let me = match hot { Act::Decl(i) if i < g.nodes.len() => Some(i), _ => None };
        let lit: Option<Vec<usize>> = me.map(|i| match self.show { Show::Near => { let mut l = g.next(i); l.extend(g.users(i)); l.push(i); l } Show::Path => g.path(i), Show::Below => g.reach(&[i], |j| g.next(j)), Show::Above => g.reach(&[i], |j| g.users(j)) });
        let (shade, show) = (self.shade, self.show);
        let deep = g.live().map(|i| g.nodes[i].depth).max().unwrap_or(0).max(1) as f32;
        let tone = |i: usize| {
            let n = &g.nodes[i];
            let c = if !n.used || n.same.is_some() { th.dim } else { match shade { 0 if n.kind != "theorem" => th.green, 0 if n.state == State::Proven => th.blue, 0 => state(g, i, &th), 1 => blend(CLUSTERS[n.cluster % 8], th.ink, 0.15), _ => blend(th.amber, th.blue, n.depth as f32 / deep) } };
            (c, match &lit { None => 1, Some(l) if l.contains(&i) => if Some(i) == me || show != Show::Near { 2 } else { 1 }, _ => 0 })
        };
        self.draw(u, g, &plan, (v.x + a.0, v.y + a.1, a.2), v, &tone, Act::Decl);
        self.facts(u, rc(v.r, r.y, side, r.h()), p);
    }
    /// Chi tiết của khai báo đang chọn; không chọn gì thì tổng quan.
    fn facts(&mut self, u: &mut Ui, r: R, p: &Project) {
        let (th, g) = (u.th, &p.graph);
        u.c.fill(r, 0.0, th.bg);
        u.c.fill(rc(r.x, r.y, 1.0, r.h()), 0.0, th.line);
        let up = self.up.get("facts").copied().unwrap_or(0.0);
        let mut c = Col { x: r.x + 16.0, w: r.w() - 32.0, y: r.y + 16.0 - up, view: r };
        let top = c.y;
        let old = u.c.clip(r);
        let see = look(p, th, self.hot());
        let line = |u: &mut Ui, c: &mut Col, s: &str, k: u32, on: bool, n: &str, a: Act| {
            let q = rc(c.x - 8.0, c.y, c.w + 16.0, 28.0);
            if q.y >= r.y && q.b <= r.b { if on || u.over(q) { u.c.fill(q, 7.0, th.hover) } u.zone(q, a) }
            u.c.fill(rc(c.x, c.y + 10.5, 7.0, 7.0), 3.5, k);
            let w = u.c.line(n, text(12), rc(c.x + c.w * 0.5, c.y, c.w * 0.5, 28.0), 1.0, th.dim);
            u.c.line(s, text(13), rc(c.x + 15.0, c.y, c.w - w - 21.0, 28.0), 0.0, th.ink);
            c.y += 28.0;
        };
        if let Some(i) = self.pick.filter(|&i| i < g.nodes.len()) {
            let n = &g.nodes[i];
            u.icon("x", rc(r.r - 40.0, c.y - 6.0, 28.0, 28.0), th.dim, Act::Clear);
            c.w -= 28.0;
            c.tag(u, &format!("{} · {} {}–{}", t(if n.kind == "theorem" { lang::TH } else { lang::DF }), t(lang::LINES), n.from, n.to));
            c.say(u, short(&n.name), mono(15), kind(g, i, &th));
            c.w += 28.0;
            c.y += 6.0;
            let word = if let Some(j) = n.same { lang::with(lang::SAME, short(&g.nodes[g.root(j)].name)) } else if !n.used { t(lang::DEAD).into() } else { t(match n.state { State::Proven => lang::PROVEN, State::Waiting => lang::WAITING, State::Open => lang::OPEN }).into() };
            c.say(u, &word, text(13), if n.used { state(g, i, &th) } else { th.dim });
            c.y += 8.0;
            let l = self.code(u, p, &n.sig, 12.0, c.w, &[]);
            u.rich(&l.0, c.x, c.y, th.ink, r, &see);
            c.y += l.0.h + 10.0;
            for (s, m, count) in [(lang::PATH, Show::Path, g.path(i).len()), (lang::BELOW, Show::Below, g.reach(&[i], |j| g.next(j)).len() - 1), (lang::ABOVE, Show::Above, g.reach(&[i], |j| g.users(j)).len() - 1)] { line(u, &mut c, t(s), th.accent, self.show == m, &count.to_string(), Act::Show(m)) }
            for (s, l) in [(lang::USES, g.next(i)), (lang::USED_BY, g.users(i))] {
                if l.is_empty() { continue }
                c.y += 12.0;
                c.tag(u, &format!("{} · {}", t(s), l.len()));
                for j in l { line(u, &mut c, short(&g.nodes[j].name), kind(g, j, &th), false, "", Act::Decl(j)) }
            }
            let far: Vec<_> = n.far.iter().filter_map(|&e| g.ext.get(e)).collect();
            if !far.is_empty() { c.y += 12.0; c.tag(u, t(lang::FROM_MATHLIB)); for e in far.iter().take(40) { c.say(u, &e.name, mono(12), th.ink); c.say(u, &e.module, text(11), th.dim); c.y += 5.0 } }
        } else {
            let live: Vec<usize> = g.live().collect();
            let th_ = |s: State| live.iter().filter(|&&i| g.nodes[i].kind == "theorem" && g.nodes[i].state == s).count().to_string();
            for (s, k, n) in [(lang::PROVEN, th.blue, th_(State::Proven)), (lang::WAITING, th.amber, th_(State::Waiting)), (lang::OPEN, th.red, th_(State::Open)), (lang::DEFS, th.green, live.iter().filter(|&&i| g.nodes[i].kind != "theorem").count().to_string())] { line(u, &mut c, t(s), k, false, &n, Act::Nothing) }
            c.y += 14.0;
            c.tag(u, t(lang::COLOUR));
            for (i, s) in lang::SHADES.iter().enumerate() { line(u, &mut c, t(*s), if self.shade == i { th.accent } else { th.off }, self.shade == i, "", Act::Shade(i)) }
            c.y += 8.0;
            let q = rc(c.x - 16.0, c.y, c.w + 32.0, 44.0);
            u.toggle(q, t(lang::SHOW_DEAD), "dead", self.dead, Act::Dead);
            c.y += 58.0;
            c.tag(u, t(lang::TH));
            for i in live.into_iter().filter(|&i| g.nodes[i].kind == "theorem") { line(u, &mut c, short(&g.nodes[i].name), if g.nodes[i].state == State::Proven { th.blue } else { state(g, i, &th) }, false, "", Act::Decl(i)) }
        }
        u.c.unclip(old);
        if self.roll(r, "facts", c.y - top + 32.0) != up { u.m.busy = true }
        self.bar(u, r, "facts", false);
    }

    // Diễn biến của hội đồng, mới nhất ở dưới cùng.
    fn council(&mut self, u: &mut Ui, r: R, p: &Project) {
        let th = u.th;
        let w = (r.w() - 72.0).min(760.0);
        let x = r.x + (r.w() - w) / 2.0;
        // Dãy bước và nút dừng hoặc chạy tiếp ở trên cùng.
        let mut at = r.x + 24.0;
        for &i in p.path() {
            let (done, now) = (i < p.stage, i == p.stage && p.settled);
            if i > 0 { u.c.line("·", text(13), rc(at, r.y, 14.0, 40.0), 0.5, th.dim); at += 18.0 }
            let dot = rc(at, r.y + 17.0, 7.0, 7.0);
            if done || now { u.c.fill(dot, 3.5, if done { th.on } else { th.accent }) } else { u.c.frame(dot, 3.5, 1.0, th.dim) }
            let l = u.c.lay(t(lang::STAGES[i]), if now { med(13) } else { text(13) }, 200.0, 1);
            u.c.draw(&l, at + 13.0, r.y + (40.0 - l.h) / 2.0, if done || now { th.ink } else { th.dim });
            let q = rc(at - 4.0, r.y + 4.0, l.w + 21.0, 32.0);
            if p.settled { u.zone(q, Act::Step(p.id.clone(), i)) }
            at = q.r;
        }
        if p.settled && p.stage < 6 { u.pill(r.r - 14.0, r.y + 6.0, t(if p.running { lang::STOP } else { lang::RUN }), false, if p.running { Act::Halt(p.id.clone()) } else { Act::Go(p.id.clone()) }); }
        u.c.fill(rc(r.x, r.y + 40.0, r.w(), 1.0), 0.0, th.line);
        let low = self.writer(u, r, r.x + (r.w() - (r.w() - 60.0).min(760.0)) / 2.0, (r.w() - 60.0).min(760.0));
        let v = R { y: r.y + 41.0, b: low - 4.0, ..r };
        if p.log.is_empty() && p.error.is_empty() { u.c.line(t(lang::EMPTY), text(15), v, 0.5, th.dim); return }
        // Xếp từ dưới lên và chỉ dàn những dòng cần thấy.
        let up = self.up.get("log").copied().unwrap_or(0.0);
        let old = u.c.clip(v);
        let mut y = v.b - 8.0 + up;
        let mut long = 16.0;
        let oops = (!p.error.is_empty()).then(|| ("", "", lang::error(&p.error)));
        for (who, kind, s) in oops.into_iter().chain(p.log.iter().rev().take(160).map(|l| (l.who.as_str(), l.kind.as_str(), l.text.clone()))) {
            let raw = matches!(kind, "lean" | "draw" | "tidy" | "marks" | "write" | "search" | "read");
            let s = if kind.is_empty() { lang::error(&s) } else { s };
            let s = s.lines().filter(|l| !l.trim().is_empty()).take(14).collect::<Vec<_>>().join("\n");
            let c = match kind { "pass" => th.on, "" | "wrong" | "draw" => th.red, "lean" if s.contains(": error:") => th.red, "grade" | "steer" => th.amber, _ => th.accent };
            let l = self.prose_plain(u, &s, if raw { 4 } else { 0 }, if raw { 12.0 } else { 14.0 }, w - 24.0);
            let h = l.0.h + if who.is_empty() { 18.0 } else { 40.0 };
            y -= h + 8.0;
            long += h + 8.0;
            if y > v.b || y + h < v.y { continue }
            let q = rc(x, y, w, h);
            u.c.fill(q, 10.0, th.card);
            u.c.fill(rc(x, y + 10.0, 3.0, h - 20.0), 1.5, c);
            if !who.is_empty() { let n = u.c.line(&lang::who(who), med(13), rc(x + 14.0, y + 8.0, w * 0.6, 18.0), 0.0, th.ink); u.c.line(lang::kind(kind), text(12), rc(x + n + 24.0, y + 8.0, w * 0.35, 18.0), 0.0, c); }
            u.rich(&l.0, x + 14.0, q.b - 8.0 - l.0.h, if who.is_empty() { c } else { th.ink }, v, &|_| (th.ink, Act::Nothing, false));
        }
        u.c.unclip(old);
        if self.roll(v, "log", long) != up { u.m.busy = true }
        self.bar(u, v, "log", true);
    }
    /// Chữ thô, không hiểu dấu nào là định dạng.
    fn prose_plain(&mut self, u: &mut Ui, s: &str, face: usize, size: f32, w: f32) -> Rc<(Rich, Vec<f32>)> { if face == 4 { self.code(u, &Project::default(), s, size, w, &[]) } else { self.prose(u, s, face, size, w) } }

    /// Nhật ký của cả app, dòng mới nhất ở dưới cùng.
    fn logs(&mut self, u: &mut Ui, r: R) {
        let th = u.th;
        let v = rc(r.x, r.y, r.w(), r.h() - 12.0);
        if self.rows.is_empty() { u.c.line(t(lang::EMPTY), text(15), v, 0.5, th.dim); return }
        let up = self.up.get("rows").copied().unwrap_or(0.0);
        let (x, w, old) = (r.x + 18.0, r.w() - 40.0, u.c.clip(v));
        let (mut y, mut long) = (v.b - 8.0 + up, 16.0);
        for r in self.rows.iter().rev() {
            let l = u.c.lay(&r.text, mono(11), w - 66.0, 4);
            let h = l.h + 24.0;
            y -= h;
            long += h;
            if y > v.b || y + h < v.y { continue }
            u.c.line(&r.clock(), mono(11), rc(x, y, 62.0, 16.0), 0.0, th.dim);
            u.c.line(&r.who, med(12), rc(x + 66.0, y, w - 66.0, 16.0), 0.0, th.accent);
            u.c.draw(&l, x + 66.0, y + 17.0, th.ink);
        }
        u.c.unclip(old);
        if self.roll(v, "rows", long) != up { u.m.busy = true }
        self.bar(u, v, "rows", true);
        u.pill(v.r - 18.0, v.y + 12.0, t(lang::COPY), false, Act::Copy);
    }

    // Cả tệp Lean, có số dòng; dải màu bên trái là tình trạng của khai báo.
    fn lean(&mut self, u: &mut Ui, r: R, p: &Project) {
        let (th, g) = (u.th, &p.graph);
        if p.code.is_empty() { u.c.line(t(lang::EMPTY), text(15), r, 0.5, th.dim); return }
        let hot = self.hot();
        let left = 64.0;
        let l = self.code(u, p, &p.code, 13.0, r.w() - left - 40.0, &[]);
        let up = self.roll(r, "code", l.0.h + 40.0);
        let (y0, old) = (r.y + 18.0 - up, u.c.clip(r));
        for (i, n) in g.nodes.iter().enumerate() {
            let (Some(&a), Some(&b)) = (l.1.get(n.from.max(1) - 1), l.1.get(n.to)) else { continue };
            let q = R { x: r.x + 6.0, y: (y0 + a).max(r.y), r: r.r - 16.0, b: (y0 + b).min(r.b) };
            if q.y >= q.b { continue }
            if hot == Act::Decl(i) { u.c.fill(q, 6.0, fade(kind(g, i, &th), 0.1)) }
            u.c.fill(rc(r.x + left - 12.0, q.y, 3.0, q.h()), 1.5, if n.used && n.same.is_none() { state(g, i, &th) } else { th.off });
            u.zone(R { r: r.x + left, ..q }, Act::Decl(i));
        }
        for (i, y) in l.1.iter().enumerate().take(l.1.len() - 1) { if y0 + y + 20.0 > r.y && y0 + y < r.b { u.c.line(&(i + 1).to_string(), mono(12), rc(r.x, y0 + y, left - 22.0, 20.0), 1.0, th.dim); } }
        u.rich(&l.0, r.x + left, y0, th.ink, r, &look(p, th, hot));
        u.c.unclip(old);
        u.pill(r.r - 18.0, r.y + 12.0, t(lang::COPY), false, Act::Copy);
        self.bar(u, r, "code", false);
    }
}
