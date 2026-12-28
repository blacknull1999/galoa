//! A figure: its diagram, the candidate facts read off the diagram, and the four systems.
//!
//! The diagram is scanned once and lists what is numerically true; the rules then only ask which of
//! these candidates already follow from the systems.

use super::field::{self as fp, Fe};
use super::problem::{Fact, MAXP, Pred, Problem, Vec2};
use super::system::{DIR, LEN, LOG, NSYS, Rel, SQR, System, Term};

/// Leading variables of every system that stand for constants: in DIR, variable 0 is one degree; in
/// LOG, variables 0-3 are the logarithms of four primes.
pub const NCONST: usize = 4;
pub const PRIMES: [i32; NCONST] = [2, 3, 5, 7];
const EPS: f64 = 1e-7;
const DEG: f64 = 180.0 / std::f64::consts::PI;
const NPAIR: usize = MAXP * (MAXP - 1) / 2;

/// The variable of a pair of points; -1 on the diagonal.
static VAR: [[i16; MAXP]; MAXP] = {
    let mut t = [[-1; MAXP]; MAXP];
    let mut j = 0;
    while j < MAXP {
        let mut i = 0;
        while i < j {
            t[i][j] = (NCONST + j * (j - 1) / 2 + i) as i16;
            t[j][i] = t[i][j];
            i += 1;
        }
        j += 1;
    }
    t
};

/// The two points of each pair, the smaller first.
pub static PAIR: [[u8; 2]; NPAIR] = {
    let mut t = [[0; 2]; NPAIR];
    let (mut j, mut k) = (1, 0);
    while j < MAXP {
        let mut i = 0;
        while i < j {
            t[k] = [i as u8, j as u8];
            k += 1;
            i += 1;
        }
        j += 1;
    }
    t
};

#[inline(always)]
pub fn var(i: u8, j: u8) -> i16 {
    VAR[(i & 63) as usize][(j & 63) as usize]
}
#[inline(always)]
pub fn at(i: u8, j: u8) -> usize {
    var(i, j) as usize
}
pub fn nvars(points: usize) -> usize {
    NCONST + points * points.saturating_sub(1) / 2
}

pub const USE_SINES: u8 = 1;
pub const USE_SQUARES: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Rule {
    Given,
    /// three points on a line span one direction
    Line,
    /// equal inscribed angles: four points on a circle
    Circle,
    Isosceles,
    Base,
    /// direction from a point of a circle to its centre
    Centre,
    OnCircle,
    /// any two of PA = PB, QA = QB, PQ perpendicular to AB give the third
    Kite,
    Median,
    Aa,
    Sas,
    Sss,
    Bisector,
    Ratio,
    Split,
    Thales,
    Parallel,
    Between,
    /// equality in the triangle inequality
    Straight,
    /// a rational ratio of lengths, carried from one system to another
    Scale,
    /// PQ perpendicular to AB gives PA^2 - PB^2 = QA^2 - QB^2
    Pythagoras,
    Altitude,
    Stewart,
    /// squared distances fix the place of a point on a line
    Place,
    Power,
    Radical,
    Sines,
    Arcsine,
    /// two names for the intersection of two curves
    Same,
    Ceva,
}

impl Rule {
    pub fn name(self) -> &'static str {
        const NAMES: [&str; 30] = [
            "given", "line", "circle", "isosceles", "base-angles", "centre", "on-circle",
            "perpendicular-bisector", "median", "AA", "SAS", "SSS", "bisector",
            "bisector-converse", "split", "thales", "thales-converse", "between", "straight",
            "scale", "pythagoras", "pythagoras-converse", "stewart", "stewart-converse", "power",
            "power-converse", "sines", "arcsine", "same-point", "ceva",
        ];
        NAMES[self as usize]
    }
}

/// Collinear, m in the middle; `ok`: 1 if the line is known, 2 if the sum of lengths is, too.
#[derive(Clone, Copy)]
pub struct Triple {
    pub a: u8,
    pub m: u8,
    pub b: u8,
    pub ok: u8,
}
/// Concyclic.
#[derive(Clone, Copy)]
pub struct Quad {
    pub p: [u8; 4],
    pub k12: i8,
    pub k13: i8,
}
/// OA = OB
#[derive(Clone, Copy)]
pub struct Vee {
    pub o: u8,
    pub a: u8,
    pub b: u8,
    pub flat: bool,
    pub k: i8,
}
/// OA = OB = OC, seen from A
#[derive(Clone, Copy)]
pub struct Hub {
    pub o: u8,
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub flat: bool,
    pub k: i8,
}
/// PA = PB, QA = QB
#[derive(Clone, Copy)]
pub struct Kite {
    pub p: u8,
    pub q: u8,
    pub a: u8,
    pub b: u8,
}
/// PQ perpendicular to AB
#[derive(Clone, Copy)]
pub struct Cross {
    pub p: u8,
    pub q: u8,
    pub a: u8,
    pub b: u8,
    pub positive: bool,
}
/// Similar triangles.
#[derive(Clone, Copy)]
pub struct Twin {
    pub t: [u8; 3],
    pub u: [u8; 3],
    pub sign: i8,
    pub k0: i8,
    pub k1: i8,
}
/// D on BC, AD bisects the angle at A.
#[derive(Clone, Copy)]
pub struct Bisect {
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub k: i8,
}
/// Two collinear triples, divided in the same ratio.
#[derive(Clone, Copy)]
pub struct Trips {
    pub t: [u8; 3],
    pub u: [u8; 3],
}
/// AB^2 : CD^2 = p : q
#[derive(Clone, Copy)]
pub struct Gauge {
    pub s: [u8; 4],
    pub p: u8,
    pub q: u8,
}
/// AM : MB = p : q
#[derive(Clone, Copy)]
pub struct Share {
    pub t: [u8; 3],
    pub p: u8,
    pub q: u8,
    pub upto: u8,
}
/// Two equal powers. A power is a segment AB (its square; the last two entries are NONE), or a
/// point P on the chord AB of a circle centred at O: PA * PB = +-(PO^2 - OA^2).
#[derive(Clone, Copy)]
pub struct Power {
    pub i: [u8; 4],
    pub j: [u8; 4],
    pub s: i8,
}
pub const NONE: u8 = 255;

