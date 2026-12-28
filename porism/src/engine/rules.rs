//! The rules. Each one looks at candidate facts from the diagram, asks the systems which sides of a
//! theorem already follow, and adds the other side.

use super::field::{self as fp, Fe};
use super::figure::{Figure, NONE, Rule, Triple, Trips, USE_SINES, USE_SQUARES, rel_equal, rel_ratio, rel_scale, var};
use super::problem::Fact;
use super::sketch::remainder;
use super::system::{DIR, LEN, LOG, NSYS, Rel, SQR};
use std::mem::take;

/// Goes through a list of candidates; those for which the body returns true are done with.
macro_rules! sift {
    ($f:ident . $list:ident, |$x:ident| $body:block) => {
        let mut list = take(&mut $f.l.$list);
        let mut i = 0;
        while i < list.len() {
            let $x = list[i];
            let done: bool = (|| $body)();
            if done {
                list.swap_remove(i);
            } else {
                i += 1;
            }
        }
        $f.l.$list = list;
    };
}

fn twice(a: Fe) -> Fe {
    fp::add(a, a)
}

fn rel(sys: usize, terms: &[(i16, i32)]) -> Rel {
    let mut r = Rel::new(sys);
    terms.iter().for_each(|&(v, c)| r.put(v, c));
    r
}

/// AM + MB = AB
fn parts(t: Triple) -> Rel {
    rel(LEN, &[(var(t.a, t.m), 1), (var(t.m, t.b), 1), (var(t.a, t.b), -1)])
}

/// PA^2 - PB^2 = QA^2 - QB^2
fn squares(p: u8, q: u8, a: u8, b: u8) -> Rel {
    rel(SQR, &[(var(p, a), 1), (var(p, b), -1), (var(q, a), -1), (var(q, b), 1)])
}

/// M divides AB as p : q. For every point X,
/// (p + q)^2 XM^2 = q (p + q) XA^2 + p (p + q) XB^2 - p q AB^2.
fn stewart([a, m, b]: [u8; 3], x: u8, p: i32, q: i32) -> Rel {
    let o = p + q;
    let t = [(var(x, m), o * o), (var(x, a), -q * o), (var(x, b), -p * o), (var(a, b), p * q)];
    rel(SQR, &t)
}

fn put_power(r: &mut Rel, i: [u8; 4], sign: i32) {
    if i[2] == NONE {
        r.put(var(i[0], i[1]), if r.sys as usize == SQR { sign } else { 2 * sign });
    } else if r.sys as usize == SQR {
        r.put(var(i[0], i[3]), sign);
        r.put(var(i[3], i[1]), -sign);
    } else {
        r.put(var(i[0], i[1]), sign);
        r.put(var(i[0], i[2]), sign);
    }
}

impl Figure {
    pub fn on_line(&self, a: u8, b: u8, c: u8) -> bool {
        let d = self.d(a, b);
        d == self.d(a, c) && d == self.d(b, c)
    }

    pub fn coll(&self, a: u8, b: u8, c: u8) -> Rel {
        self.parallel(a, b, a, c)
    }

    fn square(&self, i: u8, j: u8) -> Fe {
        if i == j { 0 } else { self.x(SQR, i, j) }
    }

    // ---------- lines, circles, isosceles triangles ----------

    fn rule_line(&mut self) {
        for i in 0..self.l.triples.len() {
            let t = self.l.triples[i];
            if t.ok != 0 {
                continue;
            }
            let (a, m, b) = (t.a, t.m, t.b);
            let (am, mb, ab) = (self.d(a, m), self.d(m, b), self.d(a, b));
            let (p, q, r) = match (am == ab, mb == ab, am == mb) {
                (true, true, _) => {
                    self.l.triples[i].ok = 1;
                    continue;
                }
                (true, ..) => (a, m, b),
                (_, true, _) => (b, m, a),
                (.., true) => (m, a, b),
                _ => {
                    let s = parts(t);
                    if self.implies(&s) {
                        let c = self.coll(a, m, b);
                        self.add(&c, Rule::Straight, &[a, m, b], &[s]);
                    }
                    continue;
                }
            };
            let c = self.parallel(q, r, p, q);
            self.derive(&c, Rule::Line, &[p, q, r], |f| vec![f.coll(p, q, r)]);
        }
    }

