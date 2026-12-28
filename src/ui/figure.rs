//! Bài đọc của bài hình: lời giải và các bước máy đã kiểm ở bên trái, hình vẽ ở bên phải. Rê vào một bước thì hình tô đúng những gì bước đó nói tới.
use super::{app::*, canvas::{blend, fade}, geom::*, kit::Ui, lang::{self, t}, view::Col};
use crate::engine::{geo::SIDE, project::{Mark, Part, Project}};

/// Các bước của mọi ý được đánh số liền nhau; đây là số của bước đầu trong từng ý.
fn starts(p: &Project) -> Vec<usize> { p.geo.iter().scan(0, |n, g| { let a = *n; *n += g.rows.len(); Some(a) }).collect() }
/// Một nét của hình, `k` là độ phóng.
pub fn trace(u: &mut Ui, m: &Mark, at: (f32, f32), k: f32, c: u32, w: f32) {
    let p = |i: usize| (at.0 + m.at[i] * k, at.1 + m.at[i + 1] * k);
    match m.at.len() {
        3 => { let ((x, y), r) = (p(0), m.at[2] * k + w / 2.0); u.c.frame(rc(x - r, y - r, r * 2.0, r * 2.0), r, w, c) }
        4 if m.look == 2 => { let (a, b) = (p(0), p(2)); let n = ((b.0 - a.0).hypot(b.1 - a.1) / 7.0).max(1.0) as usize; for i in 0..n { let f = |t: f32| { let t = t / n as f32; (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) }; u.c.stroke(f(i as f32), f(i as f32 + 0.45), w, c) } }
        4 => u.c.stroke(p(0), p(2), w, c),
        _ => { u.c.area([p(0), p(2), p(4)], fade(c, 0.16)); for (a, b) in [(0, 2), (2, 4), (4, 0)] { u.c.stroke(p(a), p(b), w, c) } }
    }
}
impl App {
    pub fn geometry(&mut self, u: &mut Ui, r: R, p: &Project) {
        let (th, from) = (u.th, starts(p));
        let side = (r.w() * 0.42).clamp(260.0, 480.0);
        let v = rc(r.x, r.y, r.w() - side, r.h());
        let hot = match self.hot() { Act::Decl(i) => Some(i), _ => None };
        let up = { let most = self.long.get("read").copied().unwrap_or(0.0); let x = self.up.entry("read").or_insert(0.0); *x = x.clamp(0.0, most.max(0.0)); *x };
        let w = (v.w() - 60.0).min(660.0);
        let mut c = Col { x: v.x + (v.w() - w) / 2.0, w, y: v.y + 30.0 - up, view: v };
        // Số trong ngoặc của bài hình là số bước, nên công thức không đánh số.
        let (top, mut eq) = (c.y, super::rich::BARE);
        self.marks.clear();
        let old = u.c.clip(v);
        let rich = |me: &mut App, u: &mut Ui, c: &mut Col, s: &str, size: f32, eq: &mut usize| { let l = me.numbered(u, s, 2, size, c.w, eq); u.rich(&l.0, c.x, c.y, th.ink, v, &|_| (th.ink, Act::Nothing, false)); c.y += l.0.h };
        let room = if self.printed(p) { 170.0 } else { 0.0 };
        if room > 0.0 && c.y > v.y && u.live { super::sheet::buttons(u, c.x + c.w, c.y + 6.0); }
        c.w -= room; c.say(u, &crate::engine::paper::flat(if p.text.title.is_empty() { &p.title } else { &p.text.title }), serif(32), th.ink); c.w += room;
        if !p.text.subtitle.is_empty() { c.y += 4.0; c.say(u, &crate::engine::paper::flat(&p.text.subtitle), Font { size: 18, face: 3 }, th.dim) }
        c.y += 14.0;
        if !self.said.is_empty() { let l = u.c.lay(&lang::error(&self.said), text(13), c.w, 6); c.put(u, &l, th.red); c.y += 8.0 }
        c.head(u, t(lang::PROBLEM), th.ink);
        rich(self, u, &mut c, if p.text.intro.is_empty() { &p.input } else { &p.text.intro }, 17.0, &mut eq);
        for (name, list) in [(lang::RESULT, &p.text.cards), (lang::PROOF, &p.text.proof)] { for k in list { c.head(u, t(name), th.ink); rich(self, u, &mut c, &k.text, 17.0, &mut eq) } }
        for (n, g) in p.geo.iter().enumerate().filter(|g| !g.1.rows.is_empty()) {
            let many = if p.geo.len() > 1 { format!(" {}: {}", n + 1, lang::claim(&g.goal)) } else { String::new() };
            c.head(u, &format!("{}{many}", t(lang::STEPS)), th.ink);
            self.marks.push((from[n], c.y - top));
            for (i, s) in g.rows.iter().enumerate() {
                let i = from[n] + i;
                let why = if s.uses.is_empty() { lang::rule(&s.rule).to_string() } else { format!("{} · {}", lang::rule(&s.rule), lang::claim(&s.uses)) };
                let (a, b) = (u.c.lay(&lang::claim(&s.claim), serif(16), c.w - 44.0, 9), u.c.lay(&why, text(12), c.w - 44.0, 9));
                let q = rc(c.x - 8.0, c.y, c.w + 16.0, a.h + b.h + 12.0);
                if q.b > v.y && q.y < v.b {
                    let goal = s.rule == "goal";
                    if goal { u.c.fill(q, 7.0, fade(th.on, 0.1)) }
                    if hot == Some(i) { u.c.fill(q, 7.0, fade(th.accent, 0.12)) }
                    u.c.line(&s.no, text(12), rc(c.x - 4.0, c.y + 5.0, 32.0, a.step), 1.0, if goal { th.green } else { th.dim });
                    u.c.draw(&a, c.x + 40.0, c.y + 5.0, if goal { th.green } else { th.ink });
                    u.c.draw(&b, c.x + 40.0, c.y + 6.0 + a.h, th.dim);
                    let q = R { y: q.y.max(v.y), b: q.b.min(v.b), ..q };
                    u.zone(q, Act::Decl(i));
                }
                c.y = q.b;
            }
        }
        c.y += 60.0;
        u.c.unclip(old);
        if self.roll(v, "read", c.y - top + 30.0) != up { u.m.busy = true }
        self.bar(u, v, "read", false);

        // Hình của ý đang xem, đứng yên khi bài đọc cuộn; dưới nó là những gì đề cho.
        let q = rc(v.r, r.y, side, r.h());
        u.c.fill(rc(q.x, q.y, 1.0, q.h()), 0.0, th.line);
        let n = hot.or(self.pick).map_or(0, |i| from.iter().rposition(|a| *a <= i).unwrap_or(0));
        let Some(g) = p.geo.get(n) else { u.c.line(t(lang::EMPTY), text(14), q, 0.5, th.dim); return };
        let mut y = q.y;
        if p.geo.len() > 1 {
            let mut x = q.x + 14.0;
            for (i, a) in from.iter().enumerate().take(9) {
                let b = rc(x, q.y + 10.0, 30.0, 26.0);
                if i == n { u.c.fill(b, 13.0, th.off) } else if u.over(b) { u.c.fill(b, 13.0, th.hover) }
                u.c.line(&(i + 1).to_string(), med(13), b, 0.5, th.ink);
                u.zone(b, Act::Jump(*a));
                x = b.r + 4.0;
            }
            y += 36.0;
        }
        if !g.dots.is_empty() {
            let k = ((side - 24.0) / SIDE).min(q.h() * 0.62 / SIDE);
            let row = hot.and_then(|i| g.rows.get(i.checked_sub(from[n])?));
            self.shape(u, g, (q.x + (side - SIDE * k) / 2.0, y + 6.0), k, row.map_or(&[][..], |r| &r.marks), rc(q.x + 1.0, y, side - 1.0, SIDE * k + 12.0));
            y += SIDE * k + 12.0;
            u.c.fill(rc(q.x, y, side, 1.0), 0.0, th.line);
        }
        let v = R { x: q.x + 1.0, y: y + 1.0, ..q };
        let up = self.up.get("info").copied().unwrap_or(0.0);
        let old = u.c.clip(v);
        let mut c = Col { x: q.x + 18.0, w: side - 36.0, y: v.y + 14.0 - up, view: v };
        let top = c.y;
        for (name, l) in [(lang::GIVEN, g.given.clone()), (lang::EXTRA, g.extra.iter().map(|e| format!("{}: {}", e.0, e.1)).collect()), (lang::TO_PROVE, vec![g.goal.clone()])] {
            if l.is_empty() { continue }
            c.tag(u, t(name));
            for s in l { c.say(u, &lang::claim(&s), serif(15), if name == lang::EXTRA { th.amber } else if name == lang::TO_PROVE { th.green } else { th.ink }); c.y += 3.0 }
            c.y += 12.0;
        }
        u.c.unclip(old);
        if self.roll(v, "info", c.y - top + 24.0) != up { u.m.busy = true }
        self.bar(u, v, "info", false);
    }
    /// Hình vẽ; `lit` là những nét của bước đang chỉ tới.
    fn shape(&self, u: &mut Ui, g: &Part, at: (f32, f32), k: f32, lit: &[Mark], view: R) {
        let th = u.th;
        let old = u.c.clip(view);
        for m in &g.marks {
            let (c, w) = match m.look { 0 => (th.ink, 1.4), 3 => (th.amber, 1.4), 4 => (th.on, 2.4), _ => (blend(th.bg, th.dim, 0.6), 1.1) };
            trace(u, m, at, k, if lit.is_empty() || m.look == 4 { c } else { blend(th.bg, c, 0.45) }, w);
        }
        for m in lit { trace(u, m, at, k, th.accent, 2.6) }
        for d in &g.dots {
            let ((x, y), c) = ((at.0 + d.at[0] * k, at.1 + d.at[1] * k), if d.new { th.amber } else { th.ink });
            u.c.fill(rc(x - 4.5, y - 4.5, 9.0, 9.0), 4.5, th.bg);
            u.c.fill(rc(x - 3.2, y - 3.2, 6.4, 6.4), 3.2, c);
            // Tên giữ nguyên cỡ và khoảng cách tới điểm khi hình phóng to.
            u.c.line(&d.name, Font { size: 15, face: 3 }, rc(x + d.tag[0] - d.at[0] - 25.0, y + d.tag[1] - d.at[1] - 12.0, 50.0, 24.0), 0.5, c);
        }
        u.c.unclip(old);
    }
}
