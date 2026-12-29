use super::{canvas::*, font::Fonts, geom::*, kit::*, lang::{self, t}, map::Plan, sheet::Sheet, twin::Twin, rich::{self, Rich}};
use crate::{engine::{ai::{Link, Tweak, Pick, MOST, TOOL_NAMES}, log::{self, Row}, ear, files, graph::short, json::V, project::{Project, STAGES}, live::{State, Step}, say, setup, store::Secret, Cmd, Event}, os::{self, Edit, Instant}, NAME};
use std::{collections::HashMap, hash::{DefaultHasher, Hash, Hasher}, rc::Rc, sync::{mpsc::{Receiver, Sender}, Arc}};

const W: f32 = 960.0;
const H: f32 = 760.0;
pub const M: f32 = 18.0;
pub const P: f32 = 16.0;
pub const SIDE: f32 = 212.0;
pub const TOP: f32 = 48.0;

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Field { Problem, Key, Base, Steer }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Show { Near, Path, Below, Above }
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Web, Link,
    Nothing, Grip, Small, Big, Quit, Gear, Back, Dark, Online, Polish, Open(&'static str), Lang(usize), Update, Ask, Uninstall, Cancel, Send,
    Type(Field), Agent(usize), Tool(usize), More, Less, Voice(usize), Live, Who(usize), Call, HangUp, Repair, Slim, Model(usize), Attach, Unpin(usize), Mic, Lean, New, Pick(String), Tab(usize), Reply(String), Go(String), Halt(String), Step(String, usize), Menu(String), Task(usize), Delete, View(bool), Export(bool), Grab(bool), Into(usize), Turn, Drop, Wide, Shut, Text, Copy, Clear,
    Decl(usize), Jump(usize), Hyp(String), Pan, Shade(usize), Dead, Show(Show),
}
#[derive(Clone, Copy, PartialEq)] pub enum Sure { Uninstall, Delete }

pub struct App {
    pub s: f32,
    pub edit: Edit, pub place: Option<R>, pub mouse: (f32, f32), pub quit: bool,
    pub fonts: Fonts, moves: Moves, zones: Vec<(R, Act)>, pub w: f32, pub h: f32, big: bool, last: Option<Instant>, focus: Option<Act>,
    dark: bool, settings: bool, pub sure: Option<Sure>, fresh: bool,
    pub open: Option<&'static str>, pub roll: f32,
    tx: Sender<Cmd>, rx: Receiver<Event>, cfg: V,
    pub field: Field, draft: String, agents: Vec<Pick>, who: usize, pub rows: Vec<Row>, have: bool, loading: Option<u32>, fault: String,
    slim: bool, links: [Link; 3], models: Vec<Vec<String>>, pins: Vec<String>, pub said: String, pub saving: bool,
    voice: Option<usize>, pull: Option<u32>, on_air: bool, before: String, wrote: String,
    talk: bool, fill: Option<u32>, reader: usize, pub live: Option<State>,
    web: bool, online: bool, polish: bool, link: String,
    pub sheets: HashMap<(String, bool, usize), Vec<u8>>,
    pub view: Option<Sheet>, pub twin: Option<Twin>, pub into: usize, pub held: bool,
    pub list: Vec<Arc<Project>>, sel: Option<String>, fresh_one: bool, gone: Vec<String>, pub task: Option<String>, pub from: R, ended: HashMap<String, Instant>, order: Vec<String>, halves: HashMap<String, String>,
    pub tab: usize, pub pick: Option<usize>, pub shade: usize, pub dead: bool, pub show: Show,
    pub at: Option<(f32, f32, f32)>,
    pub areas: Vec<(R, &'static str)>, pub up: HashMap<&'static str, f32>, pub long: HashMap<&'static str, f32>,
    pub marks: Vec<(usize, f32)>,
    laid: HashMap<u64, Rc<(Rich, Vec<f32>)>>, pub plans: HashMap<u64, Rc<Plan>>,
}
fn fit(a: &Pick) -> bool { a.key || a.base.is_empty() }
impl App {
    pub fn new(cfg: V, dark: bool, tx: Sender<Cmd>, rx: Receiver<Event>) -> App {
        lang::ask(0);
        let (big, slim) = (cfg.b("big"), cfg.b("slim"));
        let order = cfg.get("order").list().iter().map(|x| x.str().to_string()).collect();
        App { s: 0.0, edit: Edit::new(), place: None, mouse: (-1.0, -1.0), quit: false, fonts: Fonts::default(), moves: Moves::default(), zones: vec![], w: W, h: H, big, last: None, focus: None, dark, settings: false, sure: None, fresh: false, open: None, roll: 0.0, tx, rx, cfg,
            field: Field::Problem, draft: String::new(), agents: vec![Pick::default()], who: usize::MAX, rows: vec![], have: true, loading: None, fault: String::new(), slim, links: [Link::Ready; 3], models: vec![], pins: vec![], said: String::new(), saving: false, voice: None, pull: None, on_air: false, before: String::new(), wrote: String::new(), talk: false, fill: None, reader: 0, live: None, web: false, online: false, polish: false, link: String::new(), sheets: HashMap::new(), view: None, twin: None, into: 0, held: false, list: vec![], sel: None, fresh_one: false, gone: vec![], task: None, from: R::default(), ended: HashMap::new(), order, halves: HashMap::new(), tab: 0, pick: None, shade: 0, dead: false, show: Show::Near, at: None, areas: vec![], up: HashMap::new(), long: HashMap::new(), marks: vec![], laid: HashMap::new(), plans: HashMap::new() }
    }
    pub fn size(&mut self, s: f32, room: (f32, f32)) -> (f32, f32) {
        if self.s != s { self.s = s; self.edit.font(s) }
        let (w, h) = (room.0.max(760.0), room.1.max(480.0));
        (self.w, self.h) = if self.big { (w, h) } else { (W.min(w), H.min(h)) };
        (self.w + M * 2.0, self.h + M * 2.0)
    }
    pub fn paint(&mut self, px: &mut [u32], w: i32, h: i32) -> Option<u32> {
        let (mut fonts, mut moves) = (std::mem::take(&mut self.fonts), std::mem::take(&mut self.moves));
        let now = Instant::now();
        moves.dt = self.last.map_or(0.016, |l| (now - l).as_secs_f32().min(0.05));
        moves.busy = false;
        let th = theme_of(&mut moves, self.dark);
        let mut u = Ui { c: Canvas::new(px, w, h, self.s, &mut fonts), m: &mut moves, th, zones: std::mem::take(&mut self.zones), mouse: (self.mouse.0 - M, self.mouse.1 - M), live: false };
        u.zones.clear();
        self.areas.clear();
        self.place = None;
        if self.laid.len() > 900 { self.laid.clear() }
        if self.plans.len() > 60 { self.plans.clear() }
        let free = self.sure.is_none() && self.open.is_none() && self.view.is_none();
        let sheet = u.m.go("sheet", self.sure.is_some() as u8 as f32);
        let all = rc(0.0, 0.0, self.w, self.h);
        u.c.at = (M, M);
        u.c.clip(all);
        u.live = free;
        u.c.fill(all, 0.0, th.bg);
        if !self.slim { self.side(&mut u) }
        let left = if self.slim { 0.0 } else { SIDE };
        let r = rc(left, 0.0, self.w - left, self.h);
        u.zone(rc(r.x, 0.0, r.w(), TOP), Act::Grip);
        if self.settings { self.options(&mut u, r) } else if let Some(p) = self.cur() { self.project(&mut u, r, &p) } else { self.home(&mut u, r) }
        u.live = self.open == Some("task");
        let k = u.m.go("task", u.live as u8 as f32);
        u.menu(all, self.from, k, &lang::TASK.map(t)[..if os::WEB { 2 } else { 3 }], usize::MAX, &mut 0.0, Act::Task);
        u.live = free;
        u.live = free;
        u.icon("panel", rc(if self.slim { 10.0 } else { SIDE - 40.0 }, 8.0, 32.0, 32.0), th.dim, Act::Slim);
        u.live = self.sure.is_none() && self.open.is_none();
        self.sheet(&mut u);
        if !os::WEB { for (i, (n, a)) in [("minus", Act::Small), ("big", Act::Big), ("x", Act::Quit)].into_iter().enumerate() { u.icon(n, rc(self.w - 112.0 + i as f32 * 34.0, 8.0, 32.0, 32.0), th.dim, a) } }
        u.live = self.sure.is_some();
        let (ask, yes, a) = match self.sure { Some(Sure::Delete) => (lang::with(lang::SURE_DELETE, &self.list.iter().find(|p| self.task.as_ref() == Some(&p.id)).map(|p| crate::engine::paper::flat(&p.title)).unwrap_or_default()), t(lang::DELETE), Act::Delete), _ => (lang::with(lang::SURE, NAME), t(lang::UNINSTALL), Act::Uninstall) };
        u.sheet(all, sheet, &ask, yes, a);
        if let Some(r) = self.focus.as_ref().and_then(|f| u.zones.iter().rev().find(|z| z.1 == *f)).map(|z| z.0) { u.c.at = (0.0, 0.0); u.c.frame(r.pad(1.0), 10.0, 2.0, th.accent) }
        u.c.at = (0.0, 0.0);
        u.c.unclip([0, 0, w, h]);
        u.c.finish(rc(M, M, self.w, self.h), if self.big { 0.0 } else { 14.0 }, M, 0x5a00_0000);
        self.zones = u.zones;
        let busy = moves.busy;
        self.last = busy.then_some(now);
        if !free { self.place = None }
        self.edit.tone(th.card, th.ink);
        (self.fonts, self.moves) = (fonts, moves);
        busy.then_some(10)
    }