/// The vertices of a triangle by increasing angle, with the two smaller angles.
#[derive(Clone, Copy)]
struct Shape {
    smin: f64,
    smid: f64,
    p: [u8; 3],
}

#[derive(Default)]
pub struct Lists {
    pub triples: Vec<Triple>,
    pub quads: Vec<Quad>,
    pub vees: Vec<Vee>,
    pub hubs: Vec<Hub>,
    pub kites: Vec<Kite>,
    pub crosses: Vec<Cross>,
    shapes: Vec<Shape>,
    pub twins: Vec<Twin>,
    pub bisects: Vec<Bisect>,
    pub thales: Vec<Trips>,
    pub splits: Vec<Trips>,
    pub gauges: Vec<Gauge>,
    pub shares: Vec<Share>,
    pub powers: Vec<Power>,
}

impl Lists {
    /// Makes `to` a copy; its memory is used again.
    fn copy_to(&self, to: &mut Lists) {
        to.triples.clone_from(&self.triples);
        to.quads.clone_from(&self.quads);
        to.vees.clone_from(&self.vees);
        to.hubs.clone_from(&self.hubs);
        to.kites.clone_from(&self.kites);
        to.crosses.clone_from(&self.crosses);
        to.shapes.clone_from(&self.shapes);
        to.twins.clone_from(&self.twins);
        to.bisects.clone_from(&self.bisects);
        to.thales.clone_from(&self.thales);
        to.splits.clone_from(&self.splits);
        to.gauges.clone_from(&self.gauges);
        to.shares.clone_from(&self.shares);
        to.powers.clone_from(&self.powers);
    }
}

/// A relation, a list of points or a list of relations, stored in `Steps`.
#[derive(Clone, Copy)]
pub struct Range {
    pub at: u32,
    pub n: u16,
}
#[derive(Clone, Copy)]
pub struct Stored {
    pub sys: u8,
    pub terms: Range,
}
pub struct Step {
    pub rule: Rule,
    pub level: u32,
    pub claim: Stored,
    pub points: Range,
    pub premises: Range,
}

/// What a recording figure has derived, packed tightly.
#[derive(Default)]
pub struct Steps {
    pub list: Vec<Step>,
    terms: Vec<Term>,
    points: Vec<u8>,
    premises: Vec<Stored>,
}

fn slice<T>(v: &[T], r: Range) -> &[T] {
    &v[r.at as usize..][..r.n as usize]
}

impl Steps {
    fn store(&mut self, r: &Rel) -> Stored {
        let terms = Range { at: self.terms.len() as u32, n: r.terms().len() as u16 };
        self.terms.extend_from_slice(r.terms());
        Stored { sys: r.sys, terms }
    }
    pub fn terms(&self, r: Stored) -> &[Term] {
        slice(&self.terms, r.terms)
    }
    pub fn points(&self, s: &Step) -> &[u8] {
        slice(&self.points, s.points)
    }
    pub fn premises(&self, s: &Step) -> &[Stored] {
        slice(&self.premises, s.premises)
    }
}

pub struct Figure {
    pub n: usize,
    pub rules: u8,
    /// keep steps, and apply them level by level
    pub recording: bool,
    rng: u64,
    pub pt: Vec<Vec2>,
    /// first point at the same place; two names for one place are allowed
    pub loc: Vec<u8>,
    /// points that share their place with an earlier one
    pub phantoms: usize,
    /// the unknowns, measured on the diagram; directions in degrees
    pub val: [Vec<f64>; NSYS],
    pub sys: [System; NSYS],
    pub l: Lists,
    pub steps: Steps,
    pub level: u32,
    /// equations added since creation
    pub added: u64,
    /// relations that failed the numerical guard; must stay zero
    pub bad: u32,
}

#[inline(always)]
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= EPS * (a.abs() + b.abs())
}

