use super::{app::*, canvas::*, font::{Fonts, GUEST}, geom::*, kit::*, lang, paper};
use crate::{engine::{paper::{shrink, tex, A4, PENS}, project::{Mark, Project}}, os};

struct Sign { c: char, face: u8, id: u16, size: f32, x: f32, y: f32, wide: f32, grey: bool, bold: bool, pre: &'static str }
struct Side { signs: std::ops::Range<usize>, boxes: Vec<[f32; 4]>, lines: Vec<Mark>, h: f32 }
pub struct Sheet { pub pdf: bool, pub name: String, pub bytes: Vec<u8>, pub big: bool, signs: Vec<Sign>, sides: Vec<Side>, wide: f32, pick: (usize, usize), at: (f32, f32, f32) }
const GAP: f32 = 14.0;
const PRE: [&str; 4] = ["", " ", "\n", "\n\n"];
const SMALL: f32 = 10.0;
const SECOND: u8 = 48;

impl Sheet {
    pub fn new(f: &mut Fonts, p: &Project, pdf: bool) -> Option<Sheet> {
        let l = paper::blocks(p);
        let name = paper::name(p, if pdf { "pdf" } else { "tex" });
        let mut o = Sheet { pdf, name, bytes: vec![], big: false, signs: vec![], sides: vec![], wide: A4.0, pick: (0, 0), at: (0.0, 0.0, 1.0) };
        let s = tex(&l, lang::now());
        if pdf { o.pages(f, &l, &s)? } else { o.lines(f, &s); o.bytes = s.into_bytes() }
        Some(o)
    }
    fn pages(&mut self, f: &mut Fonts, l: &[crate::engine::paper::Block], s: &str) -> Option<()> {
        let (pages, chars) = super::tex::pages(f, s)?;
        for p in &pages {
            let from = self.signs.len();
            for m in &p.marks {
                let wide = f.advance(m.face, m.id) * m.size;
                let pre = match self.signs[from..].last() { None => if from > 0 { "\n" } else { "" }, Some(q) if (m.y - q.y).abs() > q.size.max(m.size) * 0.95 || m.x < q.x => "\n", Some(q) if m.x - q.x - q.wide > m.size.max(q.size) * 0.16 => " ", _ => "" };
                let c = chars.get(&m.face).and_then(|c| c.get(&m.id)).copied().unwrap_or('?');
                self.signs.push(Sign { c, face: m.face, id: m.id, size: m.size, x: m.x, y: m.y, wide, grey: m.grey, bold: m.bold, pre });
            }
            self.sides.push(Side { signs: from..self.signs.len(), boxes: p.boxes.clone(), lines: p.lines.clone(), h: A4.1 });
        }
        self.bytes = paper::file(f, l, &pages, chars)?;
        Some(())
    }
    fn lines(&mut self, f: &mut Fonts, s: &str) {
        let (side, step) = (28.0, SMALL * 1.5);
        let mut y = side + SMALL;
        let mut pre = "";
        for l in s.lines() {
            let mut x = side;
            for c in l.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()) {
                let g = f.pick(c, 4);
                let w = g.wide * SMALL;
                if x + w > A4.0 - side { (x, y) = (side + SMALL, y + step) }
                self.signs.push(Sign { c, face: g.face, id: g.id, size: SMALL, x, y, wide: w, grey: l.trim_start().starts_with('%'), bold: false, pre });
                (x, pre) = (x + w, "");
            }
            y += step;
            pre = match pre { "" => "\n", _ => "\n\n" };
        }
        self.sides.push(Side { signs: 0..self.signs.len(), boxes: vec![], lines: vec![], h: y + side });
    }
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn pack(&self, f: &mut Fonts) -> Option<Vec<u8>> {
        let mut used: std::collections::BTreeMap<u8, std::collections::HashMap<u16, char>> = Default::default();
        for s in &self.signs { used.entry(s.face).or_default().insert(s.id, s.c); }
        let fonts: Vec<_> = used.into_iter().map(|(k, c)| Some((k, shrink(&f.source(k, c)?)?))).collect::<Option<_>>()?;
        let mut o = vec![];
        let int = |o: &mut Vec<u8>, n: usize| o.extend((n as u32).to_le_bytes());
        int(&mut o, fonts.len());
        for (_, s) in &fonts { int(&mut o, s.file.len()); o.extend(&s.file) }
        int(&mut o, self.signs.len());
        for s in &self.signs {
            let k = fonts.iter().position(|x| x.0 == s.face)?;
            int(&mut o, s.c as usize);
            for v in [s.size, s.x, s.y, s.wide] { o.extend(v.to_le_bytes()) }
            o.extend(fonts[k].1.to.get(&s.id)?.to_le_bytes());
            o.extend([k as u8, s.grey as u8 | (s.bold as u8) << 1 | (PRE.iter().position(|p| *p == s.pre)? as u8) << 2]);
        }
        int(&mut o, self.sides.len());
        for s in &self.sides { int(&mut o, s.signs.end); int(&mut o, s.boxes.len()); for v in s.boxes.iter().flatten().chain([&s.h]) { o.extend(v.to_le_bytes()) } int(&mut o, s.lines.len()); for m in &s.lines { int(&mut o, m.look as usize); int(&mut o, m.at.len()); for v in &m.at { o.extend(v.to_le_bytes()) } } }
        o.extend(&self.bytes);
        Some(o)
    }
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn unpack(f: &mut Fonts, name: String, pdf: bool, b: &[u8], second: bool) -> Option<Sheet> {
        let own = GUEST + if second { SECOND } else { 0 };
        let mut o = Sheet { pdf, name, bytes: vec![], big: false, signs: vec![], sides: vec![], wide: A4.0, pick: (0, 0), at: (0.0, 0.0, 1.0) };
        if !pdf { o.lines(f, std::str::from_utf8(b).ok()?); o.bytes = b.into(); return Some(o) }
        struct In<'a>(&'a [u8]);
        impl<'a> In<'a> {
            fn cut(&mut self, n: usize) -> Option<&'a [u8]> { let (a, r) = self.0.split_at_checked(n)?; self.0 = r; Some(a) }
            fn int(&mut self) -> Option<usize> { Some(u32::from_le_bytes(self.cut(4)?.try_into().ok()?) as usize) }
            fn real(&mut self) -> Option<f32> { Some(f32::from_le_bytes(self.cut(4)?.try_into().ok()?)) }
        }
        let mut r = In(b);
        let fonts = r.int()?;
        if fonts > 40 { return None }
        for i in 0..fonts { let n = r.int()?; f.guest(own + i as u8, r.cut(n)?.to_vec())? }
        for _ in 0..r.int()? {
            let (c, size, x, y, wide) = (char::from_u32(r.int()? as u32)?, r.real()?, r.real()?, r.real()?, r.real()?);
            let k = r.cut(4)?;
            if k[2] as usize >= fonts { return None }
            o.signs.push(Sign { c, face: own + k[2], id: u16::from_le_bytes([k[0], k[1]]), size, x, y, wide, grey: k[3] & 1 > 0, bold: k[3] & 2 > 0, pre: PRE.get(k[3] as usize >> 2)? });
        }
        let mut from = 0;
        for _ in 0..r.int()? {
            let (end, n) = (r.int()?, r.int()?);
            if end < from || end > o.signs.len() { return None }
            let boxes = (0..n).map(|_| Some([r.real()?, r.real()?, r.real()?, r.real()?])).collect::<Option<_>>()?;
            let h = r.real()?;
            let lines = (0..r.int()?).map(|_| { let (look, n) = (r.int()? as u8, r.int()?); if !matches!(n, 3 | 4 | 6) { return None } Some(Mark { look: look.min(6), at: (0..n).map(|_| r.real()).collect::<Option<_>>()? }) }).collect::<Option<_>>()?;
            o.sides.push(Side { signs: from..end, boxes, lines, h });
            from = end;
        }
        o.bytes = r.0.into();
        Some(o)
    }
    fn long(&self, k: f32) -> f32 { self.sides.iter().map(|s| s.h * k + GAP).sum::<f32>() + GAP }
    fn near(&self, p: (f32, f32)) -> usize {
        let (x, mut y, k) = self.at;
        let (mut best, mut far) = (0, f32::MAX);
        for s in &self.sides {
            for i in s.signs.clone() {
                let g = &self.signs[i];
                let mid = g.x + g.wide / 2.0;
                let (dx, dy) = ((p.0 - x) / k - mid, (p.1 - y) / k - (g.y - g.size * 0.35));
                let d = (dy.abs() - g.size * 0.6).max(0.0) * 1000.0 + dx.abs();
                if d < far { (far, best) = (d, i + (dx > 0.0) as usize) }
            }
            y += s.h * k + GAP;
        }
        best
    }
    pub fn press(&mut self, p: (f32, f32)) { let i = self.near(p); self.pick = (i, i) }
    pub fn drag(&mut self, p: (f32, f32)) { self.pick.1 = self.near(p) }
    pub fn all(&mut self) { self.pick = (0, self.signs.len()) }
    pub fn text(&self) -> String {
        let (a, b) = (self.pick.0.min(self.pick.1), self.pick.0.max(self.pick.1));
        let whole = a == b;
        if whole && !self.pdf { return String::from_utf8_lossy(&self.bytes).into_owned() }
        let l = if whole { &self.signs[..] } else { &self.signs[a..b] };
        let mut o = String::new();
        for (i, g) in l.iter().enumerate() { if i > 0 { o += g.pre } o.push(g.c) }
        o
    }
}
impl App {
    pub fn sheet(&mut self, u: &mut Ui) {
        let Some(mut s) = self.view.take() else { return };
        let all = rc(0.0, 0.0, self.w, self.h);
        u.c.fill(all, 0.0, fade(0xff00_0000, 0.4));
        u.zone(all, Act::Shut);
        let mut twin = self.twin.take();
        let n = 1.0 + twin.is_some() as u8 as f32;
        let gap = if s.big { 1.0 } else { 12.0 };
        let w = if s.big { (self.w - gap * (n - 1.0)) / n } else { ((self.w - 48.0 - gap * (n - 1.0)) / n).min(700.0) };
        let x = (self.w - w * n - gap * (n - 1.0)) / 2.0;
        let (y, h) = if s.big { (TOP, self.h - TOP) } else { (TOP + 8.0, self.h - TOP - 32.0) };
        let big = s.big;
        self.paper(u, Some(&mut s), rc(x, y, w, h), big, false, "");
        if let Some(t) = &mut twin { self.paper(u, t.sheet.as_mut(), rc(x + w + gap, y, w, h), big, true, &t.fault) }
        (self.view, self.twin) = (Some(s), twin);
        self.tongues(u, all);
    }
    fn paper(&mut self, u: &mut Ui, s: Option<&mut Sheet>, b: R, big: bool, second: bool, fault: &str) {
        let th = u.th;
        let name = if second { "twin" } else { "sheet" };
        let rad = if big { 0.0 } else { 14.0 };
        if !big { u.c.shadow(rc(b.x, b.y + 6.0, b.w(), b.h()), 14.0, 26.0, 0x4800_0000) }
        u.c.fill(b, rad, th.side);
        u.zone(b, Act::Nothing);
        let half = self.w / 2.0;
        self.areas.push((if second { rc(half, 0.0, self.w - half, self.h) } else { rc(0.0, 0.0, self.w, self.h) }, name));
        let Some(s) = s else {
            self.waiting(u, b, fault);
            return
        };
        let v = R { y: b.y + 48.0, b: b.b - rad / 2.0, ..b };
        let k = ((b.w() - 48.0) / s.wide).min(1.7);
        let up = self.roll(v, name, s.long(k));
        s.at = (b.x + (b.w() - s.wide * k) / 2.0, v.y + GAP - up, k);
        u.zone(v, Act::Text);
        let old = u.c.clip(v);
        let (from, to) = (s.pick.0.min(s.pick.1), s.pick.0.max(s.pick.1));
        let (x, mut y) = (s.at.0, s.at.1);
        let (paper, ink, grey) = if s.pdf { (0xffff_ffff, 0xff11_1111, 0xff66_6666) } else { (th.card, th.ink, th.dim) };
        for p in &s.sides {
            let page = rc(x, y, s.wide * k, p.h * k);
            y += p.h * k + GAP;
            if page.b < v.y || page.y > v.b { continue }
            u.c.fill(page, 3.0, paper);
            let seen = |g: &Sign| { let y = page.y + g.y * k; y > v.y - g.size * k && y < v.b + g.size * k };
            for m in &p.lines {
                let (_, c, w) = PENS[m.look as usize];
                let (c, w, p) = (c | 0xff00_0000, (w * k).max(1.0), |i: usize| (page.x + m.at[i] * k, page.y + m.at[i + 1] * k));
                match m.look { 6 => { let ((x, y), r) = (p(0), m.at[2] * k); u.c.fill(rc(x - r, y - r, r * 2.0, r * 2.0), r, c) } _ => super::figure::trace(u, m, (page.x, page.y), k, c, w) }
            }
            for i in from.max(p.signs.start)..to.min(p.signs.end) {
                let g = &s.signs[i];
                if !seen(g) { continue }
                let next = s.signs.get(i + 1).filter(|n| i + 1 < to && !n.pre.starts_with('\n') && n.x > g.x).map_or(g.wide, |n| n.x - g.x);
                u.c.fill(rc(page.x + g.x * k, page.y + (g.y - g.size * 0.9) * k, next * k + 0.5, g.size * 1.2 * k), 0.0, blend(paper, 0xff2b_7bff, 0.35));
            }
            for g in &s.signs[p.signs.clone()] {
                if !seen(g) { continue }
                let (gx, gy, z) = (page.x + g.x * k, page.y + g.y * k, g.size * k);
                let c = if g.grey { grey } else { ink };
                if g.c == ' ' { continue }
                u.c.bit(g.face, g.id, z, gx, gy, c);
                if g.bold { u.c.bit(g.face, g.id, z, gx + z * 0.03, gy, c) }
            }
            for q in &p.boxes { if q[3] < 2.0 { let h = (q[3] * k).max(1.0); u.c.fill(rc(page.x + q[0] * k, (page.y + q[1] * k).round(), q[2] * k, h), 0.0, ink) } else { u.c.frame(rc(page.x + q[0] * k, page.y + q[1] * k, q[2] * k, q[3] * k), 0.0, 1.0, ink) } }
        }
        u.c.unclip(old);
        self.bar(u, v, name, false);
        u.c.fill(rc(b.x, v.y, b.w(), 1.0), 0.0, th.line);
        let mut x = b.r - 42.0;
        for (n, a) in [("x", if second { Act::Drop } else { Act::Shut }), (if big { "narrow" } else { "wide" }, Act::Wide), ("save", Act::Export(second)), ("", Act::Turn), ("copy", Act::Grab(second))] {
            let q = rc(x, b.y + 8.0, 32.0, 32.0);
            match n {
                "" if second => continue,
                "" => {
                    x = self.translator(u, x + 30.0, b.y + 10.0) - 38.0;
                    continue
                }
                "save" if self.saving => { u.c.line("…", med(14), q, 0.5, th.dim); }
                _ => u.icon(n, q, if n == "save" { th.accent } else { th.dim }, a),
            }
            x -= 36.0;
        }
        u.c.line(&s.name, med(14), rc(b.x + 18.0, b.y, (x + 28.0 - b.x - 18.0).max(0.0), 48.0), 0.0, th.ink);
        if second { return }
        if !self.said.is_empty() { let l = u.c.lay(&lang::error(&self.said), text(13), b.w() - 72.0, 3); let q = rc(b.x + 24.0, b.b - l.h - 36.0, l.w + 24.0, l.h + 16.0); u.c.fill(q, 10.0, th.pop); u.c.draw(&l, q.x + 12.0, q.y + 8.0, th.red) }
    }
    pub fn short(&mut self, c: char) -> bool {
        let Some(s) = self.leaf() else { return false };
        match c { 'a' => s.all(), 'c' => os::copy(&s.text()), _ => return false }
        true
    }
}
pub fn buttons(u: &mut Ui, r: f32, y: f32) -> f32 {
    let th = u.th;
    let mut x = r;
    for (s, pdf) in [("PDF", true), ("TeX", false)] {
        let l = u.c.lay(s, med(13), 99.0, 1);
        let q = rc(x - l.w - 38.0, y, l.w + 38.0, 30.0);
        u.c.fill(q, 15.0, th.accent);
        if u.over(q) { u.c.fill(q, 15.0, 0x22ff_ffff) }
        u.c.icon("file", 14.0, rc(q.x + 9.0, q.y, 16.0, 30.0), th.on_ink);
        u.c.draw(&l, q.x + 28.0, q.y + (30.0 - l.h) / 2.0, th.on_ink);
        u.zone(q, Act::View(pdf));
        x = q.x - 8.0;
    }
    r - x
}
#[cfg(test)]
pub mod tests { use super::*;
    pub fn frame(s: &Sheet) -> (usize, f32, f32, f32, Vec<f32>, usize) {
        let l = || s.signs.iter().filter(|g| g.c != ' ');
        let mut sizes: Vec<f32> = l().map(|g| g.size).collect();
        sizes.sort_by(f32::total_cmp); sizes.dedup();
        (s.sides.len(), l().map(|g| g.x).fold(f32::MAX, f32::min), l().map(|g| g.x + g.wide).fold(0.0, f32::max), l().map(|g| g.y).fold(0.0, f32::max), sizes, l().filter(|g| g.id == 0).count())
    }
    #[test] fn travels_to_the_browser() {
        let mut p = Project { stage: 6, title: "Sum".into(), input: "Prove x^2 ≥ 0 for all x ∈ ℝ.\n:: x^2 ≥ 0".into(), ..Default::default() };
        p.text.title = "Squares are not negative".into();
        let mut f = Fonts::default();
        let a = lang::within(3, || Sheet::new(&mut f, &p, true)).unwrap();
        let b = a.pack(&mut f).unwrap();
        let q = Sheet::unpack(&mut Fonts::default(), a.name.clone(), true, &b, true).unwrap();
        assert!(q.bytes == a.bytes && q.bytes.starts_with(b"%PDF") && q.text() == a.text() && q.sides.len() == a.sides.len() && !q.signs.is_empty());
        for n in (0..b.len() - a.bytes.len()).step_by(997) { assert!(Sheet::unpack(&mut Fonts::default(), a.name.clone(), true, &b[..n], false).is_none(), "{n}") }
    }
}
