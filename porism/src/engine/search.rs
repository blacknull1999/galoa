//! The search for auxiliary points.
//!
//! When the closure of a figure does not contain the goal, a proof may still exist that talks about
//! points nobody drew. An attempt adds a handful of constructions at once to the closed figure and
//! closes it again; points that turn out to be unnecessary are removed afterwards.
//!
//! An attempt that misses the goal may still prove something new about the points of the original
//! figure. The auxiliary points are gone, the fact stays: later attempts start from it. The final
//! proof contains the auxiliary points of every by-product it relies on.

use super::field::{mix, stream};
use super::figure::{Figure, USE_SQUARES};
use super::problem::{Call, Clause, Drawing, Fact, MAXP, Problem, Vec2};
use super::propose::{coincidences, phantom, propose, random_clause};
use super::sketch::{self, NEARBY};
use super::system::{NSYS, SQR, System};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::Instant;

/// Attempts between two updates of the base figure.
const BATCH: u64 = 64;
/// Attempts per episode, and per extension of a fruitful one.
const EPISODE: u64 = 512;
/// Extensions of one episode.
const STAY: u32 = 4;
pub const ROUNDS: usize = 200;

#[derive(Clone)]
pub struct Options {
    /// USE_SINES, USE_SQUARES
    pub rules: u8,
    /// auxiliary points per attempt
    pub points: usize,
    /// candidates compared for each point; 1 means uniform choice
    pub contest: usize,
    /// throw away what failed attempts prove about the original figure
    pub forget: bool,
    pub attempts: u64,
    /// 0 for no limit
    pub seconds: f64,
    /// asked now and then: true ends the search
    pub stop: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    pub threads: usize,
    pub seed: u64,
    /// what the first attempts add, such as "x = foot x a b c; y = ..."
    pub ideas: Vec<String>,
    /// the proof is to fit this picture; without one, any
    pub picture: Option<Vec<Vec2>>,
}

#[derive(Default)]
pub struct Outcome {
    /// a diagram was found
    pub drawn: bool,
    pub solved: bool,
    /// number of the attempt that succeeded, or attempts made
    pub attempts: u64,
    pub seconds: f64,
    /// the problem with the auxiliary points that are needed, and its diagram
    pub drawing: Drawing,
}

/// The frame of each system of a figure.
pub type Frames = [Vec<u16>; NSYS];
/// What a figure knows.
type Facts = [System; NSYS];

pub fn frames(f: &Figure) -> Frames {
    std::array::from_fn(|s| f.sys[s].frame())
}

fn systems(rules: u8) -> impl Iterator<Item = usize> {
    (0..NSYS).filter(move |&s| s != SQR || rules & USE_SQUARES != 0)
}

/// Independent facts about the points of `base` that `f` knows and `base` does not.
pub fn gain(base: &Figure, w: &Frames, f: &Facts) -> usize {
    systems(base.rules).map(|s| base.sys[s].gain(&w[s], &f[s])).sum()
}

/// The same, and adds these facts.
pub fn learn(base: &mut Figure, w: &Frames, f: &Facts) -> usize {
    systems(base.rules).map(|s| base.sys[s].learn(&w[s], &f[s])).sum()
}

/// A copy of f with the points and clauses of d beyond its own.
pub fn extend(f: &Figure, d: &Drawing) -> Figure {
    let mut g = Figure::new(f.rules, 0);
    extend_to(f, d, &mut g);
    g
}

/// The same, in the memory of a figure that is not needed any more.
pub fn extend_to(f: &Figure, d: &Drawing, g: &mut Figure) {
    let n = f.n;
    f.copy_to(d.p.npt(), g);
    if d.p.npt() > n {
        g.place(&d.pts[n..]);
        for k in d.p.owner[n] as usize..d.p.clauses.len() {
            d.p.facts(k).for_each(|h| g.given(&h));
        }
    }
}