/// The nearest integer, a tie to even, for numbers that are not huge; compiles to two additions.
#[inline(always)]
fn nearest(x: f64) -> f64 {
    const BIG: f64 = 6_755_399_441_055_744.0;
    (x + BIG) - BIG
}

/// The k with x = 180 k.
#[inline(always)]
fn whole(x: f64) -> Option<i8> {
    let r = nearest(x / 180.0);
    ((x - 180.0 * r).abs() < 1e-5).then_some(r as i8)
}

/// p : q with small p, q close to x
fn small_ratio(x: f64, limit: u8) -> Option<(u8, u8)> {
    for d in 1..=limit {
        let n = x * d as f64;
        let r = n.round();
        if r > limit as f64 {
            return None;
        }
        if r >= 1.0 && (n - r).abs() < 1e-7 * n {
            return Some((r as u8, d));
        }
    }
    None
}

/// The square root of a square.
fn root(p: i32) -> Option<i32> {
    let r = (p as f64).sqrt().round() as i32;
    (r * r == p).then_some(r)
}

pub fn rel_equal(a: u8, b: u8, c: u8, d: u8) -> Rel {
    let mut r = Rel::new(LOG);
    r.put(var(a, b), 1);
    r.put(var(c, d), -1);
    r
}

/// ab : cd = eg : hi
pub fn rel_ratio(p: [u8; 8]) -> Rel {
    let mut r = Rel::new(LOG);
    for (k, c) in [1, -1, -1, 1].into_iter().enumerate() {
        r.put(var(p[2 * k], p[2 * k + 1]), c);
    }
    r
}

fn first_eight(p: &[u8]) -> [u8; 8] {
    std::array::from_fn(|i| p[i])
}

/// The statement AB^2 : CD^2 = p : q in one of the length systems. LEN can only say it when p and q
/// are squares, LOG when they have no large prime factor.
pub fn rel_scale(sys: usize, s: [u8; 4], mut p: i32, mut q: i32) -> Option<Rel> {
    let mut r = Rel::new(sys);
    let (ab, cd) = (var(s[0], s[1]), var(s[2], s[3]));
    if sys == LOG {
        let mut e = [0; NCONST];
        for (e, prime) in e.iter_mut().zip(PRIMES) {
            while p % prime == 0 {
                p /= prime;
                *e -= 1;
            }
            while q % prime == 0 {
                q /= prime;
                *e += 1;
            }
        }
        if p != 1 || q != 1 {
            return None;
        }
        let k = if e.iter().all(|e| e % 2 == 0) { 1 } else { 2 };
        r.put(ab, k);
        r.put(cd, -k);
        for (i, e) in e.into_iter().enumerate() {
            r.put(i as i16, e * k / 2);
        }
        return Some(r);
    }
    if sys == LEN {
        (p, q) = (root(p)?, root(q)?);
    }
    r.put(ab, q);
    r.put(cd, -p);
    Some(r)
}

