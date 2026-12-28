//! Numerical diagrams: a random picture that satisfies the constructions of a problem, and the same
//! picture moved a little.

use super::field::{mix, unit};
use super::problem::{Call, Clause, Fact, Pred, Problem, Vec2};
use crate::defs::{DEFINITIONS, Sketch as S};
use std::f64::consts::PI;
use std::ops::{Add, Mul, Sub};

pub fn v2(x: f64, y: f64) -> Vec2 {
    Vec2 { x, y }
}
pub const NOWHERE: Vec2 = Vec2 { x: f64::NAN, y: f64::NAN };

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, b: Vec2) -> Vec2 {
        v2(self.x + b.x, self.y + b.y)
    }
}
impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, b: Vec2) -> Vec2 {
        v2(self.x - b.x, self.y - b.y)
    }
}
impl Mul<f64> for Vec2 {
    type Output = Vec2;
    fn mul(self, k: f64) -> Vec2 {
        v2(self.x * k, self.y * k)
    }
}

impl Vec2 {
    pub fn dot(self, b: Vec2) -> f64 {
        self.x * b.x + self.y * b.y
    }
    pub fn cross(self, b: Vec2) -> f64 {
        self.x * b.y - self.y * b.x
    }
    pub fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn dist(self, b: Vec2) -> f64 {
        (self - b).norm()
    }
    /// The same without overflow, for points from outside.
    pub fn far(self, b: Vec2) -> f64 {
        (self.x - b.x).hypot(self.y - b.y)
    }
    pub fn turn90(self) -> Vec2 {
        v2(-self.y, self.x)
    }
    pub fn arg(self) -> f64 {
        self.y.atan2(self.x)
    }
    pub fn mid(self, b: Vec2) -> Vec2 {
        (self + b) * 0.5
    }
    pub fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

pub fn polar(t: f64) -> Vec2 {
    v2(t.cos(), t.sin())
}

/// x - n y with n the nearest integer to x / y, even in a tie; exact.
pub fn remainder(x: f64, y: f64) -> f64 {
    let mut r = x.abs() % (y + y);
    if r + r > y {
        r -= y;
        if r + r >= y {
            r -= y;
        }
    }
    if x.is_sign_negative() { -r } else { r }
}

/// Curves this close to touching do touch. The square root would turn a rounding error of 1e-16 in
/// the discriminant into an error of 1e-8 in the point.
const TOUCH: f64 = 1e-10;
/// A move that ends the accidents of a picture, but does not change its order.
pub const NEARBY: f64 = 0.004;

fn unif(rng: &mut u64, lo: f64, hi: f64) -> f64 {
    lo + (hi - lo) * unit(rng)
}
fn sign(rng: &mut u64) -> f64 {
    if mix(rng) & 1 == 1 { 1.0 } else { -1.0 }
}
fn in_square(rng: &mut u64) -> Vec2 {
    let y = unif(rng, -1.0, 1.0);
    let x = unif(rng, -1.0, 1.0);
    v2(x, y)
}

/// What a construction leaves open: a curve, or a choice of two places.
#[derive(Clone, Copy)]
pub enum Locus {
    Line(Vec2, Vec2),
    Ray(Vec2, Vec2),
    Circle(Vec2, f64),
    One(Vec2),
    Two(Vec2, Vec2),
}
use Locus::{Circle, Line, One, Ray, Two};

impl Locus {
    pub fn places(&self) -> Option<Places> {
        match *self {
            One(a) => Some(Places { n: 1, at: [a, a] }),
            Two(a, b) => Some(Places { n: 2, at: [a, b] }),
            _ => None,
        }
    }

    pub fn distance(&self, p: Vec2) -> f64 {
        match *self {
            Line(q, u) | Ray(q, u) => u.cross(p - q).abs() / u.norm(),
            Circle(o, r) => (p.dist(o) - r).abs(),
            One(a) => p.dist(a),
            Two(a, b) => p.dist(a).min(p.dist(b)),
        }
    }

    fn nearest(&self, p: Vec2) -> Vec2 {
        match *self {
            Line(q, u) | Ray(q, u) => foot(p, q, q + u),
            Circle(o, r) => o + (p - o) * (r / p.dist(o)),
            One(a) | Two(a, _) => a,
        }
    }

    fn sample(&self, scale: f64, rng: &mut u64) -> Vec2 {
        match *self {
            Line(p, u) => {
                let near = unif(rng, 0.0, 1.0) < 0.6;
                p + u * if near { unif(rng, 0.15, 0.85) } else { unif(rng, -0.8, 1.8) }
            }
            Ray(p, u) => p + u * (unif(rng, 0.2, 1.3) * scale / u.norm()),
            Circle(p, r) => p + polar(unif(rng, 0.0, 2.0 * PI)) * r,
            One(a) | Two(a, _) => a,
        }
    }
}

/// Up to two places.
#[derive(Clone, Copy)]
pub struct Places {
    n: usize,
    at: [Vec2; 2],
}

impl std::ops::Deref for Places {
    type Target = [Vec2];
    fn deref(&self) -> &[Vec2] {
        &self.at[..self.n]
    }
}

impl Places {
    const NONE: Places = Places { n: 0, at: [Vec2 { x: 0.0, y: 0.0 }; 2] };

    fn retain(mut self, f: impl Fn(Vec2) -> bool) -> Places {
        let all = self;
        self.n = 0;
        for &a in all.iter().filter(|a| f(**a)) {
            self.at[self.n] = a;
            self.n += 1;
        }
        self
    }

