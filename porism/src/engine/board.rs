//! A figure under a hand: its free points are put somewhere, and the others follow.
//!
//! `sketch::near` moves a figure in small steps and takes the nearest solution each time. Here the
//! picture depends only on where the free points are, not on the way that led there: a point on a
//! curve keeps its place on it, and where two curves meet twice, a point remains the solution that
//! it was. So a figure that is pulled apart and put back is the same figure.

use super::problem::{Call, Clause, Problem, Vec2};
use super::sketch::{self, Curves, Locus, NOWHERE, Places, own_shape, polar, v2};
use crate::defs::Sketch;

#[derive(Clone, Copy, PartialEq)]
enum Habit {
    /// nothing holds its points
    Free,
    /// on a curve: at the same place of it
    Along,
    /// one of up to two solutions, by number
    Place(usize),
    /// the solution that is not an older point
    Apart(usize),
    /// the one that is
    Together(usize),
    /// the construction puts all its points at once, in one of a few ways, by seed
    Direct(u64),
    /// the points move until the facts hold
    Shape,
}
use Habit::*;

/// What a hand can change.
#[derive(Clone)]
struct Pose {
    /// Free and Shape: where the points are
    at: Vec<Vec2>,
    /// Along: a length on a line, an angle on a circle
    along: Vec<f64>,
}

pub struct Board {
    pub p: Problem,
    now: Pose,
    how: Vec<Habit>,
}

/// On the line ab a place is a fraction of ab, so that a third of the way remains one. On other
/// lines it is a length.
fn unit(q: &Call, u: Vec2) -> f64 {
    if q.sketch() == Sketch::Line { 1.0 } else { 1.0 / u.norm() }
}

fn place_of(q: &Call, l: &Locus, p: Vec2) -> f64 {
    match *l {
        Locus::Circle(o, _) => (p - o).arg(),
        Locus::Line(o, u) => (p - o).dot(u) / u.dot(u) / unit(q, u),
        Locus::Ray(o, u) => ((p - o).dot(u) / u.dot(u) / unit(q, u)).max(0.0),
        Locus::One(_) | Locus::Two(..) => 0.0,
    }
}

fn at_place(q: &Call, l: &Locus, t: f64) -> Vec2 {
    match *l {
        Locus::Circle(o, r) => o + polar(t) * r,
        Locus::Line(o, u) | Locus::Ray(o, u) => o + u * (t * unit(q, u)),
        Locus::One(a) | Locus::Two(a, _) => a,
    }
}

/// What a clause leaves open.
enum Found {
    Curve(Locus),
    Places(Places),
    /// the points have been put
    Put,
    Nothing,
}

fn solve(c: &Clause, pts: &mut [Vec2], seed: u64) -> Found {
    let scale = sketch::size(&pts[..c.first as usize]);
    match sketch::curves(c, pts, scale, &mut { seed }) {
        None => Found::Nothing,
        Some(Curves::Put) => Found::Put,
        Some(Curves::Loci(l, 1)) if l[0].places().is_none() => Found::Curve(l[0]),
        Some(Curves::Loci(l, n)) => Found::Places(sketch::meeting(&l[..n], scale)),
    }
}

/// A clause may put its points directly, but leave the way to chance: a square lies on one side of
/// its segment or on the other. A seed with which it puts them where they are.
fn direct(c: &Clause, pts: &[Vec2], near: f64) -> Option<u64> {
    if own_shape(c) {
        return None;
    }
    let mut ways: Vec<Vec2> = vec![];
    let mut best = None;
    for seed in 1..64 {
        let mut q = pts.to_vec();
        if !matches!(solve(c, &mut q, seed), Found::Put) {
            return None;
        }
        let first = q[c.first as usize];
        if ways.iter().all(|w| w.dist(first) > 1e-9 || w.dist(first).is_nan()) {
            if ways.len() == 8 {
                return None; // not a few ways, but a point that can move
            }
            ways.push(first);
        }
        let off = c.points().fold(0.0, |m: f64, i| m.max(q[i].dist(pts[i])));
        if best.is_none() && off < near {
            best = Some(seed);
        }
    }
    best
}

