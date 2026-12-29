use super::{canvas::*, geom::*, lang, rich::Rich, theme::{self, Theme}, app::Act};
use std::collections::HashMap;

#[derive(Default)] pub struct Moves { now: HashMap<&'static str, f32>, pub dt: f32, pub busy: bool }
impl Moves {
    pub fn go(&mut self, key: &'static str, to: f32) -> f32 {
        let v = self.now.entry(key).or_insert(to);
        *v += (to - *v) * (1.0 - (-self.dt * 18.0).exp());
        if (to - *v).abs() < 0.003 { *v = to } else { self.busy = true }
        *v
    }
}
pub struct Ui<'a> {
    pub c: Canvas<'a>, pub m: &'a mut Moves, pub th: Theme,
    pub zones: Vec<(R, Act)>, pub mouse: (f32, f32),
    pub live: bool,
}
impl Ui<'_> {
    pub fn over(&self, r: R) -> bool { self.live && r.has(self.mouse) }
    pub fn zone(&mut self, r: R, a: Act) { if self.live { let (x, y) = self.c.at; self.zones.push((rc(r.x + x, r.y + y, r.w(), r.h()), a)) } }
    pub fn icon(&mut self, name: &'static str, r: R, c: u32, a: Act) { if self.over(r) { let h = self.th.hover; self.c.fill(r, r.h() / 2.0, h) } self.c.icon(name, 18.0, r, c); self.zone(r, a) }
    pub fn card(&mut self, r: R) { let c = self.th.card; self.c.fill(r, 14.0, c) }
    pub fn row(&mut self, r: R, s: &str, side: f32, c: u32, a: Act) { if self.over(r) { let h = self.th.hover; self.c.fill(r, 14.0, h) } self.c.line(s, text(15), rc(r.x + 16.0, r.y, r.w() - 32.0, r.h()), side, c); self.zone(r, a) }
    pub fn pill(&mut self, r: f32, y: f32, s: &str, full: bool, a: Act) -> f32 {
        let (th, l) = (self.th, self.c.lay(s, med(13), 300.0, 1));
        let q = rc(r - l.w - 26.0, y, l.w + 26.0, 28.0);
        self.c.fill(q, 14.0, if full { th.accent } else { th.off });
        if self.over(q) { self.c.fill(q, 14.0, th.hover) }
        self.c.draw(&l, q.x + 13.0, q.y + (28.0 - l.h) / 2.0, if full { th.on_ink } else { th.ink });
        self.zone(q, a);
        q.x
    }
    pub fn rich(&mut self, l: &Rich, x: f32, y: f32, ink: u32, view: R, look: &dyn Fn(&str) -> (u32, Act, bool)) {
        let all: Vec<(u32, Act, bool)> = l.links.iter().map(|n| look(n)).collect();
        for (r, k) in &l.spots {
            let q = rc(r.x + x, r.y + y, r.w(), r.h());
            if q.b < view.y || q.y > view.b { continue }
            let (c, a, hot) = &all[*k as usize - 1];
            if *hot { self.c.fill(R { x: q.x - 2.0, y: q.y + 2.0, r: q.r + 2.0, b: q.b - 2.0 }, 4.0, fade(*c, 0.2)) }
            if *a == Act::Nothing { continue }
            self.c.fill(rc(q.x, q.y + q.h() * 0.82, q.w(), 1.0), 0.0, fade(*c, 0.35));
            self.zone(R { y: q.y.max(view.y), b: q.b.min(view.b), ..q }, a.clone());
        }
        for b in &l.bits {
            let py = y + b.y;
            if py < view.y - 4.0 || py - b.size > view.b { continue }
            let c = if b.link > 0 { all[b.link as usize - 1].0 } else if b.dim { self.th.dim } else { ink };
            self.c.bit(b.face, b.id, b.size, x + b.x, py, c);
        }
    }
    pub fn rule(&mut self, r: R) { let c = self.th.line; self.c.fill(rc(r.x + 16.0, r.b - 0.5, r.w() - 16.0, 1.0), 0.0, c) }
    pub fn toggle(&mut self, r: R, s: &str, key: &'static str, on: bool, a: Act) {
        let (t, th) = (self.m.go(key, on as u8 as f32), self.th);
        self.c.line(s, text(15), rc(r.x + 16.0, r.y, r.w() - 95.0, r.h()), 0.0, th.ink);
        let q = rc(r.r - 67.0, r.y + (r.h() - 31.0) / 2.0, 51.0, 31.0);
        self.c.fill(q, 15.5, blend(th.off, th.on, t));
        let k = rc(q.x + 2.0 + 20.0 * t, q.y + 2.0, 27.0, 27.0);
        self.c.shadow(rc(k.x, k.y + 1.5, 27.0, 27.0), 13.5, 4.0, 0x3000_0000);
        self.c.slide(k, 13.5, th.white);
        self.zone(r, a);
    }
    pub fn choice(&mut self, r: R, s: &str, now: &str, a: Act) {
        let th = self.th;
        if self.over(r) { self.c.fill(r, 14.0, th.hover) }
        let w = self.c.line(now, text(15), rc(r.x + r.w() * 0.5, r.y, r.w() * 0.5 - 38.0, r.h()), 1.0, th.dim);
        self.c.line(s, text(15), rc(r.x + 16.0, r.y, r.w() - 64.0 - w, r.h()), 0.0, th.ink);
        self.c.icon("pick", 16.0, rc(r.r - 34.0, r.y, 20.0, r.h()), th.dim);
        self.zone(r, a);
    }
    pub fn menu(&mut self, all: R, from: R, t: f32, items: &[&str], sel: usize, up: &mut f32, act: fn(usize) -> Act) {
        if t <= 0.0 { return }
        let (th, n) = (self.th, 42.0);
        self.zone(all, Act::Cancel);
        let long = n * items.len() as f32;
        let (below, above) = (all.b - from.b - 8.0, from.y - all.y - 8.0);
        let down = below >= long.min(above);
        let h = long.min(if down { below } else { above });
        *up = up.clamp(0.0, long - h);
        let w = items.iter().map(|s| self.c.lay(s, text(15), 999.0, 1).w).fold(120.0, f32::max).min(from.w() - 60.0) + 60.0;
        let r = rc(from.r - w, if down { from.b - 4.0 } else { from.y + 4.0 - h * t }, w, h * t);
        self.c.shadow(rc(r.x, r.y + 4.0, r.w(), r.h()), 14.0, 22.0, fade(0x3800_0000, t));
        self.c.fill(r, 14.0, th.pop);
        let old = self.c.clip(r);
        for (i, s) in items.iter().enumerate() {
            let q = rc(r.x, r.y + n * i as f32 - *up, w, n);
            if q.b <= r.y || q.y >= r.b { continue }
            let seen = rc(q.x, q.y.max(r.y), w, q.b.min(r.b) - q.y.max(r.y));
            if self.over(seen) { self.c.fill(q.pad(4.0), 10.0, th.hover) }
            self.c.line(s, text(15), rc(q.x + 16.0, q.y, w - 54.0, n), 0.0, fade(th.ink, t));
            if i == sel { self.c.icon("check", 16.0, rc(q.r - 34.0, q.y, 20.0, n), fade(th.accent, t)) }
            self.zone(seen, act(i));
        }
        self.c.unclip(old);
    }
    pub fn sheet(&mut self, all: R, t: f32, ask: &str, yes: &str, a: Act) {
        if t <= 0.0 { return }
        let th = self.th;
        self.c.slide(all, 0.0, fade(0xff00_0000, 0.4 * t));
        self.zone(all, Act::Cancel);
        let w = (all.w() - 32.0).min(388.0);
        let l = self.c.lay(ask, text(13), w - 40.0, 4);
        let (top, x) = (l.h + 30.0, all.x + (all.w() - w) / 2.0);
        let y = all.b - (top + 52.0 + 8.0 + 52.0 + 16.0) * t;
        self.card(rc(x, y, w, top + 52.0));
        self.zone(rc(x, y, w, top + 60.0), Act::Nothing);
        self.c.draw(&l, x + (w - l.w) / 2.0, y + 15.0, th.dim);
        self.c.fill(rc(x, y + top, w, 1.0), 0.0, th.line);
        self.row(rc(x, y + top, w, 52.0), yes, 0.5, th.red, a);
        let q = rc(x, y + top + 60.0, w, 52.0);
        self.card(q);
        self.row(q, lang::t(lang::CANCEL), 0.5, th.accent, Act::Cancel);
    }
}
pub fn theme_of(m: &mut Moves, dark: bool) -> Theme { theme::at(m.go("dark", dark as u8 as f32)) }