    /// Number of the place next to p.
    pub fn nearest(&self, p: Vec2) -> usize {
        (self.n > 1 && self.at[1].dist(p) < self.at[0].dist(p)) as usize
    }
}

fn meet_ll(p: Vec2, u: Vec2, q: Vec2, v: Vec2) -> Option<Vec2> {
    let d = u.cross(v);
    if d.abs() < 1e-9 * u.norm() * v.norm() {
        return None;
    }
    Some(p + u * ((q - p).cross(v) / d)).filter(|o| o.finite())
}

fn foot(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let u = b - a;
    a + u * ((p - a).dot(u) / u.dot(u))
}

fn circumcentre(a: Vec2, b: Vec2, c: Vec2) -> Option<Vec2> {
    meet_ll(a.mid(b), (b - a).turn90(), a.mid(c), (c - a).turn90())
}

fn meet(a: &Locus, b: &Locus) -> Places {
    match (*a, *b) {
        (Circle(..), Line(..) | Ray(..)) => meet(b, a),
        (Line(p, u) | Ray(p, u), Line(q, v) | Ray(q, v)) => meet_ll(p, u, q, v)
            .map_or(Places::NONE, |o| Places { n: 1, at: [o, o] }),
        (Line(p, u) | Ray(p, u), Circle(o, r)) => {
            let f = foot(o, p, p + u);
            let h2 = r * r - (f - o).dot(f - o);
            if h2 < -TOUCH * r * r {
                return Places::NONE;
            }
            let w = u * if h2 > TOUCH * r * r { h2.sqrt() / u.norm() } else { 0.0 };
            let line = matches!(a, Line(..));
            Places { n: 2, at: [f + w, f - w] }.retain(|c| line || (c - p).dot(u) > 0.0)
        }
        (Circle(o, r), Circle(q, s)) => {
            let d = q - o;
            let l = d.norm();
            if l < 1e-9 {
                return Places::NONE;
            }
            let t = (l * l + r * r - s * s) / (2.0 * l);
            let h2 = r * r - t * t;
            if h2 < -TOUCH * r * r {
                return Places::NONE;
            }
            let m = o + d * (t / l);
            let w = d.turn90() * if h2 > TOUCH * r * r { h2.sqrt() / l } else { 0.0 };
            Places { n: 2, at: [m + w, m - w] }
        }
        _ => Places::NONE,
    }
}

/// The circle of points that see ab under the directed angle phi.
fn arc(a: Vec2, b: Vec2, phi: f64) -> Option<Locus> {
    let o = meet_ll(a.mid(b), (b - a).turn90(), a, polar((b - a).arg() - phi + PI / 2.0))?;
    Some(Circle(o, o.dist(a)))
}

fn incentre(a: Vec2, b: Vec2, c: Vec2, sa: f64) -> Vec2 {
    let (la, lb, lc) = (sa * b.dist(c), c.dist(a), a.dist(b));
    (a * la + b * lb + c * lc) * (1.0 / (la + lb + lc))
}

/// What one construction does.
pub enum Drawn {
    /// a locus, or places for the single new point
    On(Locus),
    /// all new points are where they belong
    Put,
}

/// Draws one construction; the clause creates its points from number `nold` on.
pub fn call(q: &Call, pts: &mut [Vec2], nold: usize, scale: f64, rng: &mut u64) -> Option<Drawn> {
    let g = q.arg.map(|i| i as usize);
    let narg = q.narg as usize;
    macro_rules! a {
        ($i:expr) => {
            pts[g[$i]]
        };
    }
    macro_rules! put {
        ($($i:expr => $v:expr),* $(,)?) => {{ $( let v = $v; pts[g[$i]] = v; )* }};
    }
    let on = |l| Some(Drawn::On(l));
    let one = |o: Option<Vec2>| o.map(|o| Drawn::On(One(o)));
    let mut w = unif(rng, 0.5, 1.5);
    let mut h = unif(rng, 0.6, 1.6);
    let s = unif(rng, 0.3, 1.0);
    let sketch = q.sketch();
    match sketch {
        S::Free => {
            for i in 0..narg {
                let u = loop {
                    let u = in_square(rng);
                    if u.dot(u) <= 1.0 {
                        break u;
                    }
                };
                put!(i => if nold > 0 { u * scale } else { u });
            }
            if narg == 3 {
                let area = (a!(1) - a!(0)).cross(a!(2) - a!(0)).abs();
                let m = a!(0).dist(a!(1)).max(a!(1).dist(a!(2)).max(a!(2).dist(a!(0))));
                if area < 0.35 * m * m {
                    return None;
                }
            }
            return Some(Drawn::Put);
        }
        S::Quadrangle | S::Eqdia => {
            let l2 = if sketch == S::Eqdia { 2.0 } else { unif(rng, 1.4, 2.6) };
            let p = unif(rng, 0.3, 0.7);
            let r = unif(rng, 0.3, 0.7);
            let v = polar(unif(rng, 0.25, 0.75) * PI);
            put!(0 => v2(-p * 2.0, 0.0), 2 => v2((1.0 - p) * 2.0, 0.0),
                 1 => v * (-r * l2), 3 => v * ((1.0 - r) * l2));
        }
        S::Pentagon => {
            for i in 0..5 {
                let far = unif(rng, 0.8, 1.2);
                let shift = unif(rng, -0.2, 0.2);
                put!(i => polar(2.0 * PI * (i as f64 + shift) / 5.0) * far);
            }
        }
        S::Iso => put!(0 => v2(0.0, h), 1 => v2(-w / 2.0, 0.0), 2 => v2(w / 2.0, 0.0)),
        S::Right => put!(0 => v2(0.0, 0.0), 1 => v2(w, 0.0), 2 => v2(0.0, h)),
        S::Risos => put!(0 => v2(0.0, 0.0), 1 => v2(1.0, 0.0), 2 => v2(0.0, sign(rng))),
        S::Equilateral => {
            put!(0 => v2(0.0, 0.0), 1 => v2(1.0, 0.0), 2 => polar(sign(rng) * PI / 3.0))
        }
        S::Triangle12 => put!(0 => v2(0.0, 0.0), 1 => v2(1.0, 0.0),
                              2 => polar(unif(rng, 0.2, 0.8) * PI) * 2.0),
        S::Trapezoid => put!(0 => v2(unif(rng, -0.4, 0.6), h), 1 => a!(0) + v2(s, 0.0),
                             2 => v2(w + 0.3, 0.0), 3 => v2(0.0, 0.0)),
        S::Eqtrapezoid => put!(0 => v2(-s / 2.0, h), 1 => v2(s / 2.0, h),
                               2 => v2(w, 0.0), 3 => v2(-w, 0.0)),
        S::Rtrapezoid => put!(0 => v2(0.0, h), 1 => v2(s, h),
                              2 => v2(w + 0.3, 0.0), 3 => v2(0.0, 0.0)),
        S::Eqquadrangle => put!(0 => v2(0.0, 0.0), 1 => v2(w, 0.0),
                                2 => a!(1) + polar(unif(rng, 0.3, 0.7) * PI) * h,
                                3 => polar(unif(rng, 0.3, 0.7) * PI) * h),
        S::Rectangle | S::Isquare => {
            if sketch == S::Isquare {
                h = w;
            } else {
                h *= 0.8;
                w += 0.2;
            }
            put!(0 => v2(0.0, 0.0), 1 => v2(w, 0.0), 2 => v2(w, h), 3 => v2(0.0, h));
        }
        S::Square => {
            let v = (a!(1) - a!(0)).turn90() * sign(rng);
            put!(2 => a!(1) + v, 3 => a!(0) + v);
            return Some(Drawn::Put);
        }
        S::Parallelogram => {
            let (u, v) = (a!(0) - a!(1), a!(2) - a!(1));
            if u.cross(v).abs() < 1e-6 * u.norm() * v.norm() {
                return None;
            }
            put!(3 => a!(0) + v);
            return Some(Drawn::Put);
        }
        S::Shift => {
            put!(0 => a!(1) + a!(2) - a!(3));
            return Some(Drawn::Put);
        }
        S::Eqtriangle => {
            let v = (a!(2) - a!(1)).turn90() * (3f64.sqrt() / 2.0);
            return on(Two(a!(1).mid(a!(2)) + v, a!(1).mid(a!(2)) - v));
        }
        S::Nsquare => return on(One(a!(1) - (a!(2) - a!(1)).turn90())),
        S::Psquare => return on(One(a!(1) + (a!(2) - a!(1)).turn90())),

        S::Line => return on(Line(a!(1), a!(2) - a!(1))),
        S::Opline => return on(Ray(a!(1), a!(1) - a!(2))),
        S::Pline => return on(Line(a!(1), a!(3) - a!(2))),
        S::Tline => return on(Line(a!(1), (a!(3) - a!(2)).turn90())),
        S::TangentAt => return on(Line(a!(1), (a!(2) - a!(1)).turn90())),
        S::Bline => return on(Line(a!(1).mid(a!(2)), (a!(2) - a!(1)).turn90())),
        S::Aline => {
            let t = (a!(2) - a!(1)).arg() - ((a!(5) - a!(4)).arg() - (a!(3) - a!(4)).arg());
            return on(Ray(a!(1), polar(t) * scale));
        }
        S::Bisector => {
            let (u, v) = (a!(1) - a!(2), a!(3) - a!(2));
            return on(Ray(a!(2), (u * (1.0 / u.norm()) + v * (1.0 / v.norm())) * (scale / 2.0)));
        }
        S::Amirror => {
            let t = 2.0 * (a!(3) - a!(2)).arg() - (a!(1) - a!(2)).arg();
            return on(Ray(a!(2), polar(t) * scale));
        }
        S::Sangle => {
            let t = (a!(0) - a!(1)).arg() + q.num as f64 * PI / 180.0;
            return on(Ray(a!(1), polar(t) * scale));
        }
        S::Circle => return on(Circle(a!(1), a!(1).dist(a!(2)))),
        S::Dia => return on(Circle(a!(1).mid(a!(2)), a!(1).dist(a!(2)) / 2.0)),
        S::Circum => {
            let o = circumcentre(a!(1), a!(2), a!(3))?;
            return on(Circle(o, o.dist(a!(1))));
        }
        S::Eqdistance => return on(Circle(a!(1), a!(2).dist(a!(3)))),
        S::Apollonius => {
            // XA : XC = EF : GH
            let t = a!(3).dist(a!(4)) / a!(5).dist(a!(6));
            return on(if (t - 1.0).abs() < 1e-9 {
                Line(a!(1).mid(a!(2)), (a!(2) - a!(1)).turn90())
            } else {
                Circle(
                    (a!(1) - a!(2) * (t * t)) * (1.0 / (1.0 - t * t)),
                    t * a!(1).dist(a!(2)) / (1.0 - t * t).abs(),
                )
            });
        }
        S::Aline2 => {
            let phi = (a!(5) - a!(4)).arg() - (a!(3) - a!(4)).arg();
            return on(arc(a!(1), a!(2), phi)?);
        }
        S::Eqangle3 => {
            let phi = (a!(5) - a!(3)).arg() - (a!(4) - a!(3)).arg();
            return on(arc(a!(1), a!(2), phi)?);
        }
        S::Eqangle2 => {
            let t = unif(rng, 0.05, 0.95) * PI;
            let (u, v) = ((a!(2) - a!(1)).arg() + t, (a!(2) - a!(3)).arg() - t);
            return one(meet_ll(a!(1), polar(u), a!(3), polar(v)));
        }

        S::Midpoint => return on(One(a!(1).mid(a!(2)))),
        S::Mirror => return on(One(a!(2) * 2.0 - a!(1))),
        S::Reflect => return on(One(foot(a!(1), a!(2), a!(3)) * 2.0 - a!(1))),
        S::Foot => return on(One(foot(a!(1), a!(2), a!(3)))),
        S::Circumcentre => return one(circumcentre(a!(1), a!(2), a!(3))),
        S::Orthocentre => {
            let (a, b, c) = (a!(1), a!(2), a!(3));
            let h = meet_ll(a, (c - b).turn90(), b, (a - c).turn90());
            return on(One(h.unwrap_or(a)));
        }
        S::Incentre => return on(One(incentre(a!(1), a!(2), a!(3), 1.0))),
        S::Excentre => return on(One(incentre(a!(1), a!(2), a!(3), -1.0))),
        S::Incentre2 | S::Excentre2 => {
            let (a, b, c) = (a!(4), a!(5), a!(6));
            let o = incentre(a, b, c, if sketch == S::Incentre2 { 1.0 } else { -1.0 });
            put!(0 => foot(o, b, c), 1 => foot(o, c, a), 2 => foot(o, a, b), 3 => o);
            return Some(Drawn::Put);
        }
        S::Centroid | S::Ninepoints => {
            let (a, b, c) = (a!(4), a!(5), a!(6));
            put!(0 => b.mid(c), 1 => c.mid(a), 2 => a.mid(b));
            put!(3 => if sketch == S::Centroid {
                (a + b + c) * (1.0 / 3.0)
            } else {
                circumcentre(a!(0), a!(1), a!(2))?
            });
            return Some(Drawn::Put);
        }

        S::Ll => return one(meet_ll(a!(1), a!(2) - a!(1), a!(3), a!(4) - a!(3))),
        S::Lp => return one(meet_ll(a!(1), a!(2) - a!(1), a!(3), a!(5) - a!(4))),
        S::Lt => return one(meet_ll(a!(1), a!(2) - a!(1), a!(3), (a!(5) - a!(4)).turn90())),
        S::Pp => return one(meet_ll(a!(1), a!(3) - a!(2), a!(4), a!(6) - a!(5))),
        S::Tt => {
            let (u, v) = ((a!(3) - a!(2)).turn90(), (a!(6) - a!(5)).turn90());
            return one(meet_ll(a!(1), u, a!(4), v));
        }
        S::Lc => return on(One(foot(a!(2), a!(1), a!(3)) * 2.0 - a!(3))),
        S::Cc => return on(One(foot(a!(3), a!(1), a!(2)) * 2.0 - a!(3))),

        S::Trisegment => {
            let (a, b) = (a!(2), a!(3));
            put!(0 => a * (2.0 / 3.0) + b * (1.0 / 3.0), 1 => a * (1.0 / 3.0) + b * (2.0 / 3.0));
            return Some(Drawn::Put);
        }
        S::Trisect => {
            let (a, b, c) = (a!(2), a!(3), a!(4));
            let a0 = (a - b).arg();
            let d = remainder((c - b).arg() - a0, 2.0 * PI);
            let u = meet_ll(b, polar(a0 + d / 3.0), a, c - a)?;
            let v = meet_ll(b, polar(a0 + 2.0 * d / 3.0), a, c - a)?;
            put!(0 => u, 1 => v);
            return Some(Drawn::Put);
        }
        S::Tangent => {
            let (a, o) = (a!(2), a!(3));
            let two = meet(&Circle(o, o.dist(a!(4))), &Circle(a.mid(o), a.dist(o) / 2.0));
            if two.len() != 2 || two[0].dist(two[1]) < 1e-3 * scale {
                return None;
            }
            let k = (mix(rng) & 1) as usize;
            put!(0 => two[k], 1 => two[1 - k]);
            return Some(Drawn::Put);
        }
        S::Cctangent0 | S::Cctangent => {
            let four = sketch == S::Cctangent;
            let b = if four { 4 } else { 2 };
            let (c1, c2) = (a!(b), a!(b + 2));
            let d = c2 - c1;
            let (r1, r2, l) = (c1.dist(a!(b + 1)), c2.dist(a!(b + 3)), d.norm());
            if (r1 - r2).abs() >= l {
                return None;
            }
            let al = ((r1 - r2) / l).acos();
            let sg = sign(rng);
            let (u, v) = (polar(d.arg() + sg * al), polar(d.arg() - sg * al));
            put!(0 => c1 + u * r1, 1 => c2 + u * r2);
            if four {
                put!(2 => c1 + v * r1, 3 => c2 + v * r2);
            }
            return Some(Drawn::Put);
        }
        S::ThreePEq => {
            let (a, b, c) = (a!(3), a!(4), a!(5));
            let o = b + (c - b) * unif(rng, -0.5, 1.5);
            let u = meet_ll(a, b - a, o * 2.0 - a, c - a)?;
            put!(2 => o, 0 => u, 1 => o * 2.0 - u);
            return Some(Drawn::Put);
        }
        S::TwoLOneC => {
            let (a, b, c, o) = (a!(4), a!(5), a!(6), a!(7));
            let r = o.dist(a);
            let (u, v) = (a - c, b - c);
            let bis = u * (1.0 / u.norm()) + v * (sign(rng) / v.norm());
            let bis = bis * (1.0 / bis.norm());
            let k = bis.cross(u).abs() / u.norm();
            let sg = sign(rng);
            // |c + t bis - o| = R - sg k t
            let e = c - o;
            let (qa, qb, qc) =
                (1.0 - k * k, 2.0 * (e.dot(bis) + sg * r * k), e.dot(e) - r * r);
            let disc = qb * qb - 4.0 * qa * qc;
            if disc < 0.0 {
                return None;
            }
            let t = (-qb + sign(rng) * disc.sqrt()) / (2.0 * qa);
            if t.abs() < 1e-3 * r {
                return None;
            }
            let i = c + bis * t;
            let n = i - o;
            if n.norm() < 1e-6 * r {
                return None;
            }
            let n = n * (r / n.norm());
            let (z1, z2, rho) = (o + n, o - n, (k * t).abs());
            let first = (z1.dist(i) - rho).abs() < (z2.dist(i) - rho).abs();
            put!(0 => foot(i, a, c), 1 => foot(i, b, c), 2 => if first { z1 } else { z2 }, 3 => i);
            return Some(Drawn::Put);
        }
        S::E5128 => {
            let (y, d) = (a!(2).mid(a!(3)), a!(5));
            let two = meet(&Line(d, y - d), &Circle(a!(4), a!(4).dist(a!(3))));
            if two.len() != 2 {
                return None;
            }
            put!(1 => y, 0 => if two[0].dist(d) > two[1].dist(d) { two[0] } else { two[1] });
            return Some(Drawn::Put);
        }
    }
    // a shape of its own, turned and put anywhere
    let r = polar(unif(rng, 0.0, 2.0 * PI));
    let flip = sign(rng);
    let at = if nold > 0 { in_square(rng) * scale } else { v2(0.0, 0.0) };
    for i in 0..narg {
        let p = v2(a!(i).x, flip * a!(i).y);
        let turned = v2(p.x * r.x - p.y * r.y, p.x * r.y + p.y * r.x);
        put!(i => at + turned * if nold > 0 { scale } else { 1.0 });
    }
    Some(Drawn::Put)
}

/// Where the loci of a clause meet, at most in two places.
pub fn meeting(l: &[Locus], scale: f64) -> Places {
    let near = |l: &Locus, p: Vec2| l.distance(p) < 1e-8 * scale;
    let found = match (l, l[0].places()) {
        ([_], p) => p.unwrap_or(Places::NONE),
        ([_, b, ..], Some(p)) => p.retain(|x| near(b, x)),
        ([a, b, ..], None) => match b.places() {
            Some(p) => p.retain(|x| near(a, x)),
            None => meet(a, b),
        },
        ([], _) => Places::NONE,
    };
    found.retain(|p| p.finite() && l.iter().skip(2).all(|l| near(l, p)))
}

/// The same for a new point: it may only lie on those of the points `old` that `twins` names.
fn places(l: &[Locus], old: &[Vec2], scale: f64, twins: u64) -> Places {
    let apart = |x: Vec2| {
        old.iter().enumerate().all(|(j, &p)| twins >> j & 1 == 1 || x.dist(p) > 1e-6 * scale)
    };
    meeting(l, scale).retain(apart)
}

pub fn size(pts: &[Vec2]) -> f64 {
    let s = pairs(pts).fold(0.0, |s: f64, (a, b)| s.max(a.dist(b)));
    if s == 0.0 { 1.0 } else { s }
}

fn pairs(pts: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    pts.iter().enumerate().flat_map(|(i, &a)| pts[..i].iter().map(move |&b| (a, b)))
}

/// The loci of a clause; `Put` if a construction places the points itself, None if there is nothing.
pub enum Curves {
    Loci([Locus; 4], usize),
    Put,
}

pub fn curves(c: &Clause, pts: &mut [Vec2], scale: f64, rng: &mut u64) -> Option<Curves> {
    let mut l = [One(NOWHERE); 4];
    for (l, q) in l.iter_mut().zip(c.calls()) {
        match call(q, pts, c.first as usize, scale, rng)? {
            Drawn::On(x) => *l = x,
            Drawn::Put => return Some(Curves::Put),
        }
    }
    Some(Curves::Loci(l, c.ncall as usize))
}

fn place(c: &Clause, pts: &mut [Vec2], rng: &mut u64, twins: u64) -> bool {
    let first = c.first as usize;
    if let Some(at) = &c.fixed {
        pts[c.points()].copy_from_slice(at);
        return true;
    }
    let scale = size(&pts[..first]);
    match curves(c, pts, scale, rng) {
        None => false,
        Some(Curves::Put) => c.ncall == 1,
        Some(Curves::Loci(l, 1)) if l[0].places().is_none() => {
            pts[first] = l[0].sample(scale, rng);
            pts[first].finite()
        }
        Some(Curves::Loci(l, n)) => {
            let at = places(&l[..n], &pts[..first], scale, twins);
            if at.is_empty() {
                return false;
            }
            let at = at[(mix(rng) % at.len() as u64) as usize];
            if at.norm() > 1e4 {
                return false;
            }
            pts[first] = at;
            true
        }
    }
}

/// Draws the points of one clause; `pts` has room for them.
pub fn clause(c: &Clause, pts: &mut [Vec2], rng: &mut u64) -> bool {
    place(c, pts, rng, 0)
}

fn quality(pts: &[Vec2]) -> f64 {
    let (lo, hi) = pairs(pts).fold((1e300f64, 0f64), |(lo, hi), (a, b)| {
        let d = a.dist(b);
        (lo.min(d), hi.max(d))
    });
    if pts.len() < 2 { 1.0 } else { lo / hi }
}

fn zero180(x: f64, tol: f64) -> bool {
    remainder(x, 180.0).abs() < tol * 60.0
}

/// Whether a fact is true on a picture.
pub fn holds(f: &Fact, pts: &[Vec2], tol: f64) -> bool {
    let p = f.p.map(|i| pts.get(i as usize).copied().unwrap_or(NOWHERE));
    let d = |i: usize, j: usize| p[i].dist(p[j]);
    // directed angle from line ab to line cd, in degrees modulo 180
    let between = |a: usize, b: usize, c: usize, e: usize| {
        let (u, v) = (p[b] - p[a], p[e] - p[c]);
        u.cross(v).atan2(u.dot(v)) * 180.0 / PI
    };
    let n = f.n as usize;
    match f.pred {
        Pred::Coll => (2..n).all(|i| zero180(between(0, 1, 0, i), tol)),
        Pred::Para => zero180(between(0, 1, 2, 3), tol),
        Pred::Perp => zero180(between(0, 1, 2, 3) - 90.0, tol),
        Pred::Cong => (d(0, 1) - d(2, 3)).abs() < tol * (d(0, 1) + d(2, 3)),
        Pred::Eqangle => zero180(between(0, 1, 2, 3) - between(4, 5, 6, 7), tol),
        Pred::Eqratio => {
            let (x, y) = (d(0, 1) * d(6, 7), d(2, 3) * d(4, 5));
            (x - y).abs() < tol * (x + y)
        }
        Pred::Cyclic => {
            (3..n).all(|i| zero180(between(2, 0, 2, 1) - between(i, 0, i, 1), tol))
        }
        Pred::Midp => {
            zero180(between(0, 1, 0, 2), tol) && (d(0, 1) - d(0, 2)).abs() < tol * d(1, 2)
        }
        Pred::Simtri | Pred::Contri => {
            let (a, b, c) = (d(0, 1) / d(3, 4), d(1, 2) / d(4, 5), d(2, 0) / d(5, 3));
            !(f.pred == Pred::Contri && (a - 1.0).abs() > tol)
                && (a - b).abs() < tol * a
                && (b - c).abs() < tol * b
        }
        Pred::Rconst => {
            let (x, y) = (d(0, 1) * f.num[1] as f64, d(2, 3) * f.num[0] as f64);
            (x - y).abs() < tol * d(0, 1) * f.num[1] as f64
        }
        Pred::Aconst => zero180(between(1, 0, 1, 2) - f.num[0] as f64, tol),
    }
}

/// A picture in which points may coincide, if they cannot help it.
pub fn loose(p: &Problem, rng: &mut u64, tries: usize, wanted: usize) -> Option<Vec<Vec2>> {
    let mut pts = vec![Vec2::default(); p.npt()];
    let (mut best, mut top, mut found) = (None, 1e-3, 0);
    for _ in 0..tries {
        if found == wanted {
            break;
        }
        if !p.clauses.iter().all(|c| place(c, &mut pts, rng, u64::MAX)) {
            continue;
        }
        let scale = size(&pts);
        let mut apart: Vec<Vec2> = vec![];
        for &x in &pts {
            if apart.iter().all(|a| a.dist(x) > 1e-9 * scale) {
                apart.push(x);
            }
        }
        let q = quality(&apart);
        if q > top {
            top = q;
            found += 1;
            best = Some(pts.clone());
        }
    }
    best
}

/// The best of `wanted` random pictures on which the goal, if there is one, holds.
pub fn problem(p: &Problem, rng: &mut u64, tries: usize, wanted: usize) -> Option<Vec<Vec2>> {
    let mut pts = vec![Vec2::default(); p.npt()];
    let mut best = vec![];
    let (mut top, mut found) = (0.0, 0);
    let given = p.clauses.iter().any(|c| c.fixed.is_some());
    for _ in 0..tries {
        if found == wanted {
            break;
        }
        if !p.clauses.iter().all(|c| clause(c, &mut pts, rng))
            || p.goal.as_ref().is_some_and(|g| !holds(g, &pts, 1e-7))
        {
            continue;
        }
        let q = quality(&pts);
        if q < 1e-3 && !given {
            continue;
        }
        if found == 0 || q > top {
            top = q;
            best.clone_from(&pts);
        }
        found += 1;
    }
    if found == 0 {
        return None;
    }
    // turn the picture so that no direction sits at the wrap-around 0 = 180 degrees
    let r = polar(unif(rng, 0.0, 2.0 * PI));
    let scale = pairs(&best).fold(0.0, |s: f64, (a, b)| s.max(a.dist(b)));
    for x in &mut best {
        let q = *x * (1.0 / scale);
        *x = v2(q.x * r.x - q.y * r.y, q.x * r.y + q.y * r.x);
    }
    Some(best)
}

// ---------- the same figure, moved a little ----------

const MOVERS: usize = 16;
const MISSES: usize = 40;

/// How far a picture is from the facts of a clause: polynomials that vanish when they hold.
fn misses(facts: &[Fact], pts: &[Vec2], out: &mut Vec<f64>) {
    let turn = |u: Vec2, v: Vec2| v2(u.dot(v), u.cross(v));
    out.clear();
    for h in facts {
        if out.len() + 8 > MISSES {
            break;
        }
        let s = |i: usize, j: usize| pts[h.p[j] as usize] - pts[h.p[i] as usize];
        let q = |i, j| s(i, j).dot(s(i, j));
        let n = h.n as usize;
        match h.pred {
            Pred::Coll => out.extend((2..n).map(|i| s(0, 1).cross(s(0, i)))),
            Pred::Para => out.push(s(0, 1).cross(s(2, 3))),
            Pred::Perp => out.push(s(0, 1).dot(s(2, 3))),
            Pred::Cong => out.push(q(0, 1) - q(2, 3)),
            Pred::Eqangle => {
                out.push(turn(s(0, 1), s(2, 3)).cross(turn(s(4, 5), s(6, 7))));
            }
            Pred::Eqratio => out.push(q(0, 1) * q(6, 7) - q(2, 3) * q(4, 5)),
            Pred::Cyclic => {
                let at = |i| turn(s(2, 0), s(2, 1)).cross(turn(s(i, 0), s(i, 1)));
                out.extend((3..n).map(at));
            }
            Pred::Midp => out.extend([s(0, 1).cross(s(0, 2)), q(0, 1) - q(0, 2)]),
            Pred::Simtri | Pred::Contri => {
                if h.pred == Pred::Contri {
                    out.push(q(0, 1) - q(3, 4));
                }
                out.push(q(0, 1) * q(4, 5) - q(1, 2) * q(3, 4));
                out.push(q(1, 2) * q(5, 3) - q(2, 0) * q(4, 5));
            }
            Pred::Rconst => {
                let (a, b) = (h.num[0] as f64, h.num[1] as f64);
                out.push(q(0, 1) * b * b - q(2, 3) * a * a);
            }
            Pred::Aconst => {
                let to = polar(h.num[0] as f64 * PI / 180.0);
                out.push(turn(s(1, 0), s(1, 2)).cross(to));
            }
        }
    }
}

/// The equations of a clause at a picture, scaled to unit gradients: j dx = -r.
struct Linear {
    r: Vec<f64>,
    j: Vec<[f64; MOVERS]>,
    nx: usize,
}

fn linearise(p: &Problem, k: usize, pts: &mut [Vec2]) -> Linear {
    let c = &p.clauses[k];
    let facts: Vec<Fact> = p.facts(k).collect();
    let (mut r, mut hi, mut lo) = (vec![], vec![], vec![]);
    misses(&facts, pts, &mut r);
    let nx = 2 * c.npt as usize;
    let mut j = vec![[0.0; MOVERS]; r.len()];
    for x in 0..nx {
        let q = c.first as usize + x / 2;
        let was = pts[q];
        let d = 1e-6;
        let step = if x & 1 == 1 { v2(0.0, d) } else { v2(d, 0.0) };
        pts[q] = was + step;
        misses(&facts, pts, &mut hi);
        pts[q] = was - step;
        misses(&facts, pts, &mut lo);
        pts[q] = was;
        for (row, (h, l)) in j.iter_mut().zip(hi.iter().zip(&lo)) {
            row[x] = (h - l) / (2.0 * d);
        }
    }
    for (row, r) in j.iter_mut().zip(&mut r) {
        let g: f64 = row.iter().map(|x| x * x).sum();
        let g = if g > 1e-20 { 1.0 / g.sqrt() } else { 0.0 };
        row.iter_mut().for_each(|x| *x *= g);
        *r *= g;
    }
    Linear { r, j, nx }
}

/// In how many ways the points of clause k can move while the points before them stay.
pub fn freedom(p: &Problem, k: usize, pts: &[Vec2]) -> usize {
    let Linear { mut j, nx, .. } = linearise(p, k, &mut pts.to_vec());
    let mut rank = 0;
    for x in 0..nx {
        let Some(top) =
            (rank..j.len()).reduce(|t, i| if j[i][x].abs() > j[t][x].abs() { i } else { t })
        else {
            break;
        };
        if j[top][x].abs() < 1e-6 {
            continue;
        }
        j.swap(top, rank);
        let lead = j[rank];
        for row in &mut j[rank + 1..] {
            let m = row[x] / lead[x];
            for a in x..nx {
                row[a] -= m * lead[a];
            }
        }
        rank += 1;
    }
    nx - rank
}

/// Moves the points of clause k, as little as possible, to where its facts hold: Newton's method.
pub fn pull(p: &Problem, k: usize, pts: &mut [Vec2]) -> bool {
    let first = p.clauses[k].first as usize;
    for round in 0..40 {
        let Linear { r, j, nx } = linearise(p, k, pts);
        if r.is_empty() {
            return true;
        }
        let mut a = [[0.0; MOVERS + 1]; MOVERS];
        for (row, r) in j.iter().zip(&r) {
            for x in 0..nx {
                for y in 0..nx {
                    a[x][y] += row[x] * row[y];
                }
                a[x][nx] -= row[x] * r;
            }
        }
        for (x, row) in a.iter_mut().enumerate().take(nx) {
            row[x] += 1e-12; // what the facts leave free stays
        }
        for x in 0..nx {
            // the matrix is positive definite: no pivoting
            if a[x][x].is_nan() || a[x][x] <= 0.0 {
                return false;
            }
            let lead = a[x];
            for y in (0..nx).filter(|&y| y != x) {
                let m = a[y][x] / lead[x];
                for i in x..=nx {
                    a[y][i] -= m * lead[i];
                }
            }
        }
        let mut step: f64 = 0.0;
        for x in 0..nx {
            let d = a[x][nx] / a[x][x];
            let q = &mut pts[first + x / 2];
            *(if x & 1 == 1 { &mut q.y } else { &mut q.x }) += d;
            step = step.max(d.abs());
        }
        if !step.is_finite() || step > 10.0 {
            return false;
        }
        if step < 1e-15 || (step < 1e-12 && round > 6) {
            return true;
        }
    }
    false
}

/// Puts the points of clause k back on their loci, as near as possible to where they are. Where two
/// places are possible, the nearer one has to be clearly nearer.
fn follow(p: &Problem, k: usize, pts: &mut [Vec2], twins: u64, rng: &mut u64) -> bool {
    let c = &p.clauses[k];
    let first = c.first as usize;
    if c.npt > 1 {
        return pull(p, k, pts);
    }
    let scale = size(&pts[..first]);
    let was = pts[first];
    // this one draws a random point of a curve that is no line or circle
    let odd = c.calls().iter().position(|q| q.sketch() == S::Eqangle2);
    let mut some = c.clone();
    some.ncall = odd.map_or(c.ncall, |i| i as u8);
    match curves(&some, pts, scale, rng) {
        None => false,
        Some(Curves::Loci(l, n)) if odd.is_none() => {
            if n == 1 && l[0].places().is_none() {
                pts[first] = l[0].nearest(was);
                return true;
            }
            let at = places(&l[..n], &pts[..first], scale, twins);
            if at.is_empty() {
                return false;
            }
            let best = at[at.nearest(was)];
            if at.iter().any(|x| x.dist(best) > 1e-6 * scale && x.dist(was) < 2.0 * best.dist(was))
            {
                return false;
            }
            pts[first] = best;
            true
        }
        _ => {
            pts[first] = was;
            pull(p, k, pts)
        }
    }
}

/// The same figure, moved a little: every point takes small steps in a direction of its own, and
/// goes back to where its construction wants it. That keeps the choice where a construction has two
/// solutions. The picture has size about 1; `far` is the length of the way, halved until it works.
pub fn near(p: &Problem, from: &[Vec2], mut far: f64, rng: &mut u64) -> Option<Vec<Vec2>> {
    const STEPS: usize = 12;
    // two names for one point are allowed if they were there before
    let twin = |j: usize| {
        let same = |i: &usize| from[*i].dist(from[j]) < 1e-7;
        (0..j).filter(same).fold(0u64, |m, i| m | 1 << i)
    };
    let twins: Vec<u64> = (0..p.npt()).map(twin).collect();
    'again: for _ in 0..10 {
        let way: Vec<Vec2> =
            from.iter().map(|_| in_square(rng) * (far / STEPS as f64)).collect();
        let mut to = from.to_vec();
        far /= 2.0;
        for _ in 0..STEPS {
            for (k, c) in p.clauses.iter().enumerate() {
                let mut was = [Vec2::default(); 8];
                for (w, i) in was.iter_mut().zip(c.points()) {
                    *w = to[i];
                    to[i] = to[i] + way[i];
                }
                let ok = follow(p, k, &mut to, twins[c.first as usize], rng)
                    && was.iter().zip(c.points()).all(|(w, i)| to[i].dist(*w) < 0.2 * w.norm().max(1.0));
                if !ok {
                    continue 'again;
                }
            }
        }
        return Some(to);
    }
    None
}