pub fn closes(d: &Drawing, rules: u8) -> bool {
    let mut f = Figure::load(&d.p, &d.pts, rules, 1);
    f.close(d.p.goal.as_ref(), ROUNDS) && f.bad == 0
}

/// A figure, what is known about it, and the drawings that taught something.
struct Ground {
    from: Drawing,
    base: Figure,
    frame: Frames,
    kept: Vec<Drawing>,
}

impl Ground {
    fn new(from: Drawing, base: Figure) -> Ground {
        let frame = frames(&base);
        Ground { from, base, frame, kept: vec![] }
    }

    /// What the base would learn from d.
    fn worth(&self, d: &Drawing) -> usize {
        let mut f = extend(&self.base, d);
        f.close(None, ROUNDS);
        if f.bad > 0 { 0 } else { gain(&self.base, &self.frame, &f.sys) }
    }

    fn reopen(&mut self) {
        self.base.close(None, ROUNDS);
        self.frame = frames(&self.base);
    }

    /// Removes the points without which the drawing still teaches the base as much.
    fn trim(&self, d: &mut Drawing, worth: usize) {
        for k in (self.from.p.npt()..d.p.npt()).rev() {
            let mut e = d.clone();
            if e.remove(k) && self.worth(&e) >= worth {
                *d = e;
            }
        }
    }
}

/// Adds the points somebody else thought of, except those that cannot be read or drawn.
fn take_idea(d: &mut Drawing, text: &str, rng: &mut u64) {
    for one in text.split(';').filter(|s| !s.trim().is_empty()) {
        let (n, k) = (d.p.npt(), d.p.clauses.len());
        if d.p.append(one).is_ok() {
            d.pts.resize(d.p.npt(), Vec2::default());
            if (0..4).any(|_| sketch::clause(&d.p.clauses[k], &mut d.pts, rng)) {
                continue;
            }
        }
        d.p.truncate(n);
        d.pts.truncate(n);
    }
}

/// The figure of one attempt: the base and its auxiliary points.
fn setup(o: &Options, from: &Drawing, attempt: u64) -> Drawing {
    let mut rng = stream(o.seed, 0, attempt);
    let mut d = from.clone();
    if let Some(idea) = o.ideas.get(attempt as usize) {
        take_idea(&mut d, idea, &mut rng);
        return d;
    }
    // one attempt in eight rebuilds a point of the goal, first or last
    let ghost = if attempt % 8 != 7 || o.forget {
        None
    } else if mix(&mut rng) & 1 == 1 {
        Some(0)
    } else {
        Some(o.points.wrapping_sub(1))
    };
    for i in 0..o.points {
        if !(ghost == Some(i) && phantom(&mut d, &mut rng))
            && !propose(&mut d, &mut rng, o.contest, i > 0)
        {
            break;
        }
    }
    d
}

struct Clock<'a> {
    start: Instant,
    limit: f64,
    stop: Option<&'a (dyn Fn() -> bool + Send + Sync)>,
}

impl Clock<'_> {
    fn seconds(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
    fn over(&self) -> bool {
        self.limit > 0.0 && self.seconds() > self.limit || self.stop.is_some_and(|s| s())
    }
}