/// Points that came without a place get one that their construction allows, away from the others:
/// the second point in which a line through A meets a circle through A is not A. It may well be a
/// point that has nothing to do with the construction, by a theorem.
fn settle(c: &Clause, pts: &mut [Vec2], size: f64, other: &mut u32) -> bool {
    let first = c.first as usize;
    match solve(c, pts, 1) {
        Found::Nothing => false,
        Found::Put => true,
        Found::Curve(l) => {
            let q = &c.calls[0];
            let t = match l {
                Locus::Circle(..) => 2.0,
                Locus::Line(_, u) | Locus::Ray(_, u) if unit(q, u) == 1.0 => 0.4,
                _ => 0.4 * size,
            };
            pts[first] = at_place(q, &l, t);
            true
        }
        Found::Places(place) => {
            let speaks_of = |j: usize| c.calls().iter().any(|q| q.args().contains(&(j as u8)));
            let (mut most, mut best) = (-1.0, 0);
            for (i, at) in place.iter().enumerate() {
                let mut room = f64::INFINITY;
                let mut old = false;
                for (j, p) in pts[..first].iter().enumerate() {
                    room = room.min(at.dist(*p));
                    old = old || at.dist(*p) < 1e-7 * size && speaks_of(j);
                }
                if !old {
                    room += size;
                }
                if room > most {
                    most = room;
                    best = i;
                }
            }
            if place.len() == 2 {
                best ^= (*other & 1) as usize;
                *other >>= 1;
            }
            if let Some(&at) = place.get(best) {
                pts[first] = at;
            }
            !place.is_empty()
        }
    }
}

/// One number that a hand can change, in units of length.
#[derive(Clone, Copy)]
enum Knob {
    X(usize),
    Y(usize),
    Along(usize, f64),
}

impl Board {
    /// The figure of a text, at positions that may be rounded. NaN, or no positions at all, leaves
    /// the choice to the engine.
    pub fn open(text: &str, at: &[Vec2]) -> Result<Board, String> {
        let p = Problem::parse(text)?;
        let n = p.npt();
        let mut pts = at.to_vec();
        pts.resize(n, if at.is_empty() { NOWHERE } else { v2(0.0, 0.0) });
        if !pts.iter().any(|p| p.finite()) {
            let mut rng = 1;
            let free = Problem { goal: None, ..p.clone() };
            pts = sketch::problem(&p, &mut rng, 5000, 20)
                .or_else(|| sketch::problem(&free, &mut rng, 5000, 20))
                .or_else(|| sketch::loose(&free, &mut rng, 5000, 20))
                .ok_or("the figure cannot be drawn")?;
        }
        let unknown = pts.iter().filter(|p| !p.finite()).count();
        let ways = if p.goal.is_some() { 1 << unknown.min(6) } else { 1 };
        let how = vec![Free; p.clauses.len()];
        let now = Pose { at: vec![NOWHERE; n], along: vec![0.0; n] };
        let mut first = None;
        for way in 0..ways {
            let mut b = Board { p: p.clone(), now: now.clone(), how: how.clone() };
            match b.learn_all(&pts, way) {
                Some(true) => return Ok(b),
                Some(false) if way == 0 => first = Some(b),
                _ => (),
            }
        }
        first.ok_or("the figure cannot be drawn there".into())
    }

    fn draw_clause(&mut self, k: usize, pts: &mut [Vec2]) {
        let c = &self.p.clauses[k];
        let first = c.first as usize;
        let mut ok = true;
        match self.how[k] {
            Free => pts[c.points()].copy_from_slice(&self.now.at[c.points()]),
            Shape => {
                pts[c.points()].copy_from_slice(&self.now.at[c.points()]);
                ok = sketch::pull(&self.p, k, pts);
                if ok {
                    self.now.at[c.points()].copy_from_slice(&pts[c.points()]);
                }
            }
            how => match solve(c, pts, if let Direct(seed) = how { seed } else { 1 }) {
                Found::Curve(l) => pts[first] = at_place(&c.calls[0], &l, self.now.along[first]),
                Found::Put => (),
                Found::Nothing => ok = false,
                Found::Places(place) => {
                    let i = match how {
                        _ if place.is_empty() => 0,
                        Place(i) => i,
                        Apart(j) => place.nearest(pts[j]) ^ (place.len() > 1) as usize,
                        Together(j) => place.nearest(pts[j]),
                        _ => 0,
                    };
                    match place.get(i) {
                        Some(&at) => pts[first] = at,
                        None => ok = false,
                    }
                }
            },
        }
        if !ok || !pts[c.points()].iter().all(|p| p.finite() && p.norm() < 1e6) {
            pts[c.points()].fill(NOWHERE);
        }
    }

