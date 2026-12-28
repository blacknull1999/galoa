//! What is true on the pictures of a figure, in its largest form: all points on a circle, all equal
//! lengths.

use super::figure::Figure;
use super::problem::{Fact, Pred, Problem, Vec2};
use super::sketch::{holds, remainder, v2};
use super::view::{MOVES, Mask, Ring, TOL, View, area2, bit, gap180, list, v};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// two names for one point
    Same,
    Line,
    Circle,
    /// lines and circles through a point that has no name
    Meet,
    Tangent,
    /// two circles that touch
    Touch,
    Equilateral,
    Square,
    Rectangle,
    Rhombus,
    Parallelogram,
    Midpoint,
    Bisector,
    /// two lines that are mirror images in the bisector of an angle
    Isogonal,
    Perpendicular,
    Parallel,
    /// equal lengths
    Equal,
    /// an angle that is always the same
    Angle,
    /// lengths in a ratio of small numbers
    Ratio,
    Similar,
    /// equal angles
    Corners,
}

impl Kind {
    /// Name; how many to mention; whether a list of them is seldom what one wants to read.
    fn row(self) -> (&'static str, usize, bool) {
        const KINDS: [(&str, usize, bool); 21] = [
            ("same", 8, false),
            ("line", 12, false),
            ("circle", 12, false),
            ("meet", 8, false),
            ("tangent", 6, false),
            ("touch", 6, false),
            ("equilateral", 6, false),
            ("square", 6, false),
            ("rectangle", 4, false),
            ("rhombus", 4, false),
            ("parallelogram", 3, false),
            ("midpoint", 6, false),
            ("bisector", 6, false),
            ("isogonal", 4, false),
            ("perpendicular", 6, false),
            ("parallel", 5, false),
            ("equal", 6, false),
            ("angle", 5, true),
            ("ratio", 5, true),
            ("similar", 6, true),
            ("corners", 6, true),
        ];
        KINDS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.row().0
    }
    pub fn most(self) -> usize {
        self.row().1
    }
}

/// How a set of points names a curve: a line or a circle through them, or the circle around the
/// first through the second.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Shape {
    #[default]
    Line,
    Circle,
    Round,
}

/// Compared by size first.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Set {
    size: usize,
    pub p: Vec<usize>,
    pub shape: Shape,
}

/// Point sets in one finding.
const SETS: usize = 6;
const GOALS: usize = 24;

pub struct Finding {
    pub kind: Kind,
    /// the points of a line or circle; the pairs of equal lengths; ...
    pub sets: Vec<Set>,
    /// of a circle
    pub centre: Option<usize>,
    /// where a line or circle touches it
    pub touch: Option<usize>,
    /// ratio, or degrees
    pub num: [i16; 2],
    /// what has to be proved
    pub goals: Vec<Fact>,
    /// constructions of points that the goals need, and where they are on the first picture
    pub extra: Vec<(String, Vec2)>,
    /// 0: given; n: after n rounds of theorems; None: never
    pub level: Option<usize>,
    /// say it only if one round of theorems does not give it away
    pub minor: bool,
    /// how much of it is drawn: 0 to 1
    pub sight: f64,
    /// two segments that have an end in common, or lie on one line
    pub joined: bool,
    pub features: Vec<f64>,
    pub score: f64,
}

pub fn fact(pred: Pred, p: &[usize]) -> Fact {
    let mut q = [0; 12];
    q.iter_mut().zip(p).for_each(|(q, &p)| *q = p as u8);
    Fact::new(pred, &q[..p.len()])
}
pub fn known(f: &Figure, pred: Pred, p: &[usize]) -> bool {
    f.knows(&fact(pred, p))
}

impl Finding {
    fn new(kind: Kind) -> Finding {
        Finding {
            kind,
            sets: vec![],
            centre: None,
            touch: None,
            num: [0; 2],
            goals: vec![],
            extra: vec![],
            level: None,
            minor: kind.row().2,
            sight: 1.0,
            joined: false,
            features: vec![],
            score: 0.0,
        }
    }
    fn goal(&mut self, pred: Pred, p: &[usize]) {
        if self.goals.len() < GOALS {
            self.goals.push(fact(pred, p));
        }
    }
    fn points(&mut self, p: &[usize]) {
        self.curve(p, Shape::Line);
    }
    fn curve(&mut self, p: &[usize], shape: Shape) {
        self.sets.push(Set { size: p.len(), p: p.to_vec(), shape });
    }
    fn pair(&mut self, a: usize, b: usize) {
        if self.sets.len() < SETS {
            self.points(&[a.min(b), a.max(b)]);
        }
    }
    /// The points of set i.
    pub fn on(&self, i: usize) -> Mask {
        super::view::mask(&self.sets[i].p)
    }
}

/// A name that no point has yet, the k-th of them.
fn fresh_name(p: &Problem, k: usize) -> String {
    (1..).map(|i| format!("z{i}")).filter(|z| p.find(z).is_none()).nth(k).unwrap_or_default()
}

/// The name of a point of the figure, or of one that a finding adds.
fn name(p: &Problem, i: usize) -> String {
    match p.names.get(i) {
        Some(n) => n.to_string(),
        None => fresh_name(p, i - p.npt()),
    }
}