    pub fn cur(&self) -> Option<Arc<Project>> { let id = self.sel.as_ref()?; self.list.iter().find(|p| p.id == *id).cloned() }
    pub fn roll(&mut self, r: R, name: &'static str, long: f32) -> f32 {
        let most = (long - r.h()).max(0.0);
        self.areas.push((r, name));
        self.long.insert(name, most);
        let v = self.up.entry(name).or_insert(0.0);
        *v = v.clamp(0.0, most);
        *v
    }
    pub fn bar(&self, u: &mut Ui, r: R, name: &'static str, back: bool) {
        let (most, v) = (self.long.get(name).copied().unwrap_or(0.0), self.up.get(name).copied().unwrap_or(0.0));
        if most < 1.0 { return }
        let n = (r.h() * r.h() / (r.h() + most)).max(28.0);
        let k = if back { 1.0 - v / most } else { v / most };
        u.c.slide(rc(r.r - 6.0, r.y + (r.h() - n) * k, 4.0, n), 2.0, fade(u.th.dim, 0.35));
    }
    fn kept(&mut self, key: impl Hash, make: impl FnOnce() -> (Rich, Vec<f32>)) -> Rc<(Rich, Vec<f32>)> { let mut h = DefaultHasher::new(); key.hash(&mut h); self.laid.entry(h.finish()).or_insert_with(|| Rc::new(make())).clone() }
    pub fn prose(&mut self, u: &mut Ui, s: &str, face: usize, size: f32, w: f32) -> Rc<(Rich, Vec<f32>)> { self.numbered(u, s, face, size, w, &mut 0) }
    pub fn numbered(&mut self, u: &mut Ui, s: &str, face: usize, size: f32, w: f32, eq: &mut usize) -> Rc<(Rich, Vec<f32>)> { let (f, from) = (&mut *u.c.fonts, *eq); let l = self.kept((s, face, size.to_bits(), w.to_bits(), from), || (rich::text(f, s, face, size, w, from), vec![])); *eq = l.0.eq; l }
    pub fn code(&mut self, u: &mut Ui, p: &Project, s: &str, size: f32, w: f32, hyps: &[String]) -> Rc<(Rich, Vec<f32>)> {
        let f = &mut *u.c.fonts;
        self.kept((s, p.graph.nodes.len(), size.to_bits(), w.to_bits(), hyps), || rich::code(f, s, size, w, &|n| hyps.iter().any(|h| h == n) || p.graph.nodes.iter().any(|d| d.name == n || short(&d.name) == n)))
    }