    /// angle ACB = angle ADB, hence angle BAC = angle BDC
    fn add_circle(&mut self, a: u8, b: u8, c: u8, d: u8) {
        let r = self.corner([a, b, c], [d, b, c], 1);
        self.derive(&r, Rule::Circle, &[a, b, c, d], |f| vec![f.corner([c, a, b], [d, a, b], 1)]);
    }

    fn rule_circle(&mut self) {
        sift!(self.quads, |x| {
            let [a, b, c, d] = x.p;
            let s1 = fp::add(self.d(a, b), self.d(c, d));
            let s2 = fp::add(self.d(a, c), self.d(b, d));
            let s3 = fp::add(self.d(a, d), self.d(b, c));
            let (k12, k13) = (x.k12 as i32, x.k13 as i32);
            let e12 = fp::sub(s1, s2) == Figure::turns(k12);
            let e13 = fp::sub(s1, s3) == Figure::turns(k13);
            let e23 = fp::sub(s2, s3) == Figure::turns(k13 - k12);
            match (e12, e13, e23) {
                (true, true, true) => return true,
                (_, _, true) => self.add_circle(a, b, c, d),
                (true, ..) => self.add_circle(b, c, a, d),
                (_, true, _) => self.add_circle(b, d, a, c),
                _ => (),
            }
            false
        });
    }

    fn base_angles(&self, o: u8, a: u8, b: u8) -> Rel {
        self.dirs(&[(2, a, b), (-1, o, a), (-1, o, b)], 0)
    }

    fn to_centre(&self, o: u8, a: u8, b: u8, c: u8) -> Rel {
        self.dirs(&[(1, o, a), (1, b, c), (-1, a, b), (-1, a, c)], 90)
    }

    fn rule_vee(&mut self) {
        sift!(self.vees, |x| {
            let (o, a, b) = (x.o, x.a, x.b);
            let len = self.log(o, a) == self.log(o, b);
            let sum = fp::add(self.d(o, a), self.d(o, b));
            let ang = fp::sub(twice(self.d(a, b)), sum) == Figure::turns(x.k as i32);
            if x.flat || len && ang {
                return true;
            }
            if len {
                let y = self.base_angles(o, a, b);
                self.derive(&y, Rule::Isosceles, &[o, a, b], |_| vec![rel_equal(o, a, o, b)]);
            } else if ang {
                let y = rel_equal(o, a, o, b);
                self.derive(&y, Rule::Base, &[o, a, b], |f| vec![f.base_angles(o, a, b)]);
            }
            false
        });
    }

    fn rule_hub(&mut self) {
        sift!(self.hubs, |h| {
            let (o, a, b, c) = (h.o, h.a, h.b, h.c);
            let (la, lb, lc) = (self.log(o, a), self.log(o, b), self.log(o, c));
            let ang = || {
                let x = fp::add(self.d(o, a), self.d(b, c));
                let y = fp::add(self.d(a, b), self.d(a, c));
                fp::sub(x, y) == fp::int(90 + 180 * h.k as i64)
            };
            if la == lb && la == lc {
                if ang() {
                    return true;
                }
                let r = self.to_centre(o, a, b, c);
                self.derive(&r, Rule::Centre, &[o, a, b, c], |_| {
                    vec![rel_equal(o, a, o, b), rel_equal(o, a, o, c)]
                });
            } else if (la == lb || la == lc) && ang() {
                let (x, y) = if la == lb { (b, c) } else { (c, b) };
                let r = rel_equal(o, a, o, y);
                self.derive(&r, Rule::OnCircle, &[o, a, x, y], |f| {
                    vec![rel_equal(o, a, o, x), f.to_centre(o, a, b, c)]
                });
            } else if h.flat && lb == lc && self.d(o, b) == self.d(o, c) {
                let p = self.perp(a, b, a, c);
                if self.implies(&p) {
                    let r = rel_equal(o, a, o, b);
                    self.derive(&r, Rule::Median, &[o, a, b, c], |f| {
                        vec![f.coll(o, b, c), rel_equal(o, b, o, c), p]
                    });
                }
            }
            false
        });
    }