/// One more point, which has no name in the figure; returns its number.
fn put_extra(p: &Problem, g: &mut Finding, at: Vec2, how: &str, q: &[usize]) -> usize {
    let z = fresh_name(p, g.extra.len());
    let q: Vec<String> = q.iter().map(|&i| name(p, i)).collect();
    g.extra.push((format!("{z} = {how} {z} {}", q.join(" ")), at));
    p.npt() + g.extra.len() - 1
}

/// What the finders know: the pictures, what the constructions say in so many words, and the circles
/// that are given.
pub struct Finder<'a> {
    pub w: View<'a>,
    pub literal: &'a Figure,
    pub rounds: &'a [Mask],
    pub out: Vec<Finding>,
    classes: Lengths,
}

/// Whether the points are on one of these circles.
pub fn covered(rounds: &[Mask], m: Mask) -> bool {
    rounds.iter().any(|r| m & !r == 0)
}

/// Pairs by length.
#[derive(Default)]
struct Lengths {
    list: Vec<Vec<[usize; 2]>>,
    of: Vec<Option<usize>>,
}

/// A circle or a line, by number.
#[derive(Clone, Copy, PartialEq)]
enum Curve {
    Ring(usize),
    Line(usize),
}

fn nearest(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let u = b - a;
    let t = (p - a).dot(u) / (u.x * u.x + u.y * u.y);
    v2(a.x + t * u.x, a.y + t * u.y)
}

