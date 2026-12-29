use super::{app::*, geom::*, kit::*, lang::{self, t}, sheet::Sheet};
use crate::{engine::{project::Project, Cmd}, os};

pub struct Twin { pub lang: usize, pub sheet: Option<Sheet>, pub fault: String }
impl App {
    pub fn page(&self, twin: bool) -> Option<&Sheet> { if twin { self.twin.as_ref()?.sheet.as_ref() } else { self.view.as_ref() } }
    pub fn leaf(&mut self) -> Option<&mut Sheet> { if self.held { self.twin.as_mut()?.sheet.as_mut() } else { self.view.as_mut() } }
    pub fn on_twin(&self, x: f32) -> bool { self.twin.is_some() && x >= self.w / 2.0 }
    pub fn sheet_of(&mut self, p: &Project, pdf: bool, l: usize) -> Option<Sheet> {
        if os::WEB { let name = super::paper::name(p, if pdf { "pdf" } else { "tex" }); let b = self.sheets.get(&(p.id.clone(), pdf, l))?; return Sheet::unpack(&mut self.fonts, name, pdf, b, self.view.is_some() && self.twin.is_some()) }
        let q = p.version(l)?;
        lang::within(l, || Sheet::new(&mut self.fonts, &q, pdf))
    }
    pub fn turn(&mut self) {
        let Some(p) = self.cur() else { return };
        self.up.remove("twin");
        self.twin = Some(Twin { lang: self.into, sheet: None, fault: String::new() });
        self.match_twin();
        if self.twin.as_ref().is_some_and(|t| t.sheet.is_none()) { self.send(Cmd::Tell(p.id.clone(), self.into)) }
    }
    pub fn match_twin(&mut self) {
        let (Some(p), Some(pdf), Some(l)) = (self.cur(), self.view.as_ref().map(|v| v.pdf), self.twin.as_ref().filter(|t| t.sheet.is_none()).map(|t| t.lang)) else { return };
        let have = if os::WEB { self.sheets.contains_key(&(p.id.clone(), pdf, l)) } else { p.version(l).is_some() };
        let s = if have { self.sheet_of(&p, pdf, l) } else { None };
        let fault = if have && s.is_none() { "CRASH".into() } else { p.turns.iter().find(|t| t.0 == l).map(|t| t.1.clone()).unwrap_or_default() };
        if let Some(t) = &mut self.twin { (t.sheet, t.fault) = (s, fault) }
    }
    pub fn translator(&mut self, u: &mut Ui, r: f32, y: f32) -> f32 {
        let from = u.pill(r, y, t(lang::TRANSLATE), true, Act::Turn);
        let l = u.c.lay(lang::NAMES[self.into], med(13), 120.0, 1);
        let q = rc(from - l.w - 44.0, y, l.w + 38.0, 28.0);
        u.c.fill(q, 14.0, u.th.off);
        if u.over(q) { u.c.fill(q, 14.0, u.th.hover) }
        u.c.draw(&l, q.x + 13.0, q.y + (28.0 - l.h) / 2.0, u.th.ink);
        u.c.icon("pick", 14.0, rc(q.r - 24.0, q.y, 16.0, 28.0), u.th.dim);
        u.zone(q, Act::Open("into"));
        self.from = R { x: q.r - 230.0, ..q };
        q.x
    }
    pub fn waiting(&self, u: &mut Ui, b: R, fault: &str) {
        let th = u.th;
        u.icon("x", rc(b.r - 42.0, b.y + 8.0, 32.0, 32.0), th.dim, Act::Drop);
        u.c.fill(rc(b.x, b.y + 48.0, b.w(), 1.0), 0.0, th.line);
        let (l, c) = if fault.is_empty() { (u.c.lay(t(lang::TRANSLATING), text(15), b.w() - 48.0, 1), th.dim) } else { (u.c.lay(&lang::error(fault), text(14), b.w() - 48.0, 6), th.red) };
        u.c.draw(&l, b.x + (b.w() - l.w) / 2.0, b.y + (b.h() - l.h) / 2.0, c);
    }
    pub fn tongues(&mut self, u: &mut Ui, all: R) {
        u.live = self.open == Some("into") && self.sure.is_none();
        let k = u.m.go("into", u.live as u8 as f32);
        let from = self.from;
        u.menu(all, from, k, &lang::NAMES, self.into, &mut self.roll, Act::Into);
        u.live = self.sure.is_none() && self.open.is_none();
    }
}
#[cfg(test)]
mod tests { use super::*;
    use crate::engine::{paper::A4, project::{Card, Text}};
    use super::super::{font::Fonts, sheet::tests::frame};
    fn neat(f: &mut Fonts, p: &Project, l: usize) -> usize {
        let q = p.version(l).unwrap();
        let s = lang::within(l, || Sheet::new(f, &q, true)).unwrap();
        let (pages, left, right, low, sizes, lost) = frame(&s);
        let name = format!("{} in {}: {left} {right} {low} {sizes:?} {lost}", p.id, lang::CODES[l]);
        assert!(left >= 40.0 && right <= A4.0 - 40.0 && low <= A4.1 - 30.0 && lost == 0, "{name}");
        assert!(sizes[0] >= 5.0 && sizes[sizes.len() - 1] <= 24.0, "{name}");
        pages
    }
    #[test] fn typesets_every_language_inside_the_page() {
        let _one = lang::tests::hold();
        let words = ["The distance between two neighbouring points is at most the length of the segment that joins them", "相邻两点之间的距离不超过连接它们的线段的长度，因此每一段都可以分别估计", "Расстояние между двумя соседними точками не превосходит длины соединяющего их отрезка", "Khoảng cách giữa hai điểm kề nhau không vượt quá độ dài của đoạn thẳng nối chúng"];
        let mut p = Project { id: "a".into(), title: "T".into(), stage: 6, goal: "goal".into(), graph: crate::engine::graph::tests::sample(), ..Default::default() };
        for (l, w) in words.iter().enumerate() {
            let long = format!("{w}: |f(x) − f(y)| ≤ L · |x − y| for ∑_{{i=1}}^{{n}} aᵢ² ≤ (a₁ + a₂ + ⋯ + aₙ)², {w}.\n\n").repeat(9);
            let card = |n: &str, t: &str| Card { name: n.into(), title: t.into(), text: long.clone() };
            let t = Text { title: format!("{w}, {w}"), subtitle: w.repeat(3), intro: long.clone(), cards: vec![card("goal", "")], proof: vec![card("a1", w), card("goal", "")] };
            if l == 0 { p.text = t } else { p.keep(l, t) }
        }
        let mut f = Fonts::default();
        for l in 0..4 { assert!(neat(&mut f, &p, l) > 1) }
    }
    #[test] #[ignore] fn typesets_saved_translations() {
        let mut f = Fonts::default();
        for p in Project::all().iter().filter(|p| super::super::paper::ready(p)) { for l in 0..4 { if p.version(l).is_some() { println!("{} {}: {} pages", p.id, lang::CODES[l], neat(&mut f, p, l)) } } }
    }
}