/// Runs the attempts first..last: the first that succeeded, or what the others know beyond the
/// base, in order.
fn run_batch(
    j: &Ground,
    o: &Options,
    clock: &Clock,
    first: u64,
    last: u64,
) -> Result<Vec<(u64, Facts)>, u64> {
    let (next, found) = (AtomicU64::new(first), AtomicU64::new(u64::MAX));
    let useful = Mutex::new(vec![]);
    let work = || {
        let mut f = Figure::new(o.rules, 0);
        loop {
            let i = next.fetch_add(1, SeqCst);
            if i >= last || i > found.load(SeqCst) || clock.over() {
                break;
            }
            let d = setup(o, &j.from, i);
            if d.p.npt() == j.from.p.npt() {
                continue;
            }
            extend_to(&j.base, &d, &mut f);
            if f.close(d.p.goal.as_ref(), ROUNDS) && f.bad == 0 {
                found.fetch_min(i, SeqCst);
            } else if !o.forget && f.bad == 0 && gain(&j.base, &j.frame, &f.sys) > 0 {
                useful.lock().unwrap_or_else(|e| e.into_inner()).push((i, std::mem::take(&mut f.sys)));
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 1..o.threads.clamp(1, 64) {
            s.spawn(work);
        }
        work();
    });
    match found.into_inner() {
        u64::MAX => {
            let mut all = useful.into_inner().unwrap_or_else(|e| e.into_inner());
            all.sort_by_key(|u| u.0);
            Ok(all)
        }
        hit => Err(hit),
    }
}

/// Teaches the base what the useful attempts of a batch found.
fn study(j: &mut Ground, o: &Options, useful: Vec<(u64, Facts)>) -> bool {
    let mut learned = false;
    for (i, f) in useful {
        let worth = gain(&j.base, &j.frame, &f);
        if worth > 0 {
            let mut d = setup(o, &j.from, i);
            j.trim(&mut d, worth);
            j.kept.push(d);
            learn(&mut j.base, &j.frame, &f);
            j.frame = frames(&j.base);
            learned = true;
        }
    }
    if learned {
        j.reopen();
    }
    learned
}

/// Arguments that can be exchanged: `on_line x a b` is `on_line x b a`. First and last position.
const SYMMETRIC: [(&str, usize, usize); 10] = [
    ("on_line", 1, 2),
    ("on_circum", 1, 3),
    ("on_bline", 1, 2),
    ("on_pline", 2, 3),
    ("on_tline", 2, 3),
    ("midpoint", 1, 2),
    ("foot", 2, 3),
    ("circle", 1, 3),
    ("reflect", 2, 3),
    ("incenter", 1, 3),
];

/// The call with point `i` called `j`, and exchangeable arguments in increasing order.
fn normal_call(q: &Call, i: u8, j: u8) -> Call {
    let mut r = *q;
    r.arg[..r.narg as usize].iter_mut().filter(|a| **a == i).for_each(|a| *a = j);
    if let Some(&(_, first, last)) = SYMMETRIC.iter().find(|s| s.0 == r.name()) {
        r.arg[first..=last].sort_unstable();
    }
    r
}

/// Whether clause c for point i and clause d for point j say the same, in any order.
fn same_construction(c: &Clause, d: &Clause, i: u8, j: u8) -> bool {
    let has = |q: Call| d.calls().iter().any(|r| q == normal_call(r, j, j));
    c.ncall == d.ncall && c.calls().iter().all(|q| has(normal_call(q, i, j)))
}

/// Adds the points of q beyond the first n to r, unless they are there; false if there is no room.
fn append_points(r: &mut Drawing, q: &Drawing, n: usize) -> bool {
    if q.p.npt() == n {
        return true;
    }
    let mut to: Vec<u8> = (0..q.p.npt() as u8).collect();
    for c in &q.p.clauses[q.p.owner[n] as usize..] {
        let (x, m) = (c.first as usize, r.p.npt());
        if m >= MAXP || r.p.clauses.len() >= MAXP {
            return false;
        }
        to[x] = m as u8;
        let mut c = c.clone();
        for p in &mut c.calls[..c.ncall as usize] {
            p.arg[..p.narg as usize].iter_mut().for_each(|a| *a = to[*a as usize]);
        }
        let same = (n..m).find(|&i| {
            r.pts[i].far(q.pts[x]) < 1e-8
                && same_construction(&r.p.clauses[r.p.owner[i] as usize], &c, i as u8, m as u8)
        });
        match same {
            Some(i) => to[x] = i as u8,
            None => r.push(q.pts[x], c),
        }
    }
    true
}

/// What some drawings have to achieve together: prove the goal, or teach the ground `worth` facts.
struct Task<'a> {
    from: &'a Drawing,
    /// what is known about the figure at the start
    start: &'a Figure,
    /// the drawing whose points stay in the figure: the others may teach something about them
    own: Option<usize>,
    teach: Option<(&'a Ground, usize)>,
}

impl Task<'_> {
    fn goal(&self) -> Option<&Fact> {
        self.from.p.goal.as_ref().filter(|_| self.teach.is_none())
    }

    /// Whether one drawing is enough.
    fn works(&self, d: &Drawing) -> bool {
        match self.teach {
            Some((ground, worth)) => ground.worth(d) >= worth,
            None => closes(d, self.start.rules),
        }
    }

    /// Learns from the drawings that are on, one after the other, as the search did.
    fn replay(&self, kept: &[Drawing], on: &[bool]) -> bool {
        let n = self.from.p.npt();
        let goal = self.goal();
        let mut b = self.from.clone();
        if let Some(own) = self.own.filter(|&i| on[i]) {
            append_points(&mut b, &kept[own], n);
        }
        let mut base = extend(self.start, &b);
        if base.close(goal, ROUNDS) && base.bad == 0 {
            return true;
        }
        let mut w = frames(&base);
        for (k, q) in kept.iter().enumerate() {
            if !on[k] || self.own == Some(k) {
                continue;
            }
            let mut d = b.clone();
            if !append_points(&mut d, q, n) || d.p.npt() == b.p.npt() {
                continue;
            }
            let mut f = extend(&base, &d);
            let done = f.close(goal, ROUNDS);
            if f.bad > 0 {
                continue;
            }
            if done {
                return true;
            }
            if learn(&mut base, &w, &f.sys) > 0 {
                if base.close(goal, ROUNDS) && base.bad == 0 {
                    return true;
                }
                w = frames(&base);
            }
        }
        self.teach.is_some_and(|(ground, worth)| {
            base.bad == 0 && gain(&ground.base, &ground.frame, &base.sys) >= worth
        })
    }

    /// Drops the drawings that are not needed, then the points that are not needed.
    fn sift(&self, all: &[Drawing]) -> Vec<Drawing> {
        let mut kept = all.to_vec();
        let mut on = vec![true; kept.len()];
        if !self.replay(&kept, &on) {
            return kept;
        }
        let mut size = kept.len().div_ceil(2);
        while size > 0 {
            let mut hi = kept.len();
            while hi > 0 {
                let lo = hi.saturating_sub(size);
                if on[lo..hi].contains(&true) {
                    let was = on.clone();
                    on[lo..hi].fill(false);
                    if !self.replay(&kept, &on) {
                        on = was;
                    }
                }
                hi = hi.saturating_sub(size);
            }
            size /= 2;
        }
        for k in (0..kept.len()).filter(|&k| on[k]) {
            for x in (self.from.p.npt()..kept[k].p.npt()).rev() {
                let full = kept[k].clone();
                if !kept[k].remove(x) || !self.replay(&kept, &on) {
                    kept[k] = full;
                }
            }
        }
        kept.into_iter().zip(on).filter_map(|(d, on)| on.then_some(d)).collect()
    }

    /// One drawing that achieves on its own what the kept ones achieve together.
    fn distil(&self, all: &[Drawing]) -> Option<Drawing> {
        let n = self.from.p.npt();
        let kept = self.sift(all);
        let mut on = vec![true; kept.len()];
        let mut out = None;
        // first with everything, then without drawing i
        for i in (0..=kept.len()).rev() {
            if i < kept.len() {
                on[i] = false;
            }
            let mut d = self.from.clone();
            let mut some = kept.iter().zip(&on).filter(|(_, on)| **on);
            if some.all(|(q, _)| append_points(&mut d, q, n)) && self.works(&d) {
                out = Some(d);
            } else if i < kept.len() {
                on[i] = true;
            }
        }
        let mut out = out?;
        for k in (n..out.p.npt()).rev() {
            let mut d = out.clone();
            if d.remove(k) && self.works(&d) {
                out = d;
            }
        }
        Some(out)
    }
}