impl<'a> Finder<'a> {
    pub fn new(w: View<'a>, literal: &'a Figure, rounds: &'a [Mask]) -> Finder<'a> {
        Finder { w, literal, rounds, out: vec![], classes: Lengths::default() }
    }

    pub fn find_all(&mut self, drawn: Option<&str>) {
        self.find_same();
        self.w.draw(drawn, true);
        self.w.find_rings();
        self.length_classes();
        self.find_lines();
        self.find_circles();
        self.find_meetings();
        self.find_tangents();
        self.find_touching();
        self.find_shapes();
        self.find_midpoints();
        self.find_bisectors();
        self.find_isogonals();
        self.find_perpendiculars();
        self.find_parallels();
        self.find_equal();
        self.find_constants();
        self.find_ratios();
        self.find_similar();
        self.find_corners();
    }

    fn given(&self, pred: Pred, p: &[usize]) -> bool {
        known(self.literal, pred, p)
    }

    // ---------- two names for one point ----------

    fn find_same(&mut self) {
        let n = self.w.n;
        for q in 1..n {
            for p in 0..q {
                if bit(self.w.hidden, q) {
                    break;
                }
                let w = &self.w;
                let near = |d| w.length(d, p, q) < 4.0 * TOL * w.unit;
                if bit(w.hidden, p) || !(0..MOVES).all(near) {
                    continue;
                }
                // two lines through both: one that is given, if there is one, and a visible one
                let line = |i: usize| w.line_of(i, p);
                let given = |i: usize| self.given(Pred::Para, &[i, p, i, q]);
                let mut a = (0..n).find(|&i| line(i).is_some() && given(i));
                let mut b = None;
                let mut best = -1.0;
                for i in 0..n {
                    if line(i).is_none() || Some(i) == a || a.is_some_and(|a| line(i) == line(a)) {
                        continue;
                    }
                    let value = w.sight(i, q) + 0.5 * w.sight(i, p);
                    if value > best {
                        best = value;
                        b = Some(i);
                    }
                }
                if let (None, Some(b)) = (a, b) {
                    a = (0..n).find(|&i| i != b && line(i).is_some() && line(i) != line(b));
                }
                let mut g = Finding::new(Kind::Same);
                g.points(&[p, q]);
                if let Some(a) = a.filter(|&a| !given(a)) {
                    g.goal(Pred::Para, &[a, p, a, q]);
                }
                if let Some(b) = b {
                    g.goal(Pred::Para, &[b, p, b, q]);
                }
                self.out.push(g);
                self.w.hidden |= 1 << q; // all other facts are about p
            }
        }
    }

    // ---------- points on lines and circles ----------

    fn find_lines(&mut self) {
        for l in &self.w.lines {
            let q: Vec<usize> = list(l.on & !self.w.hidden).collect();
            if q.len() < 3 {
                continue;
            }
            // the pair that most points are given to be in line with
            let (mut a, mut b, mut most) = (0, 1, -1);
            for i in 0..q.len() {
                for j in i + 1..q.len() {
                    let on = |&x: &usize| {
                        x != q[i] && x != q[j] && self.given(Pred::Coll, &[q[i], q[j], x])
                    };
                    let c = q.iter().filter(|x| on(x)).count() as i32;
                    if c > most {
                        (most, a, b) = (c, i, j);
                    }
                }
            }
            let mut g = Finding::new(Kind::Line);
            g.points(&q);
            for (x, &p) in q.iter().enumerate() {
                if x != a && x != b && !self.given(Pred::Coll, &[q[a], q[b], p]) {
                    g.goal(Pred::Coll, &[q[a], q[b], p]);
                }
            }
            self.out.push(g);
        }
    }

    fn find_circles(&mut self) {
        for r in &self.w.rings {
            let q: Vec<usize> = list(r.on).collect();
            if q.len() < 4 {
                continue;
            }
            let mut g = Finding::new(Kind::Circle);
            g.points(&q);
            g.centre = r.centre;
            if !covered(self.rounds, r.on) {
                self.circle_goals(&mut g, r, &q);
            }
            self.out.push(g);
        }
    }

    fn circle_goals(&self, g: &mut Finding, r: &Ring, q: &[usize]) {
        let equal = |c: usize, a: usize, b: usize| self.given(Pred::Cong, &[c, a, c, b]);
        if let Some(c) = r.centre {
            // points at the distance that defines the circle
            let (mut a, mut most) = (0, 0);
            for &i in q {
                let s = q.iter().filter(|&&x| x != i && equal(c, i, x)).count();
                if s > most {
                    (most, a) = (s, i);
                }
            }
            if most > 1 {
                for &x in q.iter().filter(|&&x| x != a && !equal(c, a, x)) {
                    g.goal(Pred::Cong, &[c, a, c, x]);
                }
                return;
            }
        }
        // three points of the largest part that is given to be on a circle
        let (mut base, mut most) = (7, -1);
        for i in 0..q.len() {
            for j in i + 1..q.len() {
                for x in j + 1..q.len() {
                    let t = 1 << q[i] | 1 << q[j] | 1 << q[x];
                    let on = |&&e: &&usize| !bit(t, e) && covered(self.rounds, t | 1 << e);
                    let s = q.iter().filter(on).count() as i32;
                    if s > most {
                        (most, base) = (s, t);
                    }
                }
            }
        }
        let t: Vec<usize> = list(base).collect();
        for &e in q {
            if !bit(base, e) && !covered(self.rounds, base | 1 << e) {
                g.goal(Pred::Cyclic, &[t[0], t[1], t[2], e]);
            }
        }
        // that a point is its centre has to be proved, too
        if let Some(c) = r.centre {
            for &e in t[1..].iter().filter(|&&e| !equal(c, t[0], e)) {
                g.goal(Pred::Cong, &[c, t[0], c, e]);
            }
        }
    }

    // ---------- lines and circles that meet or touch where no point is ----------

    /// Where two curves cross, first or second time.
    fn crossing(&self, d: usize, a: Curve, b: Curve, second: bool) -> Option<Vec2> {
        let w = &self.w;
        let ends = |l: usize| w.lines[l].end.map(|i| w.at[d][i]);
        let sign = if second { -1.0 } else { 1.0 };
        match (a, b) {
            (Curve::Ring(_), Curve::Line(_)) => self.crossing(d, b, a, second),
            (Curve::Line(a), Curve::Line(b)) => {
                let ([p, q], [r, s]) = (ends(a), ends(b));
                let m = (q - p).cross(s - r);
                let t = (r - p).cross(s - r) / m;
                let x = v2(p.x + t * (q.x - p.x), p.y + t * (q.y - p.y));
                (!second && t.abs() < 1e4).then_some(x)
            }
            (Curve::Line(a), Curve::Ring(b)) => {
                let ([p, q], o) = (ends(a), &w.rings[b]);
                let f = nearest(o.c[d], p, q);
                let h2 = o.r[d] * o.r[d] - f.far(o.c[d]) * f.far(o.c[d]);
                if h2 < 1e-6 * o.r[d] * o.r[d] {
                    return None;
                }
                let h = sign * h2.sqrt() / p.far(q);
                Some(v2(f.x + h * (q.x - p.x), f.y + h * (q.y - p.y)))
            }
            (Curve::Ring(a), Curve::Ring(b)) => {
                let (e, o) = (&w.rings[a], &w.rings[b]);
                let (r, s, g) = (e.r[d], o.r[d], e.c[d].far(o.c[d]));
                if g < 1e-6 * (r + s) {
                    return None;
                }
                let t = (g * g + r * r - s * s) / (2.0 * g);
                let h2 = r * r - t * t;
                if h2 < 1e-6 * r * r {
                    return None;
                }
                let h = sign * h2.sqrt();
                let u = v2((o.c[d].x - e.c[d].x) / g, (o.c[d].y - e.c[d].y) / g);
                Some(v2(e.c[d].x + t * u.x - h * u.y, e.c[d].y + t * u.y + h * u.x))
            }
        }
    }

    fn passes(&self, a: Curve, x: &[Vec2; MOVES]) -> bool {
        let w = &self.w;
        x.iter().enumerate().all(|(d, &x)| match a {
            Curve::Ring(i) => {
                let o = &w.rings[i];
                (x.far(o.c[d]) - o.r[d]).abs() <= 100.0 * TOL * (w.unit + o.r[d])
            }
            Curve::Line(l) => {
                let [p, q] = w.lines[l].end.map(|i| w.at[d][i]);
                area2(p, q, x).abs() <= 100.0 * TOL * (w.unit + p.far(x)) * p.far(q)
            }
        })
    }

    /// A curve as a set of points: two of a line, three or more of a circle, or the centre and one.
    fn put_curve(&self, g: &mut Finding, a: Curve) {
        if g.sets.len() == SETS {
            return;
        }
        match a {
            Curve::Line(l) => {
                let (_, x, y) = self.w.name_line(l, None);
                g.pair(x, y);
            }
            Curve::Ring(i) => {
                let o = &self.w.rings[i];
                let q: Vec<usize> = list(o.on).collect();
                match o.centre {
                    Some(c) if q.len() <= 2 => g.curve(&[c, q[0]], Shape::Round),
                    _ => g.curve(&q, Shape::Circle),
                }
            }
        }
    }

    fn find_meetings(&mut self) {
        const CURVES: usize = 64;
        const MOST: usize = 12;
        let w = &self.w;
        let rings = (0..w.rings.len()).filter(|&i| w.rings[i].drawn).map(Curve::Ring);
        let mut c: Vec<Curve> = rings.take(CURVES / 2).collect();
        c.extend((0..w.lines.len()).filter(|&i| w.lines[i].seen).map(Curve::Line));
        c.truncate(CURVES);
        let mut old: Vec<Vec2> = vec![];
        for (i, &a) in c.iter().enumerate() {
            for &b in &c[i + 1..] {
                if let (Curve::Line(a), Curve::Line(b)) = (a, b)
                    && w.lines[a].way == w.lines[b].way
                {
                    continue;
                }
                for second in [false, true] {
                    if old.len() == MOST {
                        return;
                    }
                    let mut x = [Vec2::default(); MOVES];
                    let there = |(d, x): (usize, &mut Vec2)| {
                        let at = self.crossing(d, a, b, second);
                        at.is_some_and(|at| {
                            *x = at;
                            at.far(w.at[d][0]) < 20.0 * w.unit
                        })
                    };
                    if !x.iter_mut().enumerate().all(there) {
                        continue;
                    }
                    let apart = |p: &Vec2| p.far(x[0]) > 1e-6 * w.unit;
                    if !old.iter().all(apart) || !w.at[0].iter().all(apart) {
                        continue;
                    }
                    let through: Vec<Curve> =
                        c.iter().copied().filter(|&c| self.passes(c, &x)).collect();
                    if through.len() < 3 {
                        continue;
                    }
                    old.push(x[0]);
                    let mut g = Finding::new(Kind::Meet);
                    // lines first: they cross only once
                    let line = |c: &&Curve| matches!(c, Curve::Line(_));
                    through.iter().filter(line).for_each(|&c| self.put_curve(&mut g, c));
                    let ring = |c: &&Curve| !line(c);
                    through.iter().filter(ring).for_each(|&c| self.put_curve(&mut g, c));
                    let z = fresh_name(w.p, 0);
                    let how = [0, 1].map(|k| say_curve(w.p, &g.sets[k], &z));
                    g.extra.push((format!("{z} = {}, {}", how[0], how[1]), x[0]));
                    let goals: Vec<_> = g.sets[2..].iter().map(|s| goal_curve(s, w.n)).collect();
                    goals.iter().for_each(|(pred, p)| g.goal(*pred, p));
                    self.out.push(g);
                }
            }
        }
    }

    /// The centre of a circle, with a name of its own if the figure has none.
    fn centre_of(&self, g: &mut Finding, o: &Ring) -> usize {
        o.centre.unwrap_or_else(|| {
            let q: Vec<usize> = list(o.on).take(3).collect();
            put_extra(self.w.p, g, o.c[0], "circle", &q)
        })
    }

    fn find_tangents(&mut self) {
        let w = &self.w;
        for (i, o) in w.rings.iter().enumerate() {
            if o.on == 0 || !o.drawn && o.on.count_ones() < 5 {
                continue;
            }
            for (l, line) in w.lines.iter().enumerate() {
                let touches = |d: usize| {
                    let [p, q] = line.end.map(|i| w.at[d][i]);
                    let off = area2(p, q, o.c[d]).abs() / p.far(q) - o.r[d];
                    off.abs() < 100.0 * TOL * (w.unit + o.r[d])
                };
                if !line.seen || !(0..MOVES).all(touches) {
                    continue;
                }
                let t = list(line.on & o.on).next();
                let mut g = Finding::new(Kind::Tangent);
                let (_, a, b) = w.name_line(l, t);
                g.pair(a, b);
                self.put_curve(&mut g, Curve::Ring(i));
                g.centre = o.centre;
                g.touch = t;
                let c = self.centre_of(&mut g, o);
                if let Some(t) = t {
                    g.goal(Pred::Perp, &[c, t, a, b]);
                } else {
                    let at = nearest(o.c[0], w.at[0][a], w.at[0][b]);
                    let f = put_extra(w.p, &mut g, at, "foot", &[c, a, b]);
                    g.goal(Pred::Cong, &[c, f, c, o.on.trailing_zeros() as usize]);
                }
                self.out.push(g);
            }
        }
    }

    fn find_touching(&mut self) {
        let w = &self.w;
        for (i, o) in w.rings.iter().enumerate() {
            for (j, e) in w.rings.iter().enumerate().skip(i + 1) {
                let poor = |o: &Ring| o.on == 0 || !o.drawn && o.on.count_ones() < 5;
                if poor(o) || poor(e) || !o.drawn && !e.drawn {
                    continue;
                }
                let touches = |d: usize| {
                    let (g, r, s) = (o.c[d].far(e.c[d]), o.r[d], e.r[d]);
                    let off = (g - r - s).abs().min((g - (r - s).abs()).abs());
                    g > 1e-6 * w.unit && off < 100.0 * TOL * (w.unit + r + s)
                };
                if !(0..MOVES).all(touches) {
                    continue;
                }
                let t = list(o.on & e.on).next();
                let mut g = Finding::new(Kind::Touch);
                self.put_curve(&mut g, Curve::Ring(i));
                self.put_curve(&mut g, Curve::Ring(j));
                g.touch = t;
                let (a, b) = (self.centre_of(&mut g, o), self.centre_of(&mut g, e));
                if let Some(t) = t {
                    g.goal(Pred::Coll, &[a, b, t]);
                    self.out.push(g);
                    continue;
                }
                // the point of the first circle on the line of centres, towards or away from the
                // second
                let (p, q, r, s) = (o.c[0], e.c[0], o.r[0], e.r[0]);
                let d = p.far(q);
                let outside = (d - r - s).abs() < (d - (r - s).abs()).abs();
                let k = if outside || r > s { r / d } else { -r / d };
                let (na, nb) = (name(w.p, a), name(w.p, b));
                let z = w.n + g.extra.len();
                let nz = name(w.p, z);
                let nx = name(w.p, o.on.trailing_zeros() as usize);
                let how = format!("{nz} = on_line {nz} {na} {nb}, on_circle {nz} {na} {nx}");
                g.extra.push((how, v2(p.x + k * (q.x - p.x), p.y + k * (q.y - p.y))));
                g.goal(Pred::Cong, &[b, z, b, e.on.trailing_zeros() as usize]);
                self.out.push(g);
            }
        }
    }

    // ---------- directions ----------

    fn find_parallels(&mut self) {
        const MOST: usize = 16;
        let w = &self.w;
        for way in 0..w.ways.len() {
            // lines of this direction, one for each group that is given to be parallel
            let mut best: Vec<((f64, usize, usize), usize)> = vec![];
            for (l, line) in w.lines.iter().enumerate().filter(|(_, l)| l.way == way) {
                let name = w.name_line(l, None);
                let [c, d] = line.end;
                let same = |&(_, m): &(_, usize)| {
                    let [a, b] = w.lines[m].end;
                    self.given(Pred::Para, &[a, b, c, d])
                };
                match best.iter().position(same) {
                    Some(g) if best[g].0.0 < name.0 => best[g] = (name, l),
                    None if best.len() < MOST => best.push((name, l)),
                    _ => (),
                }
            }
            if best.len() < 2 {
                continue;
            }
            best.sort_by(|a, b| b.0.0.total_cmp(&a.0.0));
            let mut g = Finding::new(Kind::Parallel);
            let (first, second) = (best[0].0, best[1].0.0);
            let (_, a, b) = first;
            g.pair(a, b);
            for (i, &((worth, c, d), _)) in best.iter().enumerate().take(4).skip(1) {
                if i > 1 && worth < 0.6 && second > 0.6 {
                    break;
                }
                g.pair(c, d);
                g.goal(Pred::Para, &[a, b, c, d]);
            }
            g.sight = (first.0 + second) / 2.0;
            self.out.push(g);
        }
    }

    fn find_perpendiculars(&mut self) {
        let w = &self.w;
        let mut from = 0; // classes are in order of direction, so the partner moves along
        for x in 0..w.ways.len() {
            let want = w.way_of(0, w.ways[x]) + 90.0;
            if want > 180.0 {
                break;
            }
            while from < w.ways.len() && w.way_of(0, w.ways[from]) < want - 1e-6 {
                from += 1;
            }
            for y in from..w.ways.len() {
                if w.way_of(0, w.ways[y]) >= want + 1e-6 {
                    break;
                }
                if w.same_way(w.ways[x], w.ways[y], 90.0) {
                    self.out.extend(self.right_angle(x, y));
                }
            }
        }
    }

    /// Two visible lines that cross at a point of the figure say best that two directions are
    /// perpendicular.
    fn right_angle(&self, x: usize, y: usize) -> Option<Finding> {
        let w = &self.w;
        let (mut best, mut s) = (-1.0, [0; 4]);
        let lines = |way| w.lines.iter().enumerate().filter(move |(_, l)| l.way == way);
        for (i, l) in lines(x) {
            for (j, m) in lines(y) {
                let at = list(l.on & m.on & !w.hidden).next();
                let ((v1, a, b), (v2, c, d)) = (w.name_line(i, at), w.name_line(j, at));
                if self.given(Pred::Perp, &[a, b, c, d]) {
                    return None; // nothing new
                }
                let value = (v1 + v2) / 2.0 + if at.is_some() { 0.12 } else { 0.0 };
                if value > best {
                    (best, s) = (value, [a, b, c, d]);
                }
            }
        }
        let mut g = Finding::new(Kind::Perpendicular);
        g.pair(s[0], s[1]);
        g.pair(s[2], s[3]);
        g.goal(Pred::Perp, &s);
        g.sight = best.min(1.0);
        Some(g)
    }

    fn find_bisectors(&mut self) {
        let w = &self.w;
        for p in 0..w.n {
            let at = w.spokes(p, false);
            for (m, &lm) in at.iter().enumerate() {
                for (i, &li) in at.iter().enumerate() {
                    for (j, &lj) in at.iter().enumerate().skip(i + 1) {
                        let seen = [li, lj, lm].iter().filter(|&&l| w.lines[l].seen).count();
                        let equal = |d| {
                            let x = 2.0 * w.way_of(d, lm) - w.way_of(d, li) - w.way_of(d, lj);
                            gap180(x) < 120.0 * TOL
                        };
                        if i == m || j == m || seen < 2 || !(0..MOVES).all(equal) {
                            continue;
                        }
                        let (mut best, mut pick) = (-1.0, None);
                        let (a, x, b) = (w.arms(li, p), w.arms(lm, p), w.arms(lj, p));
                        for k in 0..a.len() * x.len() * b.len() {
                            let s = a[k % a.len()];
                            let y = x[k / a.len() % x.len()];
                            let t = b[k / a.len() / x.len()];
                            let open = |a, b| w.opening(0, p, a, b);
                            if (open(s, y) + open(y, t) - open(s, t)).abs() > 1e-3 {
                                continue;
                            }
                            let value = w.sight(p, s) + w.sight(p, t) + w.sight(p, y);
                            if value > best {
                                (best, pick) = (value, Some([s, y, t]));
                            }
                        }
                        if let Some([s, y, t]) = pick {
                            // the vertex, the bisector, the sides
                            let mut g = Finding::new(Kind::Bisector);
                            g.points(&[p, y, s, t]);
                            g.goal(Pred::Eqangle, &[p, s, p, y, p, y, p, t]);
                            g.sight = best / 3.0;
                            self.out.push(g);
                        }
                    }
                }
            }
        }
    }

    /// Two pairs of lines through p with the same bisectors: equal angles at p.
    fn find_isogonals(&mut self) {
        let w = &self.w;
        for p in 0..w.n {
            let at = w.spokes(p, false);
            let n = at.len();
            for i in 0..n {
                for j in i + 1..n {
                    for k in i + 1..n {
                        for l in k + 1..n {
                            if k == j || l == j {
                                continue;
                            }
                            let q = [i, j, k, l].map(|i| at[i]);
                            let equal = |d| {
                                let [a, b, x, y] = q.map(|l| w.way_of(d, l));
                                gap180(a + b - x - y) < 120.0 * TOL
                            };
                            if !(0..MOVES).all(equal) {
                                continue;
                            }
                            let names = q.map(|l| w.name_line(l, Some(p)));
                            let x = names.map(|(_, x, y)| if x == p { y } else { x });
                            // one of the pairs has to be an angle that one sees
                            let (one, two) = (names[0].0 + names[1].0, names[2].0 + names[3].0);
                            if w.hides(&x) || one.max(two) < 1.8 {
                                continue;
                            }
                            let [a, b, c, d] =
                                if one >= two { x } else { [x[2], x[3], x[0], x[1]] };
                            // the vertex, the sides, the two lines
                            let mut g = Finding::new(Kind::Isogonal);
                            g.points(&[p, a, b, c, d]);
                            g.goal(Pred::Eqangle, &[p, a, p, c, p, d, p, b]);
                            g.sight = (one + two) / 4.0;
                            self.out.push(g);
                        }
                    }
                }
            }
        }
    }

    /// An angle of a whole number of degrees on every picture.
    fn find_constants(&mut self) {
        let w = &self.w;
        for p in 0..w.n {
            let at = w.spokes(p, false);
            for (i, &li) in at.iter().enumerate() {
                for &lj in &at[i + 1..] {
                    let turn = remainder(w.way_of(0, lj) - w.way_of(0, li), 180.0);
                    let k = turn.round();
                    if k % 90.0 == 0.0 || (turn - k).abs() > 1e-6 || !w.same_way(li, lj, k) {
                        continue;
                    }
                    let other = |(s, a, b): (f64, usize, usize)| (s, if a == p { b } else { a });
                    let (s, x) = other(w.name_line(li, Some(p)));
                    let (t, y) = other(w.name_line(lj, Some(p)));
                    if w.hides(&[x, y]) {
                        continue;
                    }
                    let mut g = Finding::new(Kind::Angle);
                    g.points(&[x, p, y]);
                    g.num[0] = w.opening(0, p, x, y).round() as i16;
                    g.goal(Pred::Aconst, &[x, p, y]);
                    g.goals[0].num[0] = (k as i16 + 180) % 180;
                    g.sight = (s + t) / 2.0;
                    self.out.push(g);
                }
            }
        }
    }

    // ---------- lengths ----------

    /// Whether ab is k times as long as cd.
    fn same_length(&self, [a, b]: [usize; 2], [c, e]: [usize; 2], k: f64) -> bool {
        let w = &self.w;
        (0..MOVES).all(|d| {
            let (x, y) = (w.length(d, a, b), w.length(d, c, e));
            (x - k * y).abs() <= TOL * (w.unit + x)
        })
    }

    fn length_classes(&mut self) {
        let w = &self.w;
        let mut q = vec![];
        for j in 1..w.n {
            q.extend((0..j).filter(|&i| !w.hides(&[i, j]) && w.line_of(i, j).is_some()).map(|i| [i, j]));
        }
        let mut c = Lengths { list: vec![], of: vec![None; super::figure::nvars(w.n)] };
        for (i, &a) in q.iter().enumerate() {
            if c.of[v(a[0], a[1])].is_some() {
                continue;
            }
            let mut class = vec![];
            for &b in &q[i..] {
                let of = &mut c.of[v(b[0], b[1])];
                if of.is_none() && self.same_length(b, a, 1.0) {
                    *of = Some(c.list.len());
                    class.push(b);
                }
            }
            c.list.push(class);
        }
        self.classes = c;
    }

    fn class(&self, a: usize, b: usize) -> Option<usize> {
        self.classes.of[v(a, b)]
    }

    fn find_equal(&mut self) {
        const MOST: usize = 16;
        let w = &self.w;
        for class in &self.classes.list {
            // one segment for each group that is given to be equal
            let mut best: Vec<(f64, [usize; 2])> = vec![];
            for &q in class {
                let worth = w.sight(q[0], q[1]) - 1e-3 * (q[0] + q[1]) as f64 / w.n as f64;
                let same = |b: &(f64, [usize; 2])| {
                    self.given(Pred::Cong, &[b.1[0], b.1[1], q[0], q[1]])
                };
                match best.iter().position(same) {
                    Some(g) if best[g].0 < worth => best[g] = (worth, q),
                    None if best.len() < MOST => best.push((worth, q)),
                    _ => (),
                }
            }
            if best.len() < 2 {
                continue;
            }
            best.sort_by(|a, b| b.0.total_cmp(&a.0));
            let ((s, a), (t, e)) = (best[0], best[1]);
            let joined = a.contains(&e[0]) || a.contains(&e[1]);
            if best.len() == 2 && joined && w.line_of(a[0], a[1]) == w.line_of(e[0], e[1]) {
                continue; // a midpoint
            }
            let mut g = Finding::new(Kind::Equal);
            g.joined = joined;
            g.pair(a[0], a[1]);
            for (i, &(worth, b)) in best.iter().enumerate().take(SETS).skip(1) {
                if i > 1 && worth < 0.6 && t > 0.6 {
                    break;
                }
                g.pair(b[0], b[1]);
                g.goal(Pred::Cong, &[a[0], a[1], b[0], b[1]]);
            }
            g.sight = (s + t) / 2.0;
            self.out.push(g);
        }
    }

    fn find_ratios(&mut self) {
        const RATIO: [[i16; 2]; 5] = [[2, 1], [3, 1], [3, 2], [4, 1], [4, 3]];
        let w = &self.w;
        let best = |class: &Vec<[usize; 2]>| {
            class.iter().fold((-1.0, [0, 0]), |best, &q| {
                let worth = w.sight(q[0], q[1]);
                if worth > best.0 { (worth, q) } else { best }
            })
        };
        let best: Vec<(f64, [usize; 2])> = self.classes.list.iter().map(best).collect();
        for (x, &(s, a)) in best.iter().enumerate() {
            for (y, &(t, b)) in best.iter().enumerate() {
                for [p, q] in RATIO {
                    if x == y || !self.same_length(a, b, p as f64 / q as f64) {
                        continue;
                    }
                    let mut g = Finding::new(Kind::Ratio);
                    g.pair(a[0], a[1]);
                    g.pair(b[0], b[1]);
                    g.num = [p, q];
                    g.goal(Pred::Rconst, &[a[0], a[1], b[0], b[1]]);
                    g.goals[0].num = g.num;
                    // halves are what one looks for
                    g.sight = (s + t) / 2.0 - if [p, q] == RATIO[0] { 0.0 } else { 0.3 };
                    // parts of a segment
                    g.joined = w.line_of(a[0], a[1]) == w.line_of(b[0], b[1]);
                    g.minor &= !g.joined;
                    self.out.push(g);
                }
            }
        }
    }

    fn find_midpoints(&mut self) {
        let w = &self.w;
        for (l, line) in w.lines.iter().enumerate() {
            let q: Vec<usize> = list(line.on & !w.hidden).collect();
            for &m in &q {
                for (i, &a) in q.iter().enumerate() {
                    for &b in &q[i + 1..] {
                        if m == a
                            || m == b
                            || self.class(m, a) != self.class(m, b)
                            || w.line_of(a, b) != Some(l)
                            || w.line_of(m, a) != Some(l)
                        {
                            continue;
                        }
                        let mut g = Finding::new(Kind::Midpoint);
                        g.points(&[m, a, b]);
                        g.goal(Pred::Midp, &[m, a, b]);
                        g.sight = w.sight(a, b);
                        self.out.push(g);
                    }
                }
            }
        }
    }

    // ---------- shapes ----------

    fn find_shapes(&mut self) {
        let w = &self.w;
        let n = w.n;
        for a in 0..n {
            for b in a + 1..n {
                for d in b + 1..n {
                    let side = self.class(a, b);
                    if w.hides(&[a, b, d])
                        || side.is_none()
                        || side != self.class(b, d)
                        || side != self.class(a, d)
                    {
                        continue;
                    }
                    let mut g = Finding::new(Kind::Equilateral);
                    g.points(&[a, b, d]);
                    g.goal(Pred::Cong, &[a, b, b, d]);
                    g.goal(Pred::Cong, &[b, d, d, a]);
                    self.out.push(g);
                }
            }
        }
        // a is the first corner, b and d its neighbours, e the corner across
        for a in 0..n {
            for b in a + 1..n {
                for d in b + 1..n {
                    let (Some(s), Some(t)) = (w.line_of(a, b), w.line_of(a, d)) else {
                        continue;
                    };
                    if w.hides(&[a, b, d]) || s == t {
                        continue;
                    }
                    for e in (a + 1..n).filter(|&e| e != b && e != d && !w.hides(&[e])) {
                        let (Some(x), Some(y)) = (w.line_of(e, d), w.line_of(e, b)) else {
                            continue;
                        };
                        let way = |l: usize| w.lines[l].way;
                        if way(s) != way(x) || way(t) != way(y) {
                            continue;
                        }
                        let right = w.same_way(s, t, 90.0);
                        let equal = self.class(a, b) == self.class(a, d);
                        let mut g = Finding::new(match (right, equal) {
                            (true, true) => Kind::Square,
                            (true, false) => Kind::Rectangle,
                            (false, true) => Kind::Rhombus,
                            _ => Kind::Parallelogram,
                        });
                        g.points(&[a, b, e, d]);
                        g.goal(Pred::Para, &[a, b, d, e]);
                        g.goal(Pred::Para, &[a, d, b, e]);
                        if right {
                            g.goal(Pred::Perp, &[a, b, a, d]);
                        }
                        if equal {
                            g.goal(Pred::Cong, &[a, b, a, d]);
                        }
                        g.sight =
                            (w.sight(a, b) + w.sight(b, e) + w.sight(e, d) + w.sight(d, a)) / 4.0;
                        self.out.push(g);
                    }
                }
            }
        }
    }

    fn sides(&self, q: [usize; 3]) -> f64 {
        self.w.sight(q[0], q[1]) + self.w.sight(q[1], q[2]) + self.w.sight(q[2], q[0])
    }

    fn find_similar(&mut self) {
        const MOST: usize = 400;
        struct Trio {
            small: f64,
            middle: f64,
            /// by size of the angle
            p: [usize; 3],
        }
        let w = &self.w;
        let mut t = vec![];
        for a in 0..w.n {
            for b in a + 1..w.n {
                for c in b + 1..w.n {
                    let (x, y, z) = (w.line_of(a, b), w.line_of(b, c), w.line_of(a, c));
                    if w.hides(&[a, b, c]) || x.is_none() || y.is_none() || z.is_none() || x == z {
                        continue;
                    }
                    if self.sides([a, b, c]) < 2.0 {
                        continue; // sides that nobody sees
                    }
                    let open = |p, x, y| (w.opening(0, p, x, y), p);
                    let mut s = [open(a, b, c), open(b, c, a), open(c, a, b)];
                    s.sort_by(|a, b| a.0.total_cmp(&b.0));
                    t.push(Trio { small: s[0].0, middle: s[1].0, p: s.map(|s| s.1) });
                }
            }
        }
        t.sort_by(|a, b| a.small.total_cmp(&b.small).then(a.p.cmp(&b.p)));
        let mut found = 0;
        for (i, x) in t.iter().enumerate() {
            for y in t[i + 1..].iter().take_while(|y| y.small - x.small < 1e-6) {
                if found == MOST {
                    return;
                }
                let value = self.sides(x.p) + self.sides(y.p);
                if (y.middle - x.middle).abs() > 1e-6 || value < 4.5 {
                    continue;
                }
                let h = fact(Pred::Simtri, &[x.p, y.p].concat());
                if !w.at.iter().all(|at| holds(&h, at, 10.0 * TOL)) {
                    continue;
                }
                found += 1;
                let mut g = Finding::new(Kind::Similar);
                g.points(&x.p);
                g.points(&y.p);
                g.goals.push(h);
                g.sight = value / 6.0;
                self.out.push(g);
            }
        }
    }

    /// Equal angles between visible sides.
    fn find_corners(&mut self) {
        const MOST: usize = 300;
        struct Corner {
            /// from the first side to the second, 0 to 180
            turn: f64,
            p: [usize; 3],
        }
        let w = &self.w;
        let mut c = vec![];
        for p in 0..w.n {
            let at = w.spokes(p, true);
            for &i in &at {
                for &j in at.iter().filter(|&&j| j != i) {
                    for &y in &w.arms(j, p) {
                        for &x in &w.arms(i, p) {
                            // counterclockwise, less than half a turn
                            if area2(w.at[0][p], w.at[0][x], w.at[0][y]) > 0.0 {
                                c.push(Corner { turn: w.opening(0, p, x, y), p: [p, x, y] });
                            }
                        }
                    }
                }
            }
        }
        c.sort_by(|a, b| a.turn.total_cmp(&b.turn).then(a.p.cmp(&b.p)));
        let mut found = 0;
        for (i, x) in c.iter().enumerate() {
            for y in c[i + 1..].iter().take_while(|y| y.turn - x.turn < 1e-6) {
                if found == MOST {
                    return;
                }
                let ([p, a, b], [q, s, t]) = (x.p, y.p);
                let equal = |d| (w.opening(d, p, a, b) - w.opening(d, q, s, t)).abs() < 1e-6;
                if p == q || (x.turn - 90.0).abs() <= 1e-6 || !(1..MOVES).all(equal) {
                    continue;
                }
                found += 1;
                let mut g = Finding::new(Kind::Corners);
                g.points(&[a, p, b]);
                g.points(&[s, q, t]);
                g.goal(Pred::Eqangle, &[p, a, p, b, q, s, q, t]);
                g.sight = (w.sight(p, a) + w.sight(p, b) + w.sight(q, s) + w.sight(q, t)) / 4.0;
                self.out.push(g);
            }
        }
    }
}

/// "z is on this curve", as a construction.
fn say_curve(p: &Problem, s: &Set, z: &str) -> String {
    let (how, n) = match s.shape {
        Shape::Line => ("on_line", 2),
        Shape::Circle => ("on_circum", 3),
        Shape::Round => ("on_circle", 2),
    };
    let q: Vec<&str> = s.p[..n].iter().map(|&i| p.names[i].as_str()).collect();
    format!("{how} {z} {}", q.join(" "))
}

/// The same as a fact.
fn goal_curve(s: &Set, z: usize) -> (Pred, Vec<usize>) {
    match s.shape {
        Shape::Line => (Pred::Coll, vec![z, s.p[0], s.p[1]]),
        Shape::Circle => (Pred::Cyclic, vec![s.p[0], s.p[1], s.p[2], z]),
        Shape::Round => (Pred::Cong, vec![s.p[0], z, s.p[0], s.p[1]]),
    }
}