    /// Where the points are; NaN if the construction has no solution now.
    pub fn draw(&mut self) -> Vec<Vec2> {
        let mut pts = vec![NOWHERE; self.p.npt()];
        for k in 0..self.how.len() {
            self.draw_clause(k, &mut pts);
        }
        pts
    }

    /// How clause k finds its points again, learned from where they are. The bits of `other` say
    /// for points without a place whether they take the second choice where there are two.
    fn learn(&mut self, k: usize, pts: &mut [Vec2], other: &mut u32) -> bool {
        let c = &self.p.clauses[k];
        let first = c.first as usize;
        let size = sketch::size(pts);
        let known = pts[c.points()].iter().all(|p| p.finite());
        if !known && !settle(c, pts, size, other) {
            return false;
        }
        let was = pts[first];
        self.now.at[c.points()].copy_from_slice(&pts[c.points()]);
        if sketch::states_nothing(c) {
            self.how[k] = Free;
            return true;
        }
        let found = if c.npt > 1 { Found::Put } else { solve(c, pts, 1) };
        pts[first] = was;
        self.how[k] = match found {
            Found::Nothing => return false,
            Found::Put => direct(c, pts, 0.02 * size).map_or(Shape, Direct),
            Found::Curve(l) => {
                self.now.along[first] = place_of(&c.calls[0], &l, was);
                Along
            }
            Found::Places(place) => {
                if place.is_empty() {
                    return false;
                }
                let i = place.nearest(was);
                let mut how = Place(i);
                if place.len() > 1 {
                    let near = |i: usize, j: usize| place[i].dist(pts[j]) < 1e-7 * size;
                    if let Some(j) = (0..first).find(|&j| near(i, j) || near(1 - i, j)) {
                        how = if near(i, j) { Together(j) } else { Apart(j) };
                    }
                }
                how
            }
        };
        self.draw_clause(k, pts);
        pts[first].finite()
    }

    /// Learns the whole figure from its picture. None if it cannot be drawn; whether the goal holds.
    fn learn_all(&mut self, picture: &[Vec2], mut other: u32) -> Option<bool> {
        let mut pts = picture.to_vec();
        for k in 0..self.how.len() {
            if !self.learn(k, &mut pts, &mut other) {
                return None;
            }
        }
        Some(self.p.goal.as_ref().is_some_and(|g| sketch::holds(g, &pts, 1e-7)))
    }

    // ---------- moving ----------

    fn habit(&self, point: usize) -> Habit {
        self.how[self.p.owner[point] as usize]
    }

    /// In how many directions a hand can move the point while the points before it stay.
    pub fn freedom(&self, point: usize) -> usize {
        match self.habit(point) {
            Free | Shape => 2,
            Along => 1,
            _ => 0,
        }
    }

    /// The other points of a shape give way in small steps: in one long step a square could shrink
    /// to a point. A shape of its own then moves as a whole, until the hand has the point where it
    /// wants it.
    fn put_shape(&mut self, k: usize, point: usize, to: Vec2) {
        let range = self.p.clauses[k].points();
        let own = own_shape(&self.p.clauses[k]);
        for _ in 0..50 {
            let shape = self.now.at[range.clone()].to_vec();
            let way = to - self.now.at[point];
            let most = 0.1 * sketch::size(&shape);
            let last = way.norm() <= most;
            let want = if last { to } else { self.now.at[point] + way * (most / way.norm()) };
            self.now.at[point] = want;
            let got = self.draw()[point];
            if !got.finite() {
                self.now.at[range].copy_from_slice(&shape);
                return;
            }
            if own {
                self.now.at[range.clone()].iter_mut().for_each(|p| *p = *p + (want - got));
            }
            if last {
                return;
            }
        }
    }

    /// Moves a point as near to `to` as its construction allows.
    pub fn put(&mut self, point: usize, to: Vec2) {
        let k = self.p.owner[point] as usize;
        match self.how[k] {
            Free => self.now.at[point] = to,
            Shape => self.put_shape(k, point, to),
            Along => {
                let mut pts = self.draw();
                let c = &self.p.clauses[k];
                if let Found::Curve(l) = solve(c, &mut pts, 1) {
                    self.now.along[point] = place_of(&c.calls[0], &l, to);
                }
            }
            _ => (),
        }
    }