    fn rule_kite(&mut self) {
        sift!(self.kites, |k| {
            let (p, q, a, b) = (k.p, k.q, k.a, k.b);
            let hp = self.log(p, a) == self.log(p, b);
            let hq = self.log(q, a) == self.log(q, b);
            if !hp && !hq {
                return false;
            }
            let x = self.perp(p, q, a, b);
            let hx = self.implies(&x);
            let pts = [p, q, a, b];
            let (y, z) = (rel_equal(p, a, p, b), rel_equal(q, a, q, b));
            match (hp, hq, hx) {
                (true, true, true) => return true,
                (true, true, false) => self.add(&x, Rule::Kite, &pts, &[y, z]),
                (false, true, true) => self.add(&y, Rule::Kite, &pts, &[z, x]),
                (true, false, true) => self.add(&z, Rule::Kite, &pts, &[y, x]),
                _ => false,
            };
            false
        });
    }

    // ---------- similar triangles ----------

    fn rule_twin(&mut self) {
        sift!(self.twins, |w| {
            let (t, u, sign) = (w.t, w.u, w.sign as i32);
            let side = |e: usize| {
                let (g, h) = ((e + 1) % 3, (e + 2) % 3);
                fp::sub(self.log(t[g], t[h]), self.log(u[g], u[h]))
            };
            let d = [side(0), side(1), side(2)];
            // sides that meet at vertex e
            let eq = [d[1] == d[2], d[2] == d[0], d[0] == d[1]];
            let (k0, k1) = (w.k0 as i32, w.k1 as i32);
            let turns = [k0, k1, -k0 - k1];
            let ang: [bool; 3] = std::array::from_fn(|e| {
                let (g, h) = ((e + 1) % 3, (e + 2) % 3);
                let a = fp::sub(self.d(t[e], t[h]), self.d(t[e], t[g]));
                let b = fp::sub(self.d(u[e], u[h]), self.d(u[e], u[g]));
                (if sign > 0 { fp::sub(a, b) } else { fp::add(a, b) }) == Figure::turns(turns[e])
            });
            let (na, ne) = (ang == [true; 3], eq == [true; 3]);
            if na && ne {
                return true;
            }
            let (rule, e) = if na {
                (Rule::Aa, 0)
            } else if ne {
                (Rule::Sss, 0)
            } else {
                match (0..3).find(|&e| ang[e] && eq[e]) {
                    Some(e) => (Rule::Sas, e),
                    None => return false,
                }
            };
            let [a, b, c] = [0, 1, 2].map(|i| t[(e + i) % 3]);
            let [p, q, r] = [0, 1, 2].map(|i| u[(e + i) % 3]);
            let angle_a = self.corner([a, b, c], [p, q, r], sign);
            let angle_b = self.corner([b, c, a], [q, r, p], sign);
            let ratio_a = rel_ratio([a, b, a, c, p, q, p, r]);
            let ratio_b = rel_ratio([b, c, b, a, q, r, q, p]);
            let pts = [a, b, c, p, q, r];
            let (x, y, premises) = match rule {
                Rule::Aa => (ratio_a, ratio_b, [angle_a, angle_b]),
                Rule::Sss => (angle_a, angle_b, [ratio_a, ratio_b]),
                _ => (angle_b, ratio_b, [angle_a, ratio_a]),
            };
            self.add(&x, rule, &pts, &premises);
            self.add(&y, rule, &pts, &premises);
            false
        });
    }

    fn rule_bisect(&mut self) {
        sift!(self.bisects, |x| {
            let (a, b, c, d) = (x.a, x.b, x.c, x.d);
            if !self.on_line(d, b, c) {
                return false;
            }
            let sum = fp::add(self.d(a, b), self.d(a, c));
            let ang = fp::sub(twice(self.d(a, d)), sum) == Figure::turns(x.k as i32);
            let len = fp::sub(self.log(a, b), self.log(a, c))
                == fp::sub(self.log(d, b), self.log(d, c));
            if ang == len {
                return ang;
            }
            let halves = self.dirs(&[(2, a, d), (-1, a, b), (-1, a, c)], 0);
            let ratio = rel_ratio([a, b, a, c, d, b, d, c]);
            let line = self.coll(d, b, c);
            let pts = [a, b, c, d];
            if ang {
                self.add(&ratio, Rule::Bisector, &pts, &[line, halves]);
            } else {
                self.add(&halves, Rule::Ratio, &pts, &[line, ratio]);
            }
            false
        });
    }