// ---------- a picture from outside ----------

/// The largest distance; but one point far away, where lines meet that are almost parallel, does
/// not make the rest of the figure small.
fn extent(at: &[Vec2]) -> f64 {
    let mut d: Vec<f64> = pairs(at).map(|(a, b)| a.far(b)).collect();
    d.sort_by(f64::total_cmp);
    d.last().map_or(0.0, |&m| m.min(5.0 * d[d.len() / 2]))
}

/// Gives a picture size one and directions that keep away from 0 = 180 degrees.
pub fn upright(at: &mut [Vec2], rng: &mut u64) {
    const DEG: f64 = 180.0 / PI;
    let size = extent(at);
    let (mut best, mut turn) = (-1.0, 0.0);
    let way: Vec<f64> = pairs(at)
        .filter(|(a, b)| a.far(*b) > 1e-9 * size)
        .map(|(a, b)| (a - b).arg() * DEG)
        .collect();
    for _ in 0..24 {
        let t = unit(rng) * 180.0;
        let least = way.iter().fold(180f64, |m, w| m.min(remainder(w + t, 180.0).abs()));
        if least > best {
            best = least;
            turn = t / DEG;
        }
    }
    let size = if size > 0.0 { size } else { 1.0 };
    let (c, s, o) = (turn.cos() / size, turn.sin() / size, at[0]);
    for p in at {
        let q = *p - o;
        *p = v2(q.x * c - q.y * s, q.x * s + q.y * c);
    }
}

/// A clause that stands on nothing: all its arguments are new.
pub fn own_shape(c: &Clause) -> bool {
    c.ncall == 1 && c.calls[0].narg == c.npt
}

/// Whether a clause leaves its points free.
pub fn states_nothing(c: &Clause) -> bool {
    c.ncall == 1 && DEFINITIONS[c.calls[0].def as usize].facts.is_empty()
}