// ---------- the points that open an episode ----------

struct Nominee {
    x: Vec2,
    score: i32,
    /// different constructions of the same point give different facts to start from
    defs: Vec<Clause>,
}

/// The most conspicuous points among a few thousand random constructions, in order. They are
/// examined only when an episode asks for one.
struct Ballot {
    from: Drawing,
    base: Figure,
    nominees: std::vec::IntoIter<Nominee>,
    ready: VecDeque<(Vec2, Clause)>,
}

impl Ballot {
    fn new(from: &Drawing, base: &Figure, mut rng: u64) -> Ballot {
        const TRIES: usize = 8192;
        const POINTS: usize = 256;
        const CELLS: usize = 1 << 16;
        let mut d = from.clone();
        let mut all: Vec<Nominee> = vec![];
        let mut cell = vec![u16::MAX; CELLS];
        for _ in 0..TRIES {
            let Some((c, x)) = random_clause(&mut d, &mut rng, false) else {
                continue;
            };
            let grid = |a: f64| (a * 1e6).round() as i64 as u64;
            let mut key = grid(x.x).wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(grid(x.y));
            let mut h = mix(&mut key) as usize % CELLS;
            while cell[h] != u16::MAX && all[cell[h] as usize].x.far(x) > 1e-6 {
                h = (h + 1) % CELLS;
            }
            if cell[h] == u16::MAX {
                cell[h] = all.len() as u16;
                all.push(Nominee { x, score: coincidences(&d.pts, x), defs: vec![] });
            }
            let defs = &mut all[cell[h] as usize].defs;
            if defs.len() < 8 {
                defs.push(c);
            }
        }
        all.sort_by(|a, b| {
            let place = a.x.x.total_cmp(&b.x.x).then(a.x.y.total_cmp(&b.x.y));
            b.score.cmp(&a.score).then(place)
        });
        all.truncate(POINTS);
        Ballot {
            from: from.clone(),
            base: base.copy(base.n),
            nominees: all.into_iter(),
            ready: VecDeque::new(),
        }
    }