    // ---------- ratios on lines ----------

    /// AB : BC = PQ : QR on two lines gives AB : AC = PQ : PR
    fn add_split(&mut self, [a, b, c]: [u8; 3], [p, q, r]: [u8; 3]) {
        let x = rel_ratio([a, b, a, c, p, q, p, r]);
        self.derive(&x, Rule::Split, &[a, b, c, p, q, r], |f| {
            vec![f.coll(a, b, c), f.coll(p, q, r), rel_ratio([a, b, b, c, p, q, q, r])]
        });
    }

    /// Which of AM, MB, AB are in the same ratio on both lines: AM and MB, AM and AB, MB and AB.
    fn ratios(&self, w: &Trips) -> [bool; 3] {
        let (t, u) = (w.t, w.u);
        let r = |i: usize, j: usize| fp::sub(self.log(t[i], t[j]), self.log(u[i], u[j]));
        let (am, mb, ab) = (r(0, 1), r(1, 2), r(0, 2));
        [am == mb, am == ab, mb == ab]
    }

    fn rule_split(&mut self) {
        sift!(self.splits, |w| {
            let r = self.ratios(&w);
            let ([a, m, b], [p, q, s]) = (w.t, w.u);
            if r == [false; 3] || r == [true; 3] {
                return r[0];
            }
            if self.on_line(a, m, b) && self.on_line(p, q, s) {
                match r {
                    [true, ..] => self.add_split([a, m, b], [p, q, s]),
                    [_, true, _] => self.add_split([m, a, b], [q, p, s]),
                    _ => self.add_split([m, b, a], [q, s, p]),
                }
            }
            false
        });
        // the same with a rational ratio
        for i in 0..self.l.shares.len() {
            let s = self.l.shares[i];
            let [a, m, b] = s.t;
            if !self.on_line(a, m, b) {
                continue;
            }
            let (p, q) = (s.p as i32, s.q as i32);
            let o = p + q;
            let (Some(x), Some(y), Some(z)) = (
                rel_scale(LOG, [a, m, m, b], p * p, q * q),
                rel_scale(LOG, [a, m, a, b], p * p, o * o),
                rel_scale(LOG, [m, b, a, b], q * q, o * o),
            ) else {
                continue;
            };
            let r = [x, y, z];
            let has = r.each_ref().map(|r| self.implies(r));
            let Some(k) = has.iter().rposition(|&h| h) else {
                continue;
            };
            if has == [true; 3] {
                continue;
            }
            for (_, x) in r.iter().enumerate().filter(|(j, _)| *j != k) {
                self.derive(x, Rule::Split, &[a, m, b], |f| vec![f.coll(a, m, b), r[k]]);
            }
        }
    }

    fn rule_thales(&mut self) {
        sift!(self.thales, |w| {
            let (t, u) = (w.t, w.u);
            if !self.on_line(t[0], t[1], t[2]) || !self.on_line(u[0], u[1], u[2]) {
                return false;
            }
            let d: [Fe; 3] = std::array::from_fn(|i| self.d(t[i], u[i]));
            let par = [d[1] == d[2], d[2] == d[0], d[0] == d[1]];
            let r = self.ratios(&w);
            if par == [true; 3] && r == [true; 3] {
                return true;
            }
            if par == [true; 3] && r == [false; 3] {
                let x = rel_ratio([t[0], t[1], t[1], t[2], u[0], u[1], u[1], u[2]]);
                let pts = [t[0], t[1], t[2], u[0], u[1], u[2]];
                self.derive(&x, Rule::Thales, &pts, |f| {
                    vec![
                        f.coll(t[0], t[1], t[2]),
                        f.coll(u[0], u[1], u[2]),
                        f.parallel(t[0], u[0], t[1], u[1]),
                        f.parallel(t[0], u[0], t[2], u[2]),
                    ]
                });
            } else if par != [true; 3] && r == [true; 3] {
                let Some(c) = par.iter().position(|&p| p) else {
                    return false;
                };
                let (a, b) = ((c + 1) % 3, (c + 2) % 3);
                let x = self.parallel(t[c], u[c], t[a], u[a]);
                let pts = [t[a], t[b], t[c], u[a], u[b], u[c]];
                self.derive(&x, Rule::Parallel, &pts, |f| {
                    vec![
                        f.coll(t[0], t[1], t[2]),
                        f.coll(u[0], u[1], u[2]),
                        f.parallel(t[a], u[a], t[b], u[b]),
                        rel_ratio([t[a], t[b], t[b], t[c], u[a], u[b], u[b], u[c]]),
                    ]
                });
            }
            false
        });
    }