    pub fn typing(&mut self, u: &Ui, f: Field, r: R) { if u.live && self.field == f { self.place = Some(rc(r.x + M, r.y + M, r.w(), r.h())) } }
    pub fn lead(&self) -> f32 { if self.slim { 36.0 } else { 0.0 } }
    fn side(&mut self, u: &mut Ui) {
        let th = u.th;
        u.c.fill(rc(0.0, 0.0, SIDE, self.h), 0.0, th.side);
        u.c.fill(rc(SIDE - 1.0, 0.0, 1.0, self.h), 0.0, th.line);
        u.zone(rc(0.0, 0.0, SIDE, TOP), Act::Grip);
        u.c.line(NAME, serif(20), rc(P, 0.0, SIDE - P - 44.0, TOP), 0.0, th.ink);
        let hot = |u: &mut Ui, r: R, on: bool, a: Act| { if on || u.over(r) { u.c.fill(r, 9.0, th.hover) } u.zone(r, a) };
        let r = rc(8.0, TOP, SIDE - 16.0, 36.0);
        hot(u, r, self.sel.is_none() && !self.settings, Act::New);
        u.c.icon("plus", 16.0, rc(16.0, r.y, 20.0, 36.0), th.accent);
        u.c.line(t(lang::NEW), text(14), rc(44.0, r.y, SIDE - 60.0, 36.0), 0.0, th.ink);
        let g = rc(8.0, self.h - 46.0, SIDE - 16.0, 36.0);
        hot(u, g, self.settings, Act::Gear);
        u.c.icon("gear", 16.0, rc(16.0, g.y, 20.0, 36.0), th.dim);
        u.c.line(t(lang::SETTINGS), text(14), rc(44.0, g.y, SIDE - 60.0, 36.0), 0.0, th.ink);
        let v = rc(0.0, TOP + 44.0, SIDE, g.y - TOP - 52.0);
        let up = self.roll(v, "side", self.list.len() as f32 * 50.0);
        let old = u.c.clip(v);
        for (i, p) in self.list.clone().iter().enumerate() {
            let r = rc(8.0, v.y + i as f32 * 50.0 - up, SIDE - 16.0, 48.0);
            if r.b < v.y || r.y > v.b { continue }
            let on = self.sel.as_ref() == Some(&p.id) && !self.settings;
            let seen = R { y: r.y.max(v.y), b: r.b.min(v.b), ..r };
            if on || u.over(seen) { u.c.fill(r, 9.0, th.hover) }
            u.zone(seen, Act::Pick(p.id.clone()));
            let more = on || u.over(seen);
            u.c.line(&crate::engine::paper::flat(&p.title), text(14), rc(r.x + 10.0, r.y + 5.0, r.w() - if more { 40.0 } else { 20.0 }, 20.0), 0.0, th.ink);
            let (c, s) = self.status(p, u);
            u.c.fill(rc(r.x + 10.0, r.y + 31.0, 7.0, 7.0), 3.5, c);
            u.c.line(&s, text(12), rc(r.x + 23.0, r.y + 25.0, r.w() - if more { 53.0 } else { 33.0 }, 19.0), 0.0, th.dim);
            if more { u.icon("dots", rc(r.r - 30.0, r.y + 11.0, 26.0, 26.0), th.dim, Act::Menu(p.id.clone())) }
        }
        u.c.unclip(old);
        self.bar(u, v, "side", false);
    }
    pub fn status(&self, p: &Project, u: &Ui) -> (u32, String) {
        let th = u.th;
        if !p.settled { return (if p.talking { th.accent } else { th.dim }, t(lang::TABS[0]).into()) }
        let step = t(lang::STAGES[p.stage.min(5)]);
        if p.running { (th.accent, format!("{step}…")) } else if !p.error.is_empty() { (th.red, lang::error(&p.error).lines().next().unwrap_or("").into()) } else if p.solved() && p.stage > 1 { (th.on, t(lang::PROVEN).into()) } else if p.stage >= 6 { (th.amber, t(lang::OPEN).into()) } else { (th.dim, step.into()) }
    }
    fn home(&mut self, u: &mut Ui, r: R) {
        let th = u.th;
        let w = (r.w() - 80.0).min(680.0);
        let (x, line) = (r.x + (r.w() - w) / 2.0, self.edit.height(1, 1) / self.s);
        let tall = line * 9.0 + 74.0;
        let y = ((self.h - tall) * 0.42).max(TOP + 70.0);
        u.c.line(t(lang::ASK), serif(32), rc(x, y - 66.0, w, 48.0), 0.5, th.ink);
        let b = rc(x, y, w, tall);
        u.c.fill(b, 14.0, th.card);
        u.c.frame(b, 14.0, 1.0, th.line);
        self.typing(u, Field::Problem, rc(b.x + 16.0, b.y + 14.0, w - 32.0, line * 9.0));
        let q = rc(b.r - 44.0, b.b - 44.0, 32.0, 32.0);
        self.helpers(u, b.x + 10.0, q);
        let l = u.c.lay("Model", med(13), 200.0, 1);
        let pill = rc(q.x - 42.0 - l.w - 34.0, q.y + 2.0, l.w + 34.0, 28.0);
        if self.names(0).len() > 0 {
            u.c.fill(pill, 14.0, th.off);
            if u.over(pill) || self.open == Some("model") { u.c.fill(pill, 14.0, th.hover) }
            u.c.draw(&l, pill.x + 12.0, pill.y + (28.0 - l.h) / 2.0, th.ink);
            u.c.icon("down", 13.0, rc(pill.r - 21.0, pill.y, 14.0, 28.0), th.dim);
            u.zone(pill, Act::Open("model"));
        }
        self.extras(u, rc(b.x + 48.0, b.b - 42.0, pill.x - b.x - 56.0, 28.0));
        self.fire(u, q);
        let mut y = b.b + 14.0;
        for (need, s) in [(!self.ready(), t(lang::ADD_KEY).to_string()), (!self.have, self.lean_name(t(lang::GET_LEAN)))] {
            if !need { continue }
            let q = rc(x, y, w, 46.0);
            u.card(q);
            u.c.frame(q, 14.0, 1.0, th.line);
            u.row(q, &s, 0.0, th.accent, Act::Gear);
            u.c.icon("right", 16.0, rc(q.r - 36.0, q.y, 20.0, 46.0), th.dim);
            y += 54.0;
        }
        u.live = self.open == Some("model") && self.sure.is_none();
        let k = u.m.go("model", u.live as u8 as f32);
        if k > 0.0 {
            u.zone(rc(0.0, 0.0, self.w, self.h), Act::Cancel);
            let (names, sel) = (self.names(0), self.chosen(0));
            let names: Vec<&str> = names.iter().map(|m| m.as_str()).collect();
            u.menu(rc(0.0, pill.y, self.w, self.h - pill.y), rc(b.x, pill.y, pill.r - b.x, 32.0), k, &names, sel, &mut self.roll, Act::Model);
        }
    }
    pub fn helpers(&mut self, u: &mut Ui, x: f32, send: R) {
        let th = u.th;
        u.icon("clip", rc(x, send.y, 32.0, 32.0), th.dim, Act::Attach);
        if os::WEB { return }
        let q = rc(send.x - 36.0, send.y, 32.0, 32.0);
        if self.on_air { u.c.fill(q, 16.0, fade(th.red, 0.15)) }
        u.icon("mic", q, if self.on_air { th.red } else if self.pull.is_some() { th.accent } else { th.dim }, Act::Mic);
    }
    pub fn fire(&mut self, u: &mut Ui, q: R) {
        let th = u.th;
        let up = u.m.go("level", self.live.as_ref().map_or(0.0, |l| l.level as f32 / 10.0));
        if up > 0.01 { u.c.fill(q.pad(-9.0 * up), 16.0 + 9.0 * up, fade(th.accent, 0.25)) }
        let empty = self.edit.text().trim().is_empty() && self.pins.is_empty();
        let (n, a) = if self.live.is_some() { ("stop", Act::HangUp) } else if self.talk && self.fill.is_none() && empty && !self.on_air { ("audio", Act::Call) } else { ("up", Act::Send) };
        u.c.fill(q, 16.0, th.accent);
        u.c.icon(n, 18.0, q, th.on_ink);
        u.zone(q, a);
    }
    pub fn extras(&mut self, u: &mut Ui, r: R) -> bool {
        let th = u.th;
        let (mut x, n) = (r.x, self.pins.len());
        for (i, f) in self.pins.iter().enumerate() {
            let l = u.c.lay(files::name(f), text(13), 150.0, 1);
            let q = rc(x, r.y, l.w + 38.0, r.h());
            if q.r > r.r - 40.0 { x += u.c.line(&format!("+{}", n - i), text(13), rc(x, r.y, 40.0, r.h()), 0.0, th.dim) + 10.0; break }
            u.c.fill(q, 14.0, th.off);
            if u.over(q) { u.c.fill(q, 14.0, th.hover) }
            u.c.draw(&l, q.x + 12.0, q.y + (r.h() - l.h) / 2.0, th.ink);
            u.c.icon("x", 12.0, rc(q.r - 24.0, q.y, 16.0, r.h()), th.dim);
            u.zone(q, Act::Unpin(i));
            x = q.r + 6.0;
        }
        let (s, c) = if !self.said.is_empty() { (lang::error(&self.said), th.red) } else if let Some(l) = &self.live { (t([lang::OPENING, lang::LISTENING, lang::THINKING, lang::SPEAKING][l.step as usize]).into(), th.accent) } else if self.on_air { (t(lang::LISTENING).into(), th.red) } else if let Some(n) = self.pull { (format!("{} · {n}%", t(lang::VOICE)), th.dim) } else { (String::new(), 0) };
        if !s.is_empty() && r.r - x > 40.0 { u.c.line(&s, text(13), rc(x + 4.0, r.y, r.r - x - 4.0, r.h()), 0.0, c); }
        n > 0 || !s.is_empty()
    }
    fn lean_name(&self, s: &str) -> String { match self.loading { Some(n) => format!("{s} · {n}%"), None if !self.have => format!("{s} · {}", setup::SIZE), None => s.into() } }
    fn simple(&mut self, u: &mut Ui, r: R) {
        let th = u.th;
        let w = (r.w() - 80.0).min(560.0);
        let x = r.x + (r.w() - w) / 2.0;
        u.icon("left", rc(r.x + 10.0 + self.lead(), 8.0, 32.0, 32.0), th.accent, Act::Back);
        u.c.line(t(lang::SETTINGS), med(17), rc(r.x + 130.0, 0.0, r.w() - 260.0, TOP), 0.5, th.ink);
        let (a, b) = (rc(x, TOP + 16.0, w, 50.0), rc(x, TOP + 66.0, w, 50.0));
        u.card(R { b: b.b, ..a });
        u.toggle(a, t(lang::DARK), "switch", self.dark, Act::Dark);
        u.rule(a);
        u.choice(b, t(lang::LANGUAGE), lang::NAMES[lang::now()], Act::Open("lang"));
        u.live = self.open == Some("lang") && self.sure.is_none();
        let k = u.m.go("lang", u.live as u8 as f32);
        const HAVE: [usize; 3] = [0, 2, 3];
        u.menu(rc(0.0, 0.0, self.w, self.h), b, k, &HAVE.map(|i| lang::NAMES[i]), HAVE.iter().position(|i| *i == lang::now()).unwrap_or(0), &mut self.roll, |i| Act::Lang(HAVE[i]));
    }
    fn options(&mut self, u: &mut Ui, r: R) {
        if os::WEB { return self.simple(u, r) }
        let th = u.th;
        let w = (r.w() - 80.0).min(560.0);
        let x = r.x + (r.w() - w) / 2.0;
        let view = rc(r.x, TOP, r.w(), r.h() - TOP);
        let n = self.agents.len();
        let who = self.who;
        let fix = self.agents.get(who).and_then(|a| self.trouble(a));
        let more = if who < n { 4 + fix.is_some() as usize + (n > 1) as usize } else { 0 };
        let rows = n + more + (n < MOST) as usize;
        let more_voice = self.talk as usize;
        let long = 16.0 + 50.0 * (rows + more_voice) as f32 + 14.0 + 164.0 + 114.0 + 64.0 + 64.0 + if self.web { 50.0 } else { 0.0 } + if self.fresh { 64.0 } else { 0.0 } + 64.0 + if self.fault.is_empty() { 0.0 } else { 70.0 };
        let up = self.roll(view, "options", long);
        let old = u.c.clip(view);
        let top = TOP + 16.0 - up;
        let line = self.edit.height(1, 1) / self.s;
        let at = |k: usize| rc(x, top + 50.0 * k as f32, w, 50.0);
        u.card(rc(x, top, w, 50.0 * rows as f32));
        let mut k = 0;
        for i in 0..n {
            let a = self.agents[i].clone();
            let (q, on) = (at(k), i == who);
            if u.over(q) { u.c.fill(q, 14.0, th.hover) }
            u.c.line(&lang::with(lang::AGENT, &(i + 1).to_string()), med(15), rc(q.x + 16.0, q.y, w * 0.4, 50.0), 0.0, th.ink);
            let bad = self.trouble(&a).is_some() || !fit(&a);
            if !on { let s = if a.model.is_empty() { TOOL_NAMES[a.cli].to_string() } else { format!("{} · {}", TOOL_NAMES[a.cli], a.model) }; let l = u.c.line(&s, text(15), rc(q.x + w * 0.36, q.y, w * 0.64 - 40.0, 50.0), 1.0, th.dim); if bad { u.c.fill(rc(q.r - 40.0 - l - 15.0, q.y + 21.5, 7.0, 7.0), 3.5, th.red) } }
            u.c.icon(if on { "down" } else { "right" }, 15.0, rc(q.r - 34.0, q.y, 20.0, 50.0), th.dim);
            u.zone(q, Act::Agent(i));
            k += 1;
            if on {
                let sub = |k: usize| R { x: x + 18.0, ..at(k) };
                u.c.fill(rc(x + 16.0, at(k).y, 2.0, 50.0 * more as f32 - 8.0), 1.0, fade(th.accent, 0.5));
                u.choice(sub(k), t(lang::AI), TOOL_NAMES[a.cli], Act::Open("cli"));
                u.choice(sub(k + 1), t(lang::MODEL), if a.model.is_empty() { t(lang::USUAL) } else { &a.model }, Act::Open("brain"));
                let own = a.key || !a.base.is_empty();
                for (j, f, name, now) in [(2, Field::Key, lang::KEY, if a.key { "••••••••" } else if own { "—" } else { t(lang::LOCAL) }), (3, Field::Base, lang::BASE, if !a.base.is_empty() { &a.base } else if own { t(lang::USUAL) } else { t(lang::LOCAL) })] {
                    let q = sub(k + j);
                    if self.field == f {
                        u.c.line(t(name), text(15), rc(q.x + 16.0, q.y, w * 0.4, 50.0), 0.0, th.ink);
                        let e = rc(q.x + w * 0.32, q.y + (50.0 - line) / 2.0, q.w() - w * 0.32 - 58.0, line);
                        if e.y > TOP && e.b < self.h { self.typing(u, f, e) }
                        let wipe = f == Field::Key && a.key && self.edit.text().trim().is_empty();
                        u.icon(if wipe { "trash" } else { "check" }, rc(q.r - 44.0, q.y + 9.0, 32.0, 32.0), if wipe { th.red } else { th.accent }, Act::Send);
                    } else { u.choice(q, t(name), now, Act::Type(f)) }
                }
                let mut j = k + 4;
                if let Some(l) = fix { u.row(sub(j), &format!("{} {}", t(if l == Link::Out { lang::LOGIN } else { lang::INSTALL }), TOOL_NAMES[a.cli]), 0.0, th.accent, Act::Repair); j += 1 }
                if n > 1 { u.row(sub(j), t(lang::LESS), 0.0, th.red, Act::Less) }
                k += more;
            }
            if k < rows { u.rule(at(k - 1)) }
        }
        if n < MOST { u.row(at(k), t(lang::MORE), 0.0, th.accent, Act::More); }
        let y = top + 50.0 * rows as f32 + 14.0;
        let row = |i: usize| rc(x, y + 50.0 * i as f32 + if i > 2 + more_voice { 14.0 } else { 0.0 }, w, 50.0);
        u.card(rc(x, y, w, 150.0 + 50.0 * more_voice as f32));
        let s = self.lean_name("Lean 4 + Mathlib");
        u.toggle(row(0), &s, "lean", self.have || self.loading.is_some(), if self.have { Act::Nothing } else { Act::Lean });
        u.rule(row(0));
        let now = self.voice.map_or(t(lang::OFF), |i| ear::TONGUES[i].0);
        u.choice(row(1), t(lang::VOICE), &match self.pull { Some(n) => format!("{now} · {n}%"), None => now.into() }, Act::Open("voice"));
        u.rule(row(1));
        u.toggle(row(2), &match self.fill { Some(n) => format!("{} · {n}%", t(lang::LIVE)), None if self.talk => t(lang::LIVE).into(), None => format!("{} · {}", t(lang::LIVE), say::SIZE) }, "live", self.talk, Act::Live);
        let readers: Vec<String> = say::names().iter().map(|(n, k)| format!("{n} · {}", lang::reader(k))).collect();
        if self.talk { u.rule(row(2)); u.choice(row(3), t(lang::READER), readers.get(self.reader).map_or("", |s| s), Act::Open("reader")) }
        let k = 3 + more_voice;
        u.card(rc(x, row(k).y, w, 100.0));
        u.toggle(row(k), t(lang::DARK), "switch", self.dark, Act::Dark);
        u.rule(row(k));
        let tongue = row(k + 1);
        u.choice(tongue, t(lang::LANGUAGE), lang::NAMES[lang::now()], Act::Open("lang"));
        let q = rc(x, tongue.b + 14.0, w, 50.0);
        u.card(q);
        u.toggle(q, t(lang::ONLINE), "online", self.online, Act::Online);
        let q = rc(x, q.b + 14.0, w, 50.0);
        u.card(q);
        u.toggle(q, t(lang::POLISH), "polish", self.polish, Act::Polish);
        let mut y = q.b + 14.0;
        let q = rc(x, y, w, 50.0);
        u.card(R { b: q.b + if self.web { 50.0 } else { 0.0 }, ..q });
        u.toggle(q, t(lang::WEB), "web", self.web, Act::Web);
        if self.web {
            u.rule(q);
            let l = R { y: q.b, b: q.b + 50.0, ..q };
            let host = self.link.split('/').nth(2).unwrap_or("…");
            let n = u.c.line(host, text(13), rc(l.x + w * 0.35, l.y, w * 0.65 - 16.0, 50.0), 1.0, th.dim);
            if self.link.is_empty() { u.c.line(t(lang::LINK), text(15), rc(l.x + 16.0, l.y, w - n - 40.0, 50.0), 0.0, th.dim); } else { u.row(l, t(lang::LINK), 0.0, th.accent, Act::Link) }
            y += 50.0;
        }
        y += 64.0;
        if self.fresh { let q = rc(x, y, w, 50.0); u.card(q); u.row(q, t(lang::UPDATE), 0.5, th.accent, Act::Update); y += 64.0 }
        let q = rc(x, y, w, 50.0);
        u.card(q);
        u.row(q, t(lang::UNINSTALL), 0.5, th.red, Act::Ask);
        if !self.fault.is_empty() { let l = u.c.lay(&lang::error(&self.fault), text(13), w - 32.0, 4); u.c.draw(&l, x + 16.0, q.b + 12.0, th.red) }
        u.c.unclip(old);
        self.bar(u, view, "options", false);
        u.zone(rc(r.x, 0.0, r.w(), TOP), Act::Grip);
        u.icon("left", rc(r.x + 10.0 + self.lead(), 8.0, 32.0, 32.0), th.accent, Act::Back);
        u.c.line(t(lang::SETTINGS), med(17), rc(r.x + 130.0, 0.0, r.w() - 260.0, TOP), 0.5, th.ink);
        let all = rc(0.0, 0.0, self.w, self.h);
        let first = at(who.min(n - 1) + 1);
        let (names, sel) = (self.names(who), self.chosen(who));
        let names: Vec<&str> = names.iter().map(|m| m.as_str()).collect();
        let says: Vec<&str> = [t(lang::OFF)].into_iter().chain(ear::TONGUES.iter().map(|t| t.0)).collect();
        let readers: Vec<&str> = readers.iter().map(|s| s.as_str()).collect();
        let tool = self.agents.get(who).map_or(0, |a| a.cli);
        for (key, from, items, sel, a) in [("cli", first, &TOOL_NAMES[..], tool, Act::Tool as fn(usize) -> Act), ("brain", rc(first.x, first.b, w, 50.0), &names[..], sel, Act::Model), ("lang", tongue, &lang::NAMES[..], lang::now(), Act::Lang), ("voice", row(1), &says[..], self.voice.map_or(0, |i| i + 1), Act::Voice), ("reader", row(3), &readers[..], self.reader, Act::Who)] {
            u.live = self.open == Some(key) && self.sure.is_none();
            let k = u.m.go(key, u.live as u8 as f32);
            u.menu(all, from, k, items, sel, &mut self.roll, a);
        }
    }