    /// Puts the points where another picture of the figure has them. Those that are NaN there keep
    /// to their constructions, and to their choice where a construction has two solutions.
    pub fn place(&mut self, at: &[Vec2]) {
        let mut pts = vec![NOWHERE; self.p.npt()];
        for k in 0..self.how.len() {
            let c = &self.p.clauses[k];
            for i in c.points().filter(|&i| at[i].finite()) {
                self.now.at[i] = at[i];
            }
            let first = c.first as usize;
            if self.how[k] == Along
                && at[first].finite()
                && let Found::Curve(l) = solve(c, &mut pts, 1)
            {
                self.now.along[first] = place_of(&c.calls[0], &l, at[first]);
            }
            self.draw_clause(k, &mut pts);
        }
    }

    fn turn(&mut self, q: Knob, by: f64) {
        match q {
            Knob::X(i) => self.now.at[i].x += by,
            Knob::Y(i) => self.now.at[i].y += by,
            Knob::Along(i, unit) => self.now.along[i] += by * unit,
        }
    }

    fn knobs(&self, before: usize, pts: &[Vec2]) -> Vec<Knob> {
        let mut out = vec![];
        for i in 0..before {
            match self.habit(i) {
                Free | Shape => out.extend([Knob::X(i), Knob::Y(i)]),
                Along => {
                    let c = &self.p.clauses[self.p.owner[i] as usize];
                    let per = match solve(c, &mut pts.to_vec(), 1) {
                        Found::Curve(Locus::Circle(_, r)) => r,
                        Found::Curve(Locus::Line(_, u) | Locus::Ray(_, u)) => {
                            u.norm() * unit(&c.calls[0], u)
                        }
                        _ => continue,
                    };
                    out.push(Knob::Along(i, 1.0 / per));
                }
                _ => (),
            }
        }
        out
    }

    /// Moves a point there by moving what it depends on, as little as possible; false if that fails.
    pub fn pull(&mut self, point: usize, to: Vec2) -> bool {
        if self.freedom(point) > 0 {
            self.put(point, to);
            return true;
        }
        let kept = self.now.clone();
        let mut pts = self.draw();
        if !pts[point].finite() {
            return false;
        }
        let size = sketch::size(&pts);
        let h = 1e-6 * size;
        let mut off = to.dist(pts[point]);
        for _ in 0..12 {
            if off <= 1e-7 * size {
                break;
            }
            let q = self.knobs(point, &pts);
            let before = self.now.clone();
            let mut slope = |&q: &Knob| {
                self.turn(q, h);
                let moved = self.draw()[point];
                self.now.clone_from(&before);
                if moved.finite() { (moved - pts[point]) * (1.0 / h) } else { v2(0.0, 0.0) }
            };
            let j: Vec<Vec2> = q.iter().map(&mut slope).collect();
            // J Jt, kept regular
            let (mut xx, mut xy, mut yy) = (1e-6, 0.0, 1e-6);
            for d in &j {
                xx += d.x * d.x;
                xy += d.x * d.y;
                yy += d.y * d.y;
            }
            let mut r = to - pts[point];
            if r.norm() > 0.1 * size {
                r = r * (0.1 * size / r.norm());
            }
            let det = xx * yy - xy * xy;
            let y = v2((yy * r.x - xy * r.y) / det, (xx * r.y - xy * r.x) / det);
            let longest = j.iter().fold(0.0, |m: f64, d| m.max(d.dot(y).abs()));
            let mut step = if longest > 0.2 * size { 0.2 * size / longest } else { 1.0 };
            let mut better = None;
            for _ in 0..6 {
                q.iter().zip(&j).for_each(|(&q, d)| self.turn(q, step * d.dot(y)));
                let now = self.draw();
                if now[point].finite() && to.dist(now[point]) < off {
                    better = Some(now);
                    break;
                }
                self.now.clone_from(&before);
                step /= 2.0;
            }
            match better {
                Some(now) => pts = now,
                None => break,
            }
            off = to.dist(pts[point]);
        }
        let ok = pts.iter().all(|p| p.finite());
        if !ok {
            self.now = kept;
        }
        ok
    }
}

/// Completes a picture of a text: every point goes where its construction wants it, and points that
/// are NaN get a place, one where the goal holds if there is one.
pub fn complete(text: &str, at: Vec<Vec2>) -> Option<Vec<Vec2>> {
    let pts = Board::open(text, &at).ok()?.draw();
    pts.iter().all(|p| p.finite()).then_some(pts)
}