    /// Two constructions of one point are both listed if each knows something the other does not.
    fn examine(&self, m: Nominee) -> impl Iterator<Item = (Vec2, Clause)> {
        let mut found: Vec<(Figure, Frames, Clause)> = vec![];
        for c in m.defs {
            let mut e = self.from.clone();
            e.push(m.x, c.clone());
            let mut f = extend(&self.base, &e);
            f.close(None, ROUNDS);
            if f.bad > 0 || found.iter().any(|(g, w, _)| gain(g, w, &f.sys) == 0) {
                continue;
            }
            let w = frames(&f);
            found.retain(|(g, ..)| gain(&f, &w, &g.sys) > 0);
            found.push((f, w, c));
        }
        found.into_iter().map(move |(_, _, c)| (m.x, c))
    }
}

impl Iterator for Ballot {
    type Item = (Vec2, Clause);
    fn next(&mut self) -> Option<(Vec2, Clause)> {
        while self.ready.is_empty() {
            let m = self.nominees.next()?;
            self.ready = self.examine(m).collect();
        }
        self.ready.pop_front()
    }
}

/// The figure as given, on a picture where the goal is true, before anything is derived.
fn first_figure(p: &Problem, o: &Options, drawn: &mut Drawing) -> Option<Figure> {
    let mut rng = o.seed;
    for tries in 0..10 {
        let near = o.picture.as_ref().filter(|_| tries < 3);
        if let Some(pts) = near.and_then(|at| sketch::near(p, at, NEARBY, &mut rng)) {
            if p.goal.as_ref().is_some_and(|g| !sketch::holds(g, &pts, 1e-7)) {
                return None; // not true there
            }
            drawn.pts = pts;
        } else {
            drawn.pts = sketch::problem(p, &mut rng, 5000, 20)?;
        }
        let f = Figure::load(p, &drawn.pts, o.rules, o.seed);
        if f.bad == 0 {
            return Some(f);
        }
    }
    None
}