    // ---------- lengths and squares ----------

    fn rule_between(&mut self) {
        for i in 0..self.l.triples.len() {
            let t = self.l.triples[i];
            if t.ok != 1 {
                continue;
            }
            self.derive(&parts(t), Rule::Between, &[t.a, t.m, t.b], |f| {
                vec![f.coll(t.a, t.m, t.b)]
            });
            if !self.recording {
                self.l.triples[i].ok = 2;
            }
        }
    }

    fn rule_gauge(&mut self) {
        let systems = if self.rules & USE_SQUARES != 0 { &[LOG, LEN, SQR][..] } else { &[LOG, LEN] };
        sift!(self.gauges, |g| {
            // which systems can say it, and which of them know it?
            let (mut can, mut known) = (0, 0);
            for &s in systems {
                if let Some(known_here) = self.scaled(s, g.s, g.p as i32, g.q as i32) {
                    can += 1;
                    known += known_here as u32;
                }
            }
            if can == known || known == 0 {
                return can == known;
            }
            let rels = systems.iter().filter_map(|&s| rel_scale(s, g.s, g.p as i32, g.q as i32));
            let rels: Vec<(Rel, bool)> = rels.map(|r| (r, self.implies(&r))).collect();
            let Some(&(premise, _)) = rels.iter().find(|r| r.1) else {
                return false;
            };
            let [a, b, c, d] = g.s;
            for (r, _) in rels.iter().filter(|r| !r.1) {
                self.add(r, Rule::Scale, &[a, b, c, d, g.p, g.q], &[premise]);
            }
            false
        });
    }

    /// Whether system s knows that AB^2 : CD^2 = p : q; None if it cannot say so.
    fn scaled(&self, s: usize, [a, b, c, d]: [u8; 4], p: i32, q: i32) -> Option<bool> {
        if p == 1 && q == 1 {
            return Some(self.x(s, a, b) == self.x(s, c, d));
        }
        rel_scale(s, [a, b, c, d], p, q).map(|r| self.implies(&r))
    }

    fn rule_cross(&mut self) {
        let right = fp::int(90);
        sift!(self.crosses, |c| {
            let (p, q, a, b) = (c.p, c.q, c.a, c.b);
            let turn = fp::sub(self.d(p, q), self.d(a, b));
            let ang = turn == if c.positive { right } else { fp::neg(right) };
            let len = fp::sub(self.square(p, a), self.square(p, b))
                == fp::sub(self.square(q, a), self.square(q, b));
            if ang == len {
                return ang;
            }
            let (x, y) = (self.perp(p, q, a, b), squares(p, q, a, b));
            if ang {
                self.add(&y, Rule::Pythagoras, &[p, q, a, b], &[x]);
            } else {
                self.add(&x, Rule::Altitude, &[p, q, a, b], &[y]);
            }
            false
        });
    }