    pub fn hit(&self) -> Act { self.zones.iter().rev().find(|z| z.0.has(self.mouse)).map_or(Act::Nothing, |z| z.1.clone()) }
    pub fn hot(&self) -> Act { match self.hit() { a @ (Act::Decl(_) | Act::Hyp(_)) => a, Act::Jump(i) => Act::Decl(i), _ => self.pick.map_or(Act::Nothing, Act::Decl) } }
    fn type_in(&mut self, f: Field) {
        if self.field == f { return }
        self.hush();
        if self.field == Field::Problem { self.draft = self.edit.text() }
        self.field = f;
        lang::ask(f as usize);
        let base = self.agents.get(self.who).map(|a| a.base.clone()).unwrap_or_default();
        self.edit.set(match f { Field::Problem => &self.draft, Field::Base => &base, _ => "" });
    }
    fn settle_edit(&mut self) { if matches!(self.field, Field::Key | Field::Base) { self.edit.set(""); self.type_in(Field::Steer) } }
    fn ready(&self) -> bool { self.agents.iter().any(fit) }
    fn trouble(&self, a: &Pick) -> Option<Link> { match self.links[a.cli] { Link::Ready => None, Link::Out if a.key => None, l => Some(l) } }
    fn names(&self, i: usize) -> Vec<String> { self.models.get(i).cloned().unwrap_or_default() }
    fn chosen(&self, i: usize) -> usize { self.names(i).iter().position(|m| self.agents.get(i).is_some_and(|a| a.model == *m)).unwrap_or(usize::MAX) }
    fn settle(&mut self) {
        let f = if self.settings { if matches!(self.field, Field::Key | Field::Base) { return } match self.agents.iter().position(|a| !fit(a)) { Some(i) if !self.ready() => { self.who = i; Field::Key } _ => Field::Steer } } else if self.sel.is_some() { Field::Steer } else { Field::Problem };
        self.type_in(f);
    }
    fn look_at(&mut self, id: Option<String>) {
        let (moved, end) = (self.sel != id, self.list.iter().any(|p| Some(&p.id) == id.as_ref() && p.stage >= STAGES));
        if let (true, Field::Steer, Some(s)) = (moved, self.field, &self.sel) { self.halves.insert(s.clone(), self.edit.text()); }
        if moved { self.pins.clear(); self.said.clear(); self.hush() } (self.sel, self.settings, self.pick, self.at, self.show, self.tab) = (id, false, None, None, Show::Near, end as usize);
        self.up.retain(|k, _| *k == "side");
        self.settle();
        if let (true, Field::Steer) = (moved, self.field) { let s = self.sel.as_ref().and_then(|s| self.halves.remove(s)).unwrap_or_default(); self.edit.set(&s) }
    }
    pub fn act(&mut self, a: Act) {
        match a {
            Act::Gear => { self.hush(); self.settings = true; self.settle() }
            Act::Back => { self.settings = false; self.settle() }
            Act::Dark => { self.dark ^= true; self.keep() }
            Act::Big => { self.big ^= true; self.at = None; self.keep() }
            Act::Open(m) => (self.open, self.roll) = (Some(m), 0.0),
            Act::Lang(i) => { self.open = None; lang::set(i); self.edit.redraw(); self.keep() }
            Act::Agent(i) => { self.settle_edit(); self.who = if self.who == i { usize::MAX } else { i } }
            Act::Tool(k) => { self.open = None; if self.agents.get(self.who).is_some_and(|a| a.cli != k) { self.send(Cmd::Agent(self.who, Tweak::Cli(k))) } }
            Act::Model(k) => { let i = if self.settings { self.who } else { 0 }; self.open = None; if let (Some(m), Some(a)) = (self.models.get(i).and_then(|l| l.get(k)).cloned(), self.agents.get_mut(i)) { a.model = m.clone(); self.send(Cmd::Agent(i, Tweak::Model(m))) } }
            Act::More => { self.who = self.agents.len(); self.send(Cmd::Agent(0, Tweak::More)) }
            Act::Less => { self.open = None; self.settle_edit(); self.send(Cmd::Agent(self.who, Tweak::Less)); self.who = usize::MAX }
            Act::Repair => { self.fault.clear(); if let Some(a) = self.agents.get(self.who) { self.send(Cmd::Repair(a.cli)) } }
            Act::Slim => { self.slim = !self.slim; self.edit.redraw(); self.keep() }
            Act::Voice(i) => { (self.open, self.voice, self.on_air) = (None, i.checked_sub(1), false); self.said.clear(); self.send(Cmd::Voice(self.voice)) }
            Act::Live => { self.fault.clear(); self.hush(); self.talk ^= true; self.fill = None; self.send(Cmd::Speech(self.talk)) }
            Act::Who(i) => { (self.open, self.reader) = (None, i); self.hush(); self.send(Cmd::Who(i)) }
            Act::Call if !self.ready() => self.act(Act::Gear),
            Act::Call => { self.said.clear(); self.hush(); self.wrote.clear(); self.live = Some(State { step: Step::Open, level: 0, text: String::new() }); self.fresh_one = self.sel.is_none(); self.send(Cmd::Call(self.sel.clone(), lang::now())) }
            Act::HangUp => self.hush(),
            Act::Attach => { self.said.clear(); self.send(Cmd::Attach) }
            Act::Unpin(i) => if i < self.pins.len() { self.pins.remove(i); },
            Act::Mic if self.live.is_some() => self.send(Cmd::Hush),
            Act::Mic if self.voice.is_none() => { self.act(Act::Gear); self.act(Act::Open("voice")) }
            Act::Mic => { self.said.clear(); if self.on_air || self.pull.is_some() { self.hush() } else { self.before = self.edit.text(); self.wrote = self.before.clone(); self.send(Cmd::Mic(true)) } }
            Act::Online => { self.online ^= true; self.send(Cmd::Online(self.online)) }
            Act::Polish => { self.polish ^= true; self.send(Cmd::Polish(self.polish)) }
            Act::Web => { self.fault.clear(); self.web ^= true; self.link.clear(); self.send(Cmd::Web(self.web)) }
            Act::Link => os::copy(&self.link),
            Act::Lean => { self.fault.clear(); let on = self.loading.is_none(); self.loading = on.then_some(0); self.send(Cmd::Lean(on)) }
            Act::Type(f) => { self.type_in(f); self.edit.focus() }
            Act::Ask => self.sure = Some(Sure::Uninstall),
            Act::Cancel => (self.sure, self.open) = (None, None),
            Act::Update => self.send(Cmd::Install),
            Act::Uninstall => { self.sure = None; self.send(Cmd::Uninstall) }
            Act::Delete => { self.sure = None; if let Some(id) = self.task.take() { self.list.retain(|p| p.id != id); self.gone.push(id.clone()); self.send(Cmd::Delete(id.clone())); if self.sel.as_ref() == Some(&id) { self.look_at(None) } } }
            Act::Quit => self.quit = true,
            Act::New => self.look_at(None),
            Act::Pick(id) => self.look_at(Some(id)),
            Act::Tab(i) => { self.tab = i; for k in ["log", "chat", "rows"] { self.up.remove(k); } }
            Act::Reply(s) => if let Some(id) = self.sel.clone() { self.send(Cmd::Say(id, s, vec![])); self.up.remove("chat"); }
            Act::Go(id) => if self.ready() { self.send(Cmd::Go(id)) } else { self.act(Act::Gear) },
            Act::Halt(id) => self.send(Cmd::Halt(id)),
            Act::Step(id, i) => { if self.sel.as_ref() != Some(&id) { self.look_at(Some(id)) } let geometry = self.cur().is_some_and(|p| !p.geo.is_empty()); self.act(Act::Tab(if geometry { [1, 3, 3, 3, 3, 1] } else { [4, 3, 2, 2, 4, 1] }[i.min(5)])) }
            Act::Menu(id) => {
                let l: Vec<R> = self.zones.iter().filter(|z| matches!(&z.1, Act::Menu(i) if *i == id)).map(|z| z.0).collect();
                if let Some(r) = l.iter().find(|r| r.has(self.mouse)).or(l.first()) { self.from = R { x: r.r - 200.0, ..*r } }
                self.task = Some(id); self.act(Act::Open("task"))
            }
            Act::Task(2) => (self.open, self.sure) = (None, Some(Sure::Delete)),
            Act::Task(i) => { self.open = None; self.shift(i == 0) }
            Act::View(pdf) => if let Some(p) = self.cur() {
                self.said.clear(); self.up.remove("sheet");
                (self.twin, self.held) = (None, false);
                self.into = if lang::now() != p.tongue { lang::now() } else { [3, 0][(p.tongue == 3) as usize] };
                self.view = self.sheet_of(&p, pdf, p.tongue);
                if self.view.is_none() { self.said = "CRASH".into() }
            }
            Act::Export(twin) => if let Some((n, b)) = self.page(twin).map(|s| (s.name.clone(), s.bytes.clone())) { self.said.clear(); self.saving = true; self.send(Cmd::Export(n, b)) },
            Act::Grab(twin) => { self.held = twin; self.short('c'); }
            Act::Into(i) => (self.open, self.into) = (None, i),
            Act::Turn => self.turn(),
            Act::Drop => (self.twin, self.held) = (None, false),
            Act::Copy => if self.tab == 5 { os::copy(&self.rows.iter().map(|r| format!("{} {} {}\n", r.clock(), r.who, r.text)).collect::<String>()) } else if let Some(p) = self.cur() { os::copy(&p.code) },
            Act::Clear => self.pick = None,
            Act::Decl(i) => { self.pick = if self.pick == Some(i) { None } else { Some(i) }; self.up.remove("info"); self.show = Show::Near }
            Act::Jump(i) => { self.pick = Some(i); self.up.remove("info"); if let Some(m) = self.marks.iter().find(|m| m.0 == i) { self.up.insert("read", m.1); } }
            Act::Shade(i) => self.shade = i,
            Act::Dead => { self.dead ^= true; self.at = None }
            Act::Show(s) => self.show = if self.show == s { Show::Near } else { s },
            Act::Send => self.enter(),
            Act::Shut => { (self.view, self.twin) = (None, None); self.said.clear() }
            Act::Wide => if let Some(s) = &mut self.view { s.big ^= true },
            Act::Text => { let p = (self.mouse.0 - M, self.mouse.1 - M); self.held = self.on_twin(p.0); if let Some(s) = self.leaf() { s.press(p) } }
            Act::Nothing | Act::Grip | Act::Small | Act::Hyp(_) | Act::Pan => {}
        }
    }
    pub fn printed(&self, p: &Project) -> bool { super::paper::ready(p) && (!os::WEB || [true, false].iter().all(|k| self.sheets.contains_key(&(p.id.clone(), *k, p.tongue)))) }
    pub fn tasks(&self) -> Vec<Arc<Project>> {
        let fresh = |id: &str| self.ended.get(id).is_some_and(|t| t.elapsed().as_secs() < 30 * 60);
        self.list.iter().filter(|p| p.running || fresh(&p.id) || self.sel.as_ref() == Some(&p.id) && p.settled && p.stage < STAGES).cloned().collect()
    }
    fn shift(&mut self, up: bool) {
        let Some(a) = self.list.iter().position(|p| self.task.as_ref() == Some(&p.id)) else { return };
        let Some(b) = (if up { a.checked_sub(1) } else { Some(a + 1) }).filter(|b| *b < self.list.len()) else { return };
        self.list.swap(a, b); self.order = self.list.iter().map(|p| p.id.clone()).collect(); self.keep()
    }
    fn hush(&mut self) {
        if self.live.take().is_some() { self.send(Cmd::HangUp); self.fresh_one = false; if self.edit.text() == self.wrote { self.edit.set("") } self.wrote.clear() }
        if self.on_air || self.pull.is_some() { self.send(Cmd::Mic(false)) } (self.on_air, self.pull) = (false, None);
    }
    fn enter(&mut self) {
        self.hush();
        self.said.clear();
        let s = self.edit.text().trim().to_string();
        match self.field {
            Field::Key => { if !s.is_empty() || self.agents.get(self.who).is_some_and(|a| a.key) { self.send(Cmd::Key(self.who, Secret::new(s))) } self.edit.set(""); self.type_in(Field::Steer) }
            Field::Base => { self.send(Cmd::Agent(self.who, Tweak::Base(s))); self.edit.set(""); self.type_in(Field::Steer) }
            Field::Steer if !self.settings && !self.ready() => { self.settings = true; self.settle() }
            Field::Steer => if let (false, Some(id), false) = (s.is_empty() && self.pins.is_empty(), self.sel.clone(), self.settings) { let l = std::mem::take(&mut self.pins); self.send(Cmd::Say(id, s, l)); self.edit.set(""); self.up.remove("chat"); if self.tab == 3 && !self.cur().is_some_and(|p| p.running) { self.tab = 0 } },
            Field::Problem if s.is_empty() && self.pins.is_empty() => {}
            Field::Problem if !self.ready() => { self.settings = true; self.settle() }
            Field::Problem => { self.fresh_one = true; self.draft.clear(); self.edit.set(""); let l = std::mem::take(&mut self.pins); self.send(Cmd::New(s, lang::now(), l)) }
        }
    }
    pub fn send(&self, c: Cmd) { let _ = self.tx.send(c); }
    pub fn escape(&mut self) {
        self.focus = None;
        if self.sure.take().is_some() || self.open.take().is_some() || self.twin.take().is_some() || self.view.take().is_some() || self.pick.take().is_some() { return }
        if self.settings { if matches!(self.field, Field::Key | Field::Base) { self.edit.set(""); self.type_in(Field::Steer) } else { self.act(Act::Back) } }
    }
    pub fn tab(&mut self, back: bool) -> bool {
        let mut l: Vec<&Act> = vec![];
        for (_, a) in &self.zones { if !matches!(a, Act::Nothing | Act::Grip | Act::Pan | Act::Text | Act::Hyp(_)) && !l.contains(&a) { l.push(a) } }
        let l = if self.sure.is_some() || self.open.is_some() { &l[l.iter().position(|a| **a == Act::Cancel).map_or(0, |i| i + 1)..] } else { &l[..] };
        let at = self.focus.as_ref().and_then(|f| l.iter().position(|a| *a == f));
        let next = match (at, back) { (None, false) => Some(0), (None, true) => l.len().checked_sub(1), (Some(i), false) => Some(i + 1), (Some(i), true) => i.checked_sub(1) };
        self.focus = next.and_then(|i| l.get(i)).map(|a| (*a).clone());
        if self.focus.is_none() && self.place.is_none() { self.focus = l.first().map(|a| (*a).clone()) }
        self.focus.is_none()
    }
    pub fn press(&mut self) -> Act { self.focus.clone().unwrap_or(Act::Nothing) }
    pub fn calm(&mut self) { self.focus = None }
    pub fn pan(&mut self, x: f32, y: f32) { let p = (self.mouse.0 - M, self.mouse.1 - M); if self.view.is_some() { if let Some(s) = self.leaf() { s.drag(p) } } else if let Some(a) = &mut self.at { a.0 += x; a.1 += y } }
    pub fn wheel(&mut self, d: f32) {
        if self.open.is_some() { self.roll -= d; return }
        let p = (self.mouse.0 - M, self.mouse.1 - M);
        match self.areas.iter().rev().find(|a| a.0.has(p)).copied() {
            Some((r, "map")) => if let Some(a) = &mut self.at { let k = (a.2 * (d * 0.0025).exp()).clamp(0.15, 2.5) / a.2; let q = (p.0 - r.x, p.1 - r.y); *a = (q.0 - (q.0 - a.0) * k, q.1 - (q.1 - a.1) * k, a.2 * k) },
            Some((_, n)) => { let most = self.long.get(n).copied().unwrap_or(0.0); let v = self.up.entry(n).or_insert(0.0); *v = (*v + if matches!(n, "log" | "chat" | "rows") { d } else { -d }).clamp(0.0, most) }
            None => {}
        }
    }
    pub fn drain(&mut self) {
        while let Ok(e) = self.rx.try_recv() { match e {
            Event::Web(on, link) => { if !link.is_empty() { self.fault.clear() } (self.web, self.link) = (on, link) }
            Event::Sheet(id, pdf, lang, b) => { self.sheets.insert((id, pdf, lang), b); }
            Event::Updated => self.fresh = true,
            Event::Saved => self.saving = false,
            Event::Quit => self.quit = true,
            Event::Failed(e) => self.fault = e,
            Event::Online(on) => self.online = on,
            Event::Polish(on) => self.polish = on,
            Event::Ai(l) => { if !l.is_empty() { self.agents = l } self.fault.clear() }
            Event::Models(l) => self.models = l,
            Event::Log(l) => { self.rows.extend(l); let n = self.rows.len().saturating_sub(log::KEEP); self.rows.drain(..n); }
            Event::Cli(l) => self.links = l,
            Event::Picked(l) => { for f in l { if self.pins.len() < 8 && !self.pins.contains(&f) { self.pins.push(f) } } }
            Event::Note(e) => { self.fresh_one = false; self.said = e.clone(); if self.settings { self.fault = e } }
            Event::Mic { tongue, loading, on } => (self.voice, self.pull, self.on_air) = (tongue, loading, on),
            Event::Heard(s) => self.heard(&s),
            Event::Speech { on, loading, who } => (self.talk, self.fill, self.reader) = (on, loading, who),
            Event::Live(s) => self.called(s),
            Event::Lean { have, loading } => (self.have, self.loading) = (have, loading),
            Event::Project(p) => self.take(p),
            Event::Gone(id) => { self.list.retain(|p| p.id != id); if self.sel.as_ref() == Some(&id) { self.look_at(None) } }
        } }
        self.match_twin();
    }
    fn heard(&mut self, s: &str) {
        if !self.on_air || !matches!(self.field, Field::Problem | Field::Steer) { return }
        if self.edit.text() != self.wrote { return self.hush() }
        self.wrote = if self.before.trim().is_empty() { s.into() } else { format!("{} {s}", self.before.trim_end()) };
        self.edit.set(&self.wrote);
    }
    fn called(&mut self, s: Option<State>) {
        if self.live.is_none() { return }
        let Some(s) = s else { self.hush(); return };
        if self.edit.text() != self.wrote { self.hush(); return }
        if s.text != self.wrote { self.wrote = s.text.clone(); self.edit.set(&s.text) }
        self.live = Some(s);
    }
    pub fn take(&mut self, p: Arc<Project>) {
        if self.gone.contains(&p.id) { return }
        if let Some(q) = self.list.iter_mut().find(|q| q.id == p.id) {
            if self.sel.as_ref() == Some(&p.id) && q.graph != p.graph { self.pick = self.pick.and_then(|i| p.graph.find(&q.graph.nodes.get(i)?.name)); self.at = None }
            if self.sel.as_ref() == Some(&p.id) && q.geo.len() != p.geo.len() { self.pick = None }
            if self.sel.as_ref() == Some(&p.id) && self.tab == 3 && q.stage < STAGES && p.stage >= STAGES { self.tab = 1 }
            if p.stage < STAGES { self.sheets.retain(|k, _| k.0 != p.id || k.2 == p.tongue) }
            if p.running { self.ended.remove(&p.id); } else if q.running { self.ended.insert(p.id.clone(), Instant::now()); }
            *q = p;
            return;
        }
        let id = p.id.clone();
        self.list.insert(0, p);
        let order = &self.order;
        self.list.sort_by_key(|p| order.iter().position(|o| *o == p.id).map_or(0, |i| i + 1));
        if std::mem::take(&mut self.fresh_one) { let l = self.live.take(); if l.is_some() { self.edit.set(""); self.wrote.clear() } self.look_at(Some(id)); self.live = l }
    }
    fn keep(&self) { self.send(Cmd::Save(self.config())) }
    pub fn config(&self) -> V { let mut v = self.cfg.clone(); v.set("dark", self.dark).set("big", self.big).set("slim", self.slim).set("lang", lang::CODES[lang::now()]).set("order", self.order.iter().map(V::from).collect::<Vec<_>>()); v }
    pub fn spot(&self) -> Option<(i32, i32)> { let a = self.cfg.get("at").list(); Some((a.first()?.num()? as i32, a.get(1)?.num()? as i32)) }
    pub fn stay(&mut self, p: (i32, i32)) { self.cfg.set("at", vec![V::from(p.0), V::from(p.1)]); }
}

#[cfg(test)]
#[path = "../../tests/fixtures/app.rs"] mod tests;