impl Figure {
    pub fn new(rules: u8, seed: u64) -> Figure {
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x5_DEEC_E66D);
        let mut log = System::default();
        log.grow(NCONST, &mut rng);
        let none = || System::fixed(&[0; NCONST]);
        Figure {
            n: 0,
            rules,
            recording: false,
            rng,
            pt: vec![],
            loc: vec![],
            phantoms: 0,
            val: [
                vec![1.0, 0.0, 0.0, 0.0],
                PRIMES.iter().map(|&p| (p as f64).ln()).collect(),
                vec![0.0; NCONST],
                vec![0.0; NCONST],
            ],
            sys: [System::fixed(&[1, 0, 0, 0]), log, none(), none()],
            l: Lists::default(),
            steps: Steps::default(),
            level: 0,
            added: 0,
            bad: 0,
        }
    }

    /// The figure of a problem, with everything that is given.
    pub fn load(p: &Problem, pts: &[Vec2], rules: u8, seed: u64) -> Figure {
        Figure::load_with(p, pts, rules, seed, false)
    }

    pub fn load_with(p: &Problem, pts: &[Vec2], rules: u8, seed: u64, recording: bool) -> Figure {
        let mut f = Figure::new(rules, seed);
        f.recording = recording;
        f.place(pts);
        for k in 0..p.clauses.len() {
            p.facts(k).for_each(|h| f.given(&h));
        }
        f
    }

    /// A copy with room for `n` points. It forgets how things were proved: it is for searching.
    pub fn copy(&self, n: usize) -> Figure {
        let mut to = Figure::new(self.rules, 0);
        self.copy_to(n, &mut to);
        to
    }

    /// The same, in the memory of a figure that is not needed any more.
    pub fn copy_to(&self, n: usize, to: &mut Figure) {
        let nv = nvars(n);
        (to.n, to.rules, to.recording, to.rng) = (self.n, self.rules, false, self.rng);
        to.pt.clone_from(&self.pt);
        to.loc.clone_from(&self.loc);
        to.phantoms = self.phantoms;
        for s in 0..NSYS {
            to.val[s].clear();
            to.val[s].reserve(nv);
            to.val[s].extend_from_slice(&self.val[s]);
            self.sys[s].copy_to(nv, &mut to.sys[s]);
        }
        self.l.copy_to(&mut to.l);
        to.steps = Steps::default();
        (to.level, to.added, to.bad) = (self.level, self.added, self.bad);
    }

    // ---------- relations ----------

    /// The unknown of system s for the pair ij, at the random solution.
    #[inline(always)]
    pub fn x(&self, s: usize, i: u8, j: u8) -> Fe {
        self.sys[s].x[at(i, j)]
    }
    #[inline(always)]
    pub fn d(&self, i: u8, j: u8) -> Fe {
        self.x(DIR, i, j)
    }
    #[inline(always)]
    pub fn log(&self, i: u8, j: u8) -> Fe {
        self.x(LOG, i, j)
    }
    #[inline(always)]
    pub fn dir(&self, i: u8, j: u8) -> f64 {
        self.val[DIR][at(i, j)]
    }
    #[inline(always)]
    fn len(&self, i: u8, j: u8) -> f64 {
        self.val[LEN][at(i, j)]
    }
    #[inline(always)]
    fn void(&self, i: u8, j: u8) -> bool {
        self.loc[i as usize] == self.loc[j as usize]
    }

    /// Directions are known modulo 180 degrees. The diagram fixes the integer multiple, so that the
    /// system is linear over the rationals and halving an equation is legitimate. Returns whether
    /// the diagram agrees.
    pub fn angle(&self, r: &mut Rel, degrees: i32) -> bool {
        let s: f64 = r.terms().iter().map(|t| t.c as f64 * self.val[DIR][t.v as usize]).sum();
        let k = ((s - degrees as f64) / 180.0).round();
        r.put(0, -(degrees + 180 * k as i32));
        (s - degrees as f64 - 180.0 * k).abs() < 1e-4
    }

    pub fn error(&self, r: &Rel) -> f64 {
        let val = &self.val[r.sys as usize];
        let (s, m) = r.terms().iter().fold((0.0, 0.0), |(s, m), t| {
            let x = t.c as f64 * val[t.v as usize];
            (s + x, m + x.abs())
        });
        if (r.sys as usize) < LEN {
            s.abs()
        } else if m > 0.0 {
            s.abs() / m
        } else {
            0.0
        }
    }

    pub fn parallel(&self, a: u8, b: u8, c: u8, d: u8) -> Rel {
        self.turned(a, b, c, d, 0)
    }
    pub fn perp(&self, a: u8, b: u8, c: u8, d: u8) -> Rel {
        self.turned(a, b, c, d, 90)
    }
    fn turned(&self, a: u8, b: u8, c: u8, d: u8, degrees: i32) -> Rel {
        self.dirs(&[(1, a, b), (-1, c, d)], degrees)
    }

    /// A sum of directions, whole degrees modulo 180.
    pub fn dirs(&self, terms: &[(i32, u8, u8)], degrees: i32) -> Rel {
        let mut r = Rel::new(DIR);
        for &(c, i, j) in terms {
            r.put(var(i, j), c);
        }
        self.angle(&mut r, degrees);
        r
    }

    /// The angle at a from ab to ac, plus or minus the angle at p from pq to pr, is zero.
    pub fn corner(&self, [a, b, c]: [u8; 3], [p, q, s]: [u8; 3], sign: i32) -> Rel {
        self.dirs(&[(1, a, c), (-1, a, b), (-sign, p, s), (sign, p, q)], 0)
    }

    pub fn implies(&self, r: &Rel) -> bool {
        self.sys[r.sys as usize].eval(r.terms()) == 0
    }

    pub fn add(&mut self, r: &Rel, rule: Rule, points: &[u8], premises: &[Rel]) -> bool {
        let s = r.sys as usize;
        let value = self.sys[s].eval(r.terms());
        if value == 0 {
            return false;
        }
        let error = self.error(r);
        if error.is_nan() || error > 1e-5 {
            self.bad += 1;
            return false;
        }
        if self.recording {
            let s = &mut self.steps;
            let claim = s.store(r);
            let at = s.premises.len() as u32;
            for p in premises {
                let p = s.store(p);
                s.premises.push(p);
            }
            let premises = Range { at, n: premises.len() as u16 };
            let list = Range { at: s.points.len() as u32, n: points.len() as u16 };
            s.points.extend_from_slice(points);
            s.list.push(Step { rule, level: self.level, claim, points: list, premises });
        } else {
            self.sys[s].add(r.terms(), value);
        }
        self.added += 1;
        true
    }

    /// The same, with premises that are only written down when they are kept.
    pub fn derive(
        &mut self,
        r: &Rel,
        rule: Rule,
        points: &[u8],
        premises: impl FnOnce(&Figure) -> Vec<Rel>,
    ) -> bool {
        let premises = if self.recording { premises(self) } else { vec![] };
        self.add(r, rule, points, &premises)
    }

    /// Lets the systems know what the last level has found.
    pub fn apply_level(&mut self) {
        for s in self.steps.list.iter().rev().take_while(|s| s.level == self.level) {
            let sys = &mut self.sys[s.claim.sys as usize];
            let r = slice(&self.steps.terms, s.claim.terms);
            let v = sys.eval(r);
            if v != 0 {
                sys.add(r, v);
            }
        }
        self.level += 1;
    }

    // ---------- reading the diagram ----------

    fn flatness(&self, i: u8, j: u8, k: u8) -> f64 {
        let o = self.pt[i as usize];
        let (a, b) = (self.pt[j as usize] - o, self.pt[k as usize] - o);
        let (u, v) = (a.x * b.y, a.y * b.x);
        let m = u.abs() + v.abs();
        if m > 0.0 { (u - v) / m } else { 0.0 }
    }

    /// Orientation of a triangle; 0 if collinear.
    pub fn turn(&self, i: u8, j: u8, k: u8) -> i32 {
        let c = self.flatness(i, j, k);
        if c.abs() <= EPS { 0 } else if c > 0.0 { 1 } else { -1 }
    }

    fn shape(&self, p: [u8; 3]) -> Shape {
        let mut a: [(f64, u8); 3] = std::array::from_fn(|e| {
            let x = self.dir(p[e], p[(e + 2) % 3]) - self.dir(p[e], p[(e + 1) % 3]);
            (if x < 0.0 { x + 180.0 } else { x }, p[e])
        });
        if self.turn(p[0], p[1], p[2]) < 0 {
            a.iter_mut().for_each(|x| x.0 = 180.0 - x.0);
        }
        for (i, j) in [(0, 1), (1, 2), (0, 1)] {
            if a[i].0 > a[j].0 {
                a.swap(i, j);
            }
        }
        Shape { smin: a[0].0, smid: a[1].0, p: a.map(|x| x.1) }
    }

    fn add_twins(&mut self, s: &Shape, t: &Shape) {
        const PERM: [[usize; 3]; 6] =
            [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
        let ta = [t.smin, t.smid, 180.0 - t.smin - t.smid];
        let turn = self.turn(s.p[0], s.p[1], s.p[2]);
        let corner = |a: u8, b: u8, c: u8| self.dir(a, c) - self.dir(a, b);
        let mut found = [None; 6];
        for (q, found) in PERM.into_iter().zip(&mut found) {
            if (s.smin - ta[q[0]]).abs() > 1e-5 || (s.smid - ta[q[1]]).abs() > 1e-5 {
                continue;
            }
            let (t, u) = (s.p, q.map(|i| t.p[i]));
            let sign = turn * self.turn(u[0], u[1], u[2]);
            let gap = |i: usize, j: usize, k: usize| {
                whole(corner(t[i], t[j], t[k]) - sign as f64 * corner(u[i], u[j], u[k]))
            };
            if let (Some(k0), Some(k1)) = (gap(0, 1, 2), gap(1, 2, 0)) {
                *found = Some(Twin { t, u, sign: sign as i8, k0, k1 });
            }
        }
        self.l.twins.extend(found.into_iter().flatten());
    }

    /// Appends points and lists the candidate facts that involve at least one of them.
    pub fn place(&mut self, pts: &[Vec2]) {
        let first = self.n;
        self.n += pts.len();
        self.pt.extend_from_slice(pts);
        for j in first..self.n {
            self.loc.push(j as u8);
            for i in 0..j {
                let d = self.pt[j] - self.pt[i];
                let q = d.dot(d);
                if q < 1e-16 {
                    // no rule may use this pair
                    if self.loc[j] == j as u8 {
                        self.loc[j] = self.loc[i];
                        self.phantoms += 1;
                    }
                    self.pt[j] = self.pt[i]; // exactly, or a triangle on both would not look flat
                    self.val.iter_mut().for_each(|v| v.push(f64::NAN));
                    continue;
                }
                let mut a = d.arg() * DEG;
                if a < 0.0 {
                    a += 180.0;
                }
                if a >= 180.0 {
                    a -= 180.0;
                }
                self.val[DIR].push(a);
                self.val[LOG].push(0.5 * q.ln());
                self.val[LEN].push(q.sqrt());
                self.val[SQR].push(q);
            }
        }
        for s in &mut self.sys {
            s.grow(nvars(self.n), &mut self.rng);
        }
        self.scan(first);
    }

    fn scan(&mut self, first: usize) {
        let n = self.n as u8;
        let first = first as u8;
        let old = self.l.triples.len();
        self.scan_lines(first);
        self.scan_circles(first);
        self.scan_equal(first);
        self.scan_ratios(first);
        self.scan_similar(first);
        self.scan_triples(old);
        // a new point can also turn an old triangle's side into a bisected one
        for a in first..n {
            for i in 0..old {
                let t = self.l.triples[i];
                self.scan_bisector(a, t);
            }
        }
        if self.rules & USE_SQUARES != 0 {
            self.scan_powers(first, old);
        }
    }

    fn scan_lines(&mut self, first: u8) {
        for k in first..self.n as u8 {
            for j in 1..k {
                for i in 0..j {
                    let flat = self.flatness(i, j, k).abs();
                    if flat > EPS || self.void(i, j) || self.void(j, k) || self.void(i, k) {
                        // a line or a thin triangle? do not guess
                        self.bad += (flat > EPS && flat < 10.0 * EPS) as u32;
                        continue;
                    }
                    self.bad += (flat > EPS / 100.0) as u32;
                    let (ij, jk, ik) = (self.len(i, j), self.len(j, k), self.len(i, k));
                    let (a, m, b) = if ij > ik && ij > jk {
                        (i, k, j)
                    } else if jk > ik && jk > ij {
                        (j, i, k)
                    } else {
                        (i, j, k)
                    };
                    self.l.triples.push(Triple { a, m, b, ok: 0 });
                }
            }
        }
    }

    fn scan_circles(&mut self, first: u8) {
        const LANE: usize = 8;
        for d in first.max(3)..self.n as u8 {
            for c in 2..d {
                for b in 1..c {
                    let dir = &self.val[DIR];
                    let gap = dir[at(b, d)] - dir[at(b, c)];
                    // directions from c and from d to the points 0..b
                    let to_c = &dir[at(0, c)..][..b as usize];
                    let to_d = &dir[at(0, d)..][..b as usize];
                    let test = |x: f64, y: f64| {
                        let t = (x - y + gap) * (1.0 / 180.0);
                        (t - nearest(t)).abs() <= 1.001e-7
                    };
                    for (k, (xs, ys)) in to_c.chunks(LANE).zip(to_d.chunks(LANE)).enumerate() {
                        let hit = xs.iter().zip(ys).fold(false, |h, (&x, &y)| h | test(x, y));
                        if !hit {
                            continue;
                        }
                        for i in 0..xs.len() {
                            let a = (k * LANE + i) as u8;
                            if !test(xs[i], ys[i]) || self.turn(a, b, c) == 0 || self.turn(a, b, d) == 0 {
                                continue;
                            }
                            let s1 = self.dir(a, b) + self.dir(c, d);
                            let s2 = self.dir(a, c) + self.dir(b, d);
                            let s3 = self.dir(a, d) + self.dir(b, c);
                            if let (Some(k12), Some(k13)) = (whole(s1 - s2), whole(s1 - s3)) {
                                self.l.quads.push(Quad { p: [a, b, c, d], k12, k13 });
                            }
                        }
                    }
                }
            }
        }
    }

    fn scan_equal(&mut self, first: u8) {
        let n = self.n as u8;
        let mut row = vec![];
        for b in 1..n {
            for a in 0..b {
                if self.void(a, b) {
                    continue;
                }
                row.clear(); // points at the same distance from a and b
                for o in (0..n).filter(|&o| o != a && o != b) {
                    if !same(self.len(o, a), self.len(o, b)) {
                        continue;
                    }
                    if o >= first || b >= first {
                        for &p in &row {
                            if !self.void(p, o) {
                                self.l.kites.push(Kite { p, q: o, a, b });
                            }
                        }
                        let k = 2.0 * self.dir(a, b) - self.dir(o, a) - self.dir(o, b);
                        let k = nearest(k / 180.0) as i8;
                        self.l.vees.push(Vee { o, a, b, flat: self.turn(o, a, b) == 0, k });
                    }
                    row.push(o);
                }
            }
        }
        for o in 0..n {
            for a in (0..n).filter(|&a| a != o) {
                row.clear(); // points on the circle around o through a
                for b in (0..n).filter(|&b| b != o && b != a) {
                    if !same(self.len(o, a), self.len(o, b)) {
                        continue;
                    }
                    for &c in &row {
                        if o.max(a).max(b).max(c) < first
                            || self.void(a, b)
                            || self.void(a, c)
                            || self.void(b, c)
                        {
                            continue;
                        }
                        let k = self.dir(o, a) + self.dir(b, c) - self.dir(a, b) - self.dir(a, c);
                        let k = nearest((k - 90.0) / 180.0) as i8;
                        self.l.hubs.push(Hub { o, a, b, c, flat: self.turn(o, b, c) == 0, k });
                    }
                    row.push(b);
                }
            }
        }
    }

    /// Perpendicular pairs, and segments whose squares are in a small ratio.
    fn scan_ratios(&mut self, first: u8) {
        const LANE: usize = 8;
        for v in nvars(first as usize)..nvars(self.n) {
            let [a, b] = PAIR[v - NCONST];
            let dir = self.val[DIR][v];
            let right = |x: f64| ((x - dir).abs() - 90.0).abs() < 1e-5;
            for (k, xs) in self.val[DIR][NCONST..v].chunks(LANE).enumerate() {
                if !xs.iter().fold(false, |h, &x| h | right(x)) {
                    continue;
                }
                for (i, &x) in xs.iter().enumerate().filter(|(_, x)| right(**x)) {
                    let [p, q] = PAIR[k * LANE + i];
                    let two = |i, j| i != j && self.void(i, j);
                    if self.phantoms > 0 && (two(p, a) || two(p, b) || two(q, a) || two(q, b)) {
                        continue;
                    }
                    self.l.crosses.push(Cross { p, q, a, b, positive: x > dir });
                }
            }
            let x = self.val[SQR][v];
            // a multiple of all denominators makes small ratios integers
            let whole = |y: f64| {
                let r = if x >= y { x / y } else { y / x } * 2520.0;
                (r - nearest(r)).abs() < 3e-3
            };
            for (k, ys) in self.val[SQR][NCONST..v].chunks(LANE).enumerate() {
                if !ys.iter().fold(false, |h, &y| h | whole(y)) {
                    continue;
                }
                for (i, &y) in ys.iter().enumerate() {
                    let ratio = if x >= y {
                        small_ratio(x / y, 9)
                    } else {
                        small_ratio(y / x, 9).map(|(p, q)| (q, p))
                    };
                    if let Some((p, q)) = ratio {
                        let [c, d] = PAIR[k * LANE + i];
                        self.l.gauges.push(Gauge { s: [a, b, c, d], p, q });
                    }
                }
            }
        }
    }

    fn scan_similar(&mut self, first: u8) {
        const TOL: f64 = 1e-5;
        let mut fresh = vec![];
        for k in first..self.n as u8 {
            for j in 1..k {
                for i in 0..j {
                    if self.turn(i, j, k) != 0 {
                        fresh.push(self.shape([i, j, k]));
                    }
                }
            }
        }
        fresh.sort_by(|a, b| a.smin.total_cmp(&b.smin));
        let shapes = std::mem::take(&mut self.l.shapes);
        let mut lo = 0;
        for (i, s) in fresh.iter().enumerate() {
            let near = |t: &&Shape| t.smin < s.smin + TOL;
            let alike = |t: &&Shape| (t.smid - s.smid).abs() < TOL;
            for t in fresh[i + 1..].iter().take_while(near).filter(alike) {
                self.add_twins(s, t);
            }
            while lo < shapes.len() && shapes[lo].smin < s.smin - TOL {
                lo += 1;
            }
            for t in shapes[lo..].iter().take_while(near).filter(alike) {
                self.add_twins(s, t);
            }
        }
        // merge, old ones first
        let mut all = Vec::with_capacity(shapes.len() + fresh.len());
        let mut rest = fresh.into_iter().peekable();
        for s in shapes {
            while let Some(t) = rest.next_if(|t| t.smin < s.smin) {
                all.push(t);
            }
            all.push(s);
        }
        all.extend(rest);
        self.l.shapes = all;
    }

    /// A sees B and C from D's line in the ratio DB : DC.
    fn scan_bisector(&mut self, a: u8, t: Triple) {
        if [t.a, t.m, t.b].contains(&a) || self.turn(a, t.a, t.b) == 0 {
            return;
        }
        for [d, b, c] in [[t.m, t.a, t.b], [t.a, t.m, t.b], [t.b, t.a, t.m]] {
            if !same(self.len(a, b) * self.len(d, c), self.len(a, c) * self.len(d, b)) {
                continue;
            }
            if let Some(k) = whole(2.0 * self.dir(a, d) - self.dir(a, b) - self.dir(a, c)) {
                self.l.bisects.push(Bisect { a, b, c, d, k });
            }
        }
    }

    /// Ratios on the new lines, alone and against each other.
    fn scan_triples(&mut self, old: usize) {
        let ratio = |f: &Figure, t: Triple| f.len(t.a, t.m) / f.len(t.m, t.b);
        let ratios: Vec<f64> = self.l.triples.iter().map(|&t| ratio(self, t)).collect();
        for i in old..ratios.len() {
            let t = self.l.triples[i];
            let (r, tt) = (ratios[i], [t.a, t.m, t.b]);
            if let Some((p, q)) = small_ratio(r, 6) {
                self.l.shares.push(Share { t: tt, p, q, upto: 0 });
            }
            for a in 0..self.n as u8 {
                self.scan_bisector(a, t);
            }
            for (j, &s) in ratios[..i].iter().enumerate() {
                for flip in [false, true] {
                    if !same(r, if flip { 1.0 / s } else { s }) {
                        continue;
                    }
                    let u = self.l.triples[j];
                    let u = if flip { [u.b, u.m, u.a] } else { [u.a, u.m, u.b] };
                    self.l.splits.push(Trips { t: tt, u });
                    if (0..3).any(|k| self.void(tt[k], u[k]))
                        || self.turn(t.a, t.b, u[0]) == 0 && self.turn(t.a, t.b, u[2]) == 0
                    {
                        continue;
                    }
                    let d = self.dir(t.a, u[0]);
                    if whole(d - self.dir(t.b, u[2])).is_some()
                        && whole(d - self.dir(t.m, u[1])).is_some()
                    {
                        self.l.thales.push(Trips { t: tt, u });
                    }
                }
            }
        }
    }

    fn scan_powers(&mut self, first: u8, old: usize) {
        struct Item {
            w: f64,
            p: [u8; 4],
            s: i8,
            fresh: bool,
        }
        let n = self.n as u8;
        let mut it = vec![];
        for (v, &w) in self.val[SQR].iter().enumerate().skip(NCONST) {
            let [a, b] = PAIR[v - NCONST];
            if !self.void(a, b) {
                it.push(Item { w, p: [a, b, NONE, NONE], s: 1, fresh: b >= first });
            }
        }
        for (i, t) in self.l.triples.iter().enumerate() {
            for (j, [p, a, b]) in
                [[t.m, t.a, t.b], [t.a, t.m, t.b], [t.b, t.a, t.m]].into_iter().enumerate()
            {
                let w = self.len(p, a) * self.len(p, b);
                for o in 0..n {
                    if o == a || o == b || o == p || !same(self.len(o, a), self.len(o, b)) || self.void(o, p) {
                        continue;
                    }
                    let s = if j == 0 { -1 } else { 1 };
                    it.push(Item { w, p: [p, a, b, o], s, fresh: i >= old || o >= first });
                }
            }
        }
        it.sort_by(|a, b| a.w.total_cmp(&b.w));
        for (i, x) in it.iter().enumerate() {
            for y in it[i + 1..].iter().take_while(|y| same(x.w, y.w)) {
                // two segments are a gauge
                if (x.fresh || y.fresh) && (x.p[2] != NONE || y.p[2] != NONE) {
                    self.l.powers.push(Power { i: x.p, j: y.p, s: x.s * y.s });
                }
            }
        }
    }

    // ---------- facts ----------

    fn same_angles(&self, p: &[u8]) -> Rel {
        self.dirs(&[(1, p[2], p[3]), (-1, p[0], p[1]), (-1, p[6], p[7]), (1, p[4], p[5])], 0)
    }

    /// Relations of a predicate: all of them must hold.
    pub fn relations(&self, g: &Fact) -> Vec<Rel> {
        let p = g.p;
        let more = |from: usize| p[from..g.n as usize].iter();
        match g.pred {
            Pred::Coll => more(2).map(|&q| self.parallel(p[0], p[1], p[0], q)).collect(),
            Pred::Para => vec![self.parallel(p[0], p[1], p[2], p[3])],
            Pred::Perp => vec![self.perp(p[0], p[1], p[2], p[3])],
            Pred::Cong => vec![rel_equal(p[0], p[1], p[2], p[3])],
            Pred::Eqangle => vec![self.same_angles(&p)],
            Pred::Eqratio => vec![rel_ratio(first_eight(&p))],
            Pred::Cyclic => more(3)
                .map(|&q| {
                    let t = [(1, p[2], p[0]), (-1, p[2], p[1]), (-1, q, p[0]), (1, q, p[1])];
                    self.dirs(&t, 0)
                })
                .collect(),
            Pred::Midp => vec![
                self.parallel(p[0], p[1], p[0], p[2]),
                rel_equal(p[0], p[1], p[0], p[2]),
            ],
            Pred::Simtri | Pred::Contri => {
                let [a, b, c, d, e, f, ..] = p;
                let s = self.turn(a, b, c) * self.turn(d, e, f);
                let mut out = vec![
                    self.corner([a, b, c], [d, e, f], s),
                    self.corner([b, c, a], [e, f, d], s),
                    rel_ratio([a, b, b, c, d, e, e, f]),
                ];
                if g.pred == Pred::Contri {
                    out.push(rel_equal(a, b, d, e));
                }
                out
            }
            Pred::Rconst => {
                let [x, y] = g.num.map(|x| x as i32 * x as i32);
                rel_scale(LOG, [p[0], p[1], p[2], p[3]], x, y).into_iter().collect()
            }
            Pred::Aconst => {
                vec![self.dirs(&[(1, p[1], p[2]), (-1, p[1], p[0])], g.num[0] as i32)]
            }
        }
    }

    pub fn given(&mut self, h: &Fact) {
        let mut r = self.relations(h);
        // three points on a line have three equal directions, four on a circle three equal sums
        let p = h.points();
        match h.pred {
            Pred::Coll | Pred::Midp => {
                r.extend(p[2..].iter().map(|&q| self.parallel(p[0], p[1], p[1], q)));
            }
            Pred::Cyclic => r.extend(p[3..].iter().map(|&q| {
                let t = [(1, p[0], p[1]), (1, p[2], q), (-1, p[0], p[2]), (-1, p[1], q)];
                self.dirs(&t, 0)
            })),
            _ => (),
        }
        for r in &r {
            self.add(r, Rule::Given, p, &[]);
        }
    }

    pub fn knows(&self, g: &Fact) -> bool {
        let p = g.p;
        // the most frequent questions, without a list
        match g.pred {
            Pred::Para => return self.implies(&self.parallel(p[0], p[1], p[2], p[3])),
            Pred::Perp => return self.implies(&self.perp(p[0], p[1], p[2], p[3])),
            Pred::Cong => return self.implies(&rel_equal(p[0], p[1], p[2], p[3])),
            Pred::Eqangle => return self.implies(&self.same_angles(&p)),
            Pred::Eqratio => return self.implies(&rel_ratio(first_eight(&p))),
            _ => (),
        }
        let r = self.relations(g);
        !r.is_empty() && r.iter().all(|r| self.implies(r))
    }

    /// The field value of a whole number of half-turns.
    pub fn turns(k: i32) -> Fe {
        fp::int(180 * k as i64)
    }
}