    fn rule_stewart(&mut self) {
        let n = self.n as u8;
        for i in 0..self.l.shares.len() {
            let s = self.l.shares[i];
            let [a, m, b] = s.t;
            let (p, q) = (s.p as i32, s.q as i32);
            if s.upto >= n || !self.on_line(a, m, b) {
                continue;
            }
            let Some(k) = rel_scale(LOG, [a, m, m, b], p * p, q * q).filter(|k| self.implies(k))
            else {
                continue;
            };
            for x in if self.recording { 0 } else { s.upto }..n {
                let r = stewart(s.t, x, p, q);
                self.derive(&r, Rule::Stewart, &[a, m, b, x, s.p, s.q], |f| {
                    vec![f.coll(a, m, b), k]
                });
            }
            if !self.recording {
                self.l.shares[i].upto = n;
            }
        }
    }

    /// M divides AB in the ratio p : q. Squared distances that say so: one relation between MA, MB
    /// and AB, whatever its coefficients, or the distance of M to any point X. The values at the
    /// random solution betray the coefficients.
    fn rule_place(&mut self) {
        for i in 0..self.l.shares.len() {
            let s = self.l.shares[i];
            let [a, m, b] = s.t;
            if s.upto != 0 {
                continue;
            }
            let (p, q) = (s.p as i32, s.q as i32);
            let o = p + q;
            let (Some(ma), Some(mb)) = (
                rel_scale(SQR, [a, m, a, b], p * p, o * o),
                rel_scale(SQR, [m, b, a, b], q * q, o * o),
            ) else {
                continue;
            };
            let (x, y) = (self.sys[SQR].eval(ma.terms()), self.sys[SQR].eval(mb.terms()));
            if x == 0 || y == 0 || !self.on_line(a, m, b) {
                continue;
            }
            // v * ma = u * mb
            let found = fp::to_frac(fp::mul(x, fp::inv(y))).filter(|&(u, v)| {
                u.abs() < 1000 && v < 1000 && v * p as i64 + u * q as i64 != 0
            });
            if let Some((u, v)) = found {
                let mut r = Rel::new(SQR);
                ma.terms().iter().for_each(|t| r.put(t.v as i16, v as i32 * t.c));
                mb.terms().iter().for_each(|t| r.put(t.v as i16, -(u as i32) * t.c));
                self.derive(&ma, Rule::Place, &[a, m, b], |f| vec![f.coll(a, m, b), r]);
                continue;
            }
            for z in 0..self.n as u8 {
                if z == a || z == b || z == m || self.on_line(a, b, z) {
                    continue;
                }
                let r = stewart(s.t, z, p, q);
                let t = self.dir(z, m) - self.dir(a, b);
                // two places?
                if !self.implies(&r) || remainder(t - 90.0, 180.0).abs() < 1e-5 {
                    continue;
                }
                self.derive(&ma, Rule::Place, &[a, m, b, z], |f| vec![f.coll(a, m, b), r]);
                break;
            }
        }
    }

    fn power_ready(&self, i: [u8; 4]) -> bool {
        i[2] == NONE
            || self.log(i[3], i[1]) == self.log(i[3], i[2]) && self.on_line(i[0], i[1], i[2])
    }

    fn rule_power(&mut self) {
        sift!(self.powers, |w| {
            if !self.power_ready(w.i) || !self.power_ready(w.j) {
                return false;
            }
            let (mut s, mut l) = (Rel::new(SQR), Rel::new(LOG));
            put_power(&mut s, w.i, 1);
            put_power(&mut s, w.j, -(w.s as i32));
            put_power(&mut l, w.i, 1);
            put_power(&mut l, w.j, -1);
            let (hs, hl) = (self.implies(&s), self.implies(&l));
            if hs == hl {
                return hs;
            }
            let (new, old, rule) =
                if hs { (l, s, Rule::Power) } else { (s, l, Rule::Radical) };
            let mut pts = [0; 8];
            pts[..4].copy_from_slice(&w.i);
            pts[4..].copy_from_slice(&w.j);
            self.derive(&new, rule, &pts, |f| {
                let mut premises = vec![];
                for i in [w.i, w.j].into_iter().filter(|i| i[2] != NONE) {
                    premises.push(f.coll(i[0], i[1], i[2]));
                    premises.push(rel_equal(i[3], i[1], i[3], i[2]));
                }
                premises.push(old);
                premises
            });
            false
        });
    }

    // ---------- one place, two names ----------