/// Looks for a proof of the goal, possibly with auxiliary points. The answer depends on the seed but
/// not on the number of threads.
///
/// The search is a sequence of episodes. The first works on the figure as given. Each of the others
/// adds one conspicuous point for good and collects by-products about the enlarged figure; it lasts
/// as long as they keep coming. What it learns about the original figure outlives it.
pub fn solve(p: &Problem, o: &Options) -> Outcome {
    let clock = Clock { start: Instant::now(), limit: o.seconds, stop: o.stop.as_deref() };
    let mut from = Drawing { p: p.clone(), pts: vec![] };
    let mut r = Outcome::default();
    let (Some(goal), Some(mut base)) = (p.goal, first_figure(p, o, &mut from)) else {
        r.drawing = from;
        return r;
    };
    r.drawn = true;
    r.solved = base.close(Some(&goal), ROUNDS) && base.bad == 0;
    if r.solved || o.attempts == 0 {
        r.drawing = from;
        r.seconds = clock.seconds();
        return r;
    }

    let mut all = Ground::new(from, base);
    let mut list = None;
    let mut own = None; // the drawing with the last episode's own point
    let mut over = false;
    let mut episode = 0;
    while !r.solved && !over && r.attempts < o.attempts {
        let mut from = all.from.clone();
        if episode > 0 && p.npt() + 1 < MAXP {
            let list =
                list.get_or_insert_with(|| Ballot::new(&all.from, &all.base, stream(o.seed, 1, 0)));
            match list.next() {
                Some((x, c)) => from.push(x, c),
                None => {
                    propose(&mut from, &mut stream(o.seed, 2, episode), 8 * o.contest, false);
                }
            }
        }
        let mut base = extend(&all.base, &from);
        r.solved = base.close(Some(&goal), ROUNDS) && base.bad == 0;
        let mut j = Ground::new(from, base);
        let (mut left, mut quiet, mut stay) = (EPISODE, 0, 0);
        while !r.solved && !over && left > 0 {
            let last = (r.attempts + BATCH).min(o.attempts);
            let useful = match run_batch(&j, o, &clock, r.attempts, last) {
                Ok(useful) => useful,
                Err(hit) => {
                    r.attempts = hit + 1;
                    r.solved = true;
                    j.kept.push(setup(o, &j.from, hit));
                    break;
                }
            };
            r.attempts = last;
            left -= BATCH;
            if study(&mut j, o, useful) {
                quiet = 0;
                r.solved = j.base.knows(&goal) && j.base.bad == 0;
            } else {
                quiet += 1;
            }
            if left == 0 && stay < STAY && quiet < EPISODE / BATCH / 2 {
                stay += 1;
                left += EPISODE;
            }
            over = r.attempts >= o.attempts || clock.over();
        }
        let opened = episode > 0;
        if opened && (r.solved || !j.kept.is_empty()) {
            j.kept.insert(0, j.from.clone()); // the episode's own point comes first
        }
        if r.solved {
            own = opened.then_some(all.kept.len());
            all.kept.append(&mut j.kept);
        } else if !j.kept.is_empty() {
            let worth = gain(&all.base, &all.frame, &j.base.sys);
            let task = Task {
                from: &all.from,
                start: &all.base,
                own: opened.then_some(0),
                teach: Some((&all, worth)),
            };
            if let Some(d) = if worth > 0 { task.distil(&j.kept) } else { None } {
                all.kept.push(d);
                learn(&mut all.base, &all.frame, &j.base.sys);
                all.reopen();
                r.solved = all.base.knows(&goal);
            }
        }
        episode += 1;
    }
    r.drawing = all.from.clone();
    if r.solved && !all.kept.is_empty() {
        let mut start = Figure::load(p, &all.from.pts, o.rules, o.seed);
        start.close(None, ROUNDS);
        let task = Task { from: &all.from, start: &start, own, teach: None };
        match task.distil(&all.kept) {
            Some(d) => r.drawing = d,
            None => r.solved = false,
        }
    }
    r.seconds = clock.seconds();
    r
}