    /// X and K are at the same place on the diagram. If both lie on a line through A, or on a circle
    /// around A, and the same for B, they are the same point, because the two curves cross there.
    /// Curves that touch need more care: that they touch must be known.
    fn rule_same(&mut self) {
        let n = self.n as u8;
        for k in 1..n {
            let place = self.loc[k as usize];
            if place == k {
                continue;
            }
            for x in (0..k).filter(|&x| self.loc[x as usize] == place).collect::<Vec<_>>() {
                let others: Vec<u8> = (0..n).filter(|&i| self.loc[i as usize] != place).collect();
                let news = |&i: &u8| (0..NSYS).any(|s| self.x(s, i, x) != self.x(s, i, k));
                if !others.iter().any(news) {
                    continue;
                }
                let Some((a, b, how, premises)) = self.crossing(x, k, &others) else {
                    continue;
                };
                for &i in &others {
                    for s in 0..NSYS {
                        let r = rel(s, &[(var(i, x), 1), (var(i, k), -1)]);
                        self.add(&r, Rule::Same, &[x, k, a, b, i, how], &premises);
                    }
                }
            }
        }
    }

    /// Two curves on which both X and K are known to lie. `how`: bit 0 for a line through a, bit 1
    /// for a line through b.
    fn crossing(&self, x: u8, k: u8, others: &[u8]) -> Option<(u8, u8, u8, Vec<Rel>)> {
        for (i, &b) in others.iter().enumerate() {
            for &a in &others[..=i] {
                for how in 0..4 {
                    let (la, lb) = (how & 1 == 1, how >> 1 == 1);
                    if a == b && how != 1 {
                        continue;
                    }
                    let on = |line: bool, c: u8| {
                        let s = if line { DIR } else { LOG };
                        self.x(s, c, x) == self.x(s, c, k)
                    };
                    if !on(la, a) || !on(lb, b) {
                        continue;
                    }
                    let say = |line: bool, c: u8| {
                        if line { self.parallel(c, x, c, k) } else { rel_equal(c, x, c, k) }
                    };
                    let mut premises = vec![say(la, a), say(lb, b)];
                    if a != b {
                        // do the curves touch?
                        let turn = if la != lb { 90.0 } else { 0.0 };
                        let t = remainder(self.dir(a, k) - self.dir(b, k) - turn, 180.0);
                        if t.abs() < 1e-5 {
                            if la && lb {
                                continue; // one line
                            }
                            let r = if la != lb { self.perp(a, k, b, k) } else { self.parallel(a, k, b, k) };
                            if !self.implies(&r) {
                                continue;
                            }
                            premises.push(r);
                        }
                    }
                    return Some((a, b, how, premises));
                }
            }
        }
        None
    }

    // ---------- closure ----------

    /// What the facts say without any theorem: a line has one direction, parts add up, and equal
    /// lengths are equal in every system.
    pub fn tidy(&mut self) {
        loop {
            let before = self.added;
            self.rule_line();
            self.rule_split();
            self.rule_between();
            self.rule_gauge();
            if self.added == before {
                break;
            }
        }
    }

    /// Applies the rules until the goal follows (returns true) or nothing new does.
    pub fn close(&mut self, goal: Option<&Fact>, max_rounds: usize) -> bool {
        if self.recording {
            self.apply_level();
        }
        for _ in 0..max_rounds {
            if goal.is_some_and(|g| self.knows(g)) {
                return true;
            }
            let before = self.added;
            self.rule_line();
            self.rule_circle();
            self.rule_vee();
            self.rule_hub();
            self.rule_kite();
            self.rule_twin();
            self.rule_bisect();
            self.rule_split();
            self.rule_thales();
            self.rule_between();
            self.rule_gauge();
            if self.rules & USE_SQUARES != 0 {
                self.rule_cross();
                self.rule_stewart();
                self.rule_place();
                self.rule_power();
            }
            if self.phantoms > 0 {
                self.rule_same();
            }
            if self.rules & USE_SINES != 0 {
                super::sines::apply(self, before);
            }
            if self.recording {
                self.apply_level();
            }
            if self.added == before {
                break;
            }
        }
        goal.is_some_and(|g| self.knows(g))
    }
}
