//! The law of sines.
//!
//! In a triangle, log(side) - log sin(opposite angle) is the same for the three sides. Draw a graph
//! whose nodes are the triangles and the classes of equal or supplementary angles, with one edge
//! per corner of a triangle, labelled by the opposite side. The law says that the label is the sum
//! of a potential at the class (log sin) and one at the triangle (log of the circumdiameter). So the
//! alternating sum of labels around every cycle is zero, and that is all the law can say about
//! lengths. A breadth-first search finds the potentials; an edge that disagrees closes a cycle that
//! proves something new. Cycles through two triangles are similar triangles and the angle bisector
//! theorem; through three, Menelaus and Ceva. Two classes with the same potential have the same
//! sine.

use super::field::{self as fp, Fe};
use super::figure::{Figure, NONE, Rule, at, var};
use super::system::{DIR, LOG, Rel};
use std::cell::Cell;

const NSPECIAL: usize = 4;
const SPECIAL: [i32; NSPECIAL] = [90, 30, 45, 60];
/// Corners on a path; a relation has at most twice as many terms, and the constants.
const MAXPATH: usize = 12;
const NO: u32 = u32::MAX;

/// A triangle entered at one corner and left at another; t == NO: two special angles.
#[derive(Clone, Copy)]
struct Visit {
    t: u32,
    enter: i32,
    leave: i32,
}

/// A step of the shortest path: the class to go to, and how.
#[derive(Clone, Copy)]
struct Hop {
    seen: u32,
    next: u32,
    by: Visit,
    depth: usize,
}

/// A corner: rays from p to y and z.
#[derive(Clone, Copy)]
struct Angle {
    p: u8,
    y: u8,
    z: u8,
}

/// Maps field elements to small numbers, first come first served.
#[derive(Default)]
struct Index {
    slots: Vec<(Fe, u32)>,
}

impl Index {
    /// Empties the table and makes room for `n` keys.
    fn reset(&mut self, n: usize) {
        self.slots.clear();
        self.slots.resize((2 * n).next_power_of_two(), (0, NO));
    }
    #[inline]
    fn put(&mut self, key: Fe, id: u32) -> u32 {
        let mask = self.slots.len() - 1;
        let mut h = (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as usize & mask;
        loop {
            let slot = &mut self.slots[h];
            if slot.1 == NO {
                *slot = (key, id);
                return id;
            }
            if slot.0 == key {
                return slot.1;
            }
            h = (h + 1) & mask;
        }
    }
}

#[derive(Default)]
struct Graph {
    index: Index,
    n: usize,
    // triangles
    v: Vec<[u8; 3]>,
    cls: Vec<[u32; 3]>,
    opp: Vec<[Fe; 3]>,
    tpot: Vec<Fe>,
    tcomp: Vec<u32>,
    /// corner that leads to the parent class
    tup: Vec<u8>,
    // classes of angles
    size: Vec<f64>,
    cpot: Vec<Fe>,
    ccomp: Vec<u32>,
    /// edge 3t + e that leads to the parent triangle; NO at a root
    cup: Vec<u32>,
    /// the corners in each class
    start: Vec<u32>,
    edge: Vec<u32>,
    /// class of the angle at i between j and k
    angle: Vec<u32>,
    queue: Vec<u32>,
    // for the shortest path to a class
    mark: u32,
    walk: Vec<u32>,
    hops: Vec<Hop>,
}

thread_local! {
    /// One graph per thread, to use its memory again.
    static GRAPH: Cell<Option<Box<Graph>>> = const { Cell::new(None) };
}

/// The rules that need the graph. `before`: how much the figure knew when the round began.
pub fn apply(f: &mut Figure, before: u64) {
    let mut w = GRAPH.take().unwrap_or_default();
    w.search(f);
    if f.added == before {
        w.ceva(f); // slow, so it runs when nothing else applies
    }
    GRAPH.set(Some(w));
}

/// Twice the logarithm of the sine.
fn special_log(r: &mut Rel, angle: i32, k: i32) {
    match angle {
        30 => r.put(0, -2 * k),
        45 => r.put(0, -k),
        60 => {
            r.put(0, -2 * k);
            r.put(1, k);
        }
        _ => (),
    }
}

/// 2 if the path needs halves, otherwise 1.
fn factor(p: &[Visit]) -> i32 {
    if p.iter().any(|v| v.t == NO) { 2 } else { 1 }
}

impl Graph {
    fn build(&mut self, f: &Figure) {
        let n = f.n;
        let most = n * n.saturating_sub(1) * n.saturating_sub(2) / 6;
        self.n = n;
        self.index.reset(3 * most + NSPECIAL);
        self.v.clear();
        self.cls.clear();
        self.opp.clear();
        self.size.clear();
        self.angle.resize(n * n * n, 0);
        let half_turn = Figure::turns(1);
        let class = |x: Fe| x.min(fp::sub(half_turn, x)); // up to the supplement
        for a in SPECIAL {
            self.index.put(class(fp::int(a as i64)), self.size.len() as u32);
            self.size.push(a as f64);
        }
        let (dir, val, log) = (&f.sys[DIR].x[..], &f.val[DIR][..], &f.sys[LOG].x[..]);
        for k in 2..n as u8 {
            for j in 1..k {
                for i in 0..j {
                    if f.turn(i, j, k) == 0 {
                        continue;
                    }
                    let (ij, ik, jk) = (at(i, j), at(i, k), at(j, k));
                    // the class of the angle between two directions
                    let mut corner = |b: usize, c: usize| {
                        let v = fp::sub(dir[c], dir[b]);
                        let v = if val[c] > val[b] { v } else { fp::add(v, half_turn) };
                        let id = self.index.put(class(v), self.size.len() as u32);
                        if id as usize == self.size.len() {
                            let x = (val[c] - val[b]).abs();
                            self.size.push(if x < 90.0 { x } else { 180.0 - x });
                        }
                        id
                    };
                    let cls = [corner(ij, ik), corner(jk, ij), corner(ik, jk)];
                    self.v.push([i, j, k]);
                    self.opp.push([log[jk], log[ik], log[ij]]);
                    self.cls.push(cls);
                    for (c, [a, b, c2]) in cls.into_iter().zip([[i, j, k], [j, k, i], [k, i, j]]) {
                        let [a, b, c2] = [a, b, c2].map(usize::from);
                        self.angle[(a * n + b) * n + c2] = c;
                        self.angle[(a * n + c2) * n + b] = c;
                    }
                }
            }
        }
        let nc = self.size.len();
        self.start.clear();
        self.start.resize(nc + 1, 0);
        for &c in self.cls.iter().flatten() {
            self.start[c as usize + 1] += 1;
        }
        for c in 0..nc {
            self.start[c + 1] += self.start[c];
        }
        self.edge.clear();
        self.edge.resize(3 * self.cls.len(), 0);
        for (i, &c) in self.cls.iter().flatten().enumerate() {
            let at = &mut self.start[c as usize];
            self.edge[*at as usize] = i as u32;
            *at += 1;
        }
        self.start.copy_within(..nc, 1);
        self.start[0] = 0;
    }

    fn corners(&self, c: usize) -> &[u32] {
        &self.edge[self.start[c] as usize..self.start[c + 1] as usize]
    }

    /// Finds the potentials, and adds what the edges that disagree with them say.
    fn search(&mut self, f: &mut Figure) {
        self.build(f);
        let (nt, nc) = (self.v.len(), self.size.len());
        self.tpot.clear();
        self.tpot.resize(nt, 0);
        self.tup.clear();
        self.tup.resize(nt, 0);
        self.tcomp.clear();
        self.tcomp.resize(nt, NO);
        self.cpot.clear();
        self.cpot.resize(nc, 0);
        self.ccomp.clear();
        self.ccomp.resize(nc, NO);
        self.cup.clear();
        self.cup.resize(nc, NO);
        self.queue.clear();
        let (half, l2, l3) = (fp::inv(2), f.sys[LOG].x[0], f.sys[LOG].x[1]);
        let sine = [0, fp::neg(l2), fp::neg(fp::mul(half, l2)), fp::sub(fp::mul(half, l3), l2)];
        for (c, s) in sine.into_iter().enumerate() {
            self.cpot[c] = s;
            self.ccomp[c] = 0;
            self.queue.push(c as u32);
        }
        let (mut head, mut comp, mut next) = (0, 0, NSPECIAL);
        loop {
            while head < self.queue.len() {
                let x = self.queue[head] as usize;
                head += 1;
                if x < nc {
                    for i in self.start[x]..self.start[x + 1] {
                        let edge = self.edge[i as usize];
                        let (t, e) = (edge as usize / 3, edge as usize % 3);
                        if self.tcomp[t] == NO {
                            self.tcomp[t] = comp;
                            self.tpot[t] = fp::sub(self.opp[t][e], self.cpot[x]);
                            self.tup[t] = e as u8;
                            self.queue.push((nc + t) as u32);
                        } else if fp::add(self.tpot[t], self.cpot[x]) != self.opp[t][e] {
                            self.add_cycle(f, x, t, e);
                        }
                    }
                } else {
                    let t = x - nc;
                    for e in 0..3 {
                        let c = self.cls[t][e] as usize;
                        if self.ccomp[c] == NO {
                            self.ccomp[c] = comp;
                            self.cpot[c] = fp::sub(self.opp[t][e], self.tpot[t]);
                            self.cup[c] = (3 * t + e) as u32;
                            self.queue.push(c as u32);
                        }
                    }
                }
            }
            while next < nc && (self.ccomp[next] != NO || self.corners(next).len() < 2) {
                next += 1;
            }
            if next == nc {
                break;
            }
            comp += 1;
            self.ccomp[next] = comp;
            self.queue.push(next as u32);
        }
        // classes of one component with equal potentials
        self.index.reset(nc);
        for c in 0..nc {
            if self.ccomp[c] == NO {
                continue;
            }
            let tag = fp::mul(fp::int(self.ccomp[c] as i64), 0x0123_4567_89AB_CDEF);
            let d = self.index.put(fp::add(self.cpot[c], tag), c as u32) as usize;
            if d != c && self.ccomp[d] == self.ccomp[c] {
                self.add_arcsine(f, c, d);
            }
        }
    }

    /// Corners passed on the way from a class to the root of its component, and the root.
    fn climb(&self, mut c: usize, out: &mut Vec<Visit>) -> Option<usize> {
        while self.cup[c] != NO {
            if out.len() == 32 {
                return None;
            }
            let (t, up) = (self.cup[c] / 3, self.tup[self.cup[c] as usize / 3]);
            out.push(Visit { t, enter: (self.cup[c] % 3) as i32, leave: up as i32 });
            c = self.cls[t as usize][up as usize] as usize;
        }
        Some(c)
    }

    /// The path from class a to class b along the tree, unless it is too long.
    fn tree_path(&self, a: usize, b: usize, max: usize) -> Option<Vec<Visit>> {
        let (mut x, mut y) = (Vec::with_capacity(32), Vec::with_capacity(32));
        let (ra, rb) = (self.climb(a, &mut x)?, self.climb(b, &mut y)?);
        let mut meet = None; // the paths may meet in a triangle
        if ra == rb {
            while let (Some(p), Some(q)) = (x.last(), y.last()) {
                if p.t != q.t {
                    break;
                }
                if p.enter != q.enter {
                    meet = Some(Visit { t: p.t, enter: p.enter, leave: q.enter });
                    x.pop();
                    y.pop();
                    break;
                }
                x.pop();
                y.pop();
            }
            // without a triangle in common, the C engine still counts one more corner
            if x.len() + y.len() + 1 > max {
                return None;
            }
            x.extend(meet);
        } else {
            if x.len() + y.len() + 1 > max {
                return None;
            }
            x.push(Visit { t: NO, enter: SPECIAL[ra], leave: SPECIAL[rb] });
        }
        x.extend(y.iter().rev().map(|v| Visit { t: v.t, enter: v.leave, leave: v.enter }));
        Some(x)
    }

    fn agrees(&self, t: usize, e: usize) -> bool {
        fp::add(self.tpot[t], self.cpot[self.cls[t][e] as usize]) == self.opp[t][e]
    }

    fn hop_to(&mut self, c: usize, x: usize, by: Visit) {
        if self.hops[c].seen != self.mark {
            let depth = self.hops[x].depth + 1;
            self.hops[c] = Hop { seen: self.mark, next: x as u32, by, depth };
            self.walk.push(c as u32);
        }
    }

    /// The shortest path from class a to class b along edges that agree with the potentials.
    fn short_path(&mut self, a: usize, b: usize, max: usize) -> Option<Vec<Visit>> {
        let by = Visit { t: NO, enter: 0, leave: 0 };
        if self.hops.len() < self.size.len() {
            self.hops.resize(self.size.len(), Hop { seen: 0, next: NO, by, depth: 0 });
        }
        self.mark += 1;
        self.hops[b] = Hop { seen: self.mark, next: NO, by, depth: 0 };
        self.walk.clear();
        self.walk.push(b as u32);
        let mut head = 0;
        // backwards from b, to read it forwards
        while head < self.walk.len() && self.hops[a].seen != self.mark {
            let x = self.walk[head] as usize;
            head += 1;
            if self.hops[x].depth == max {
                return None;
            }
            if x < NSPECIAL {
                for c in 0..NSPECIAL {
                    self.hop_to(c, x, Visit { t: NO, enter: SPECIAL[c], leave: SPECIAL[x] });
                }
            }
            for i in self.start[x]..self.start[x + 1] {
                let edge = self.edge[i as usize];
                let (t, e) = (edge as usize / 3, edge as usize % 3);
                if self.tcomp[t] != self.ccomp[x] || !self.agrees(t, e) {
                    continue;
                }
                for g in (0..3).filter(|&g| g != e) {
                    let c = self.cls[t][g] as usize;
                    if self.ccomp[c] == self.ccomp[x] && self.agrees(t, g) {
                        self.hop_to(c, x, Visit { t: t as u32, enter: g as i32, leave: e as i32 });
                    }
                }
            }
        }
        if self.hops[a].seen != self.mark {
            return None;
        }
        let (mut out, mut c) = (vec![], a);
        while c != b {
            out.push(self.hops[c].by);
            c = self.hops[c].next as usize;
        }
        Some(out)
    }

    /// A path of corners from class a to class b; the shortest one if it is going to be written
    /// down. Whether there is one of `max` corners must not depend on the tree, which changes when
    /// points are added: a larger figure has to prove at least as much.
    fn path(&mut self, f: &Figure, a: usize, b: usize, max: usize) -> Option<Vec<Visit>> {
        let tree = if f.recording { None } else { self.tree_path(a, b, max) };
        tree.filter(|p| !p.is_empty())
            .or_else(|| self.short_path(a, b, max))
            .filter(|p| !p.is_empty())
    }

    /// The sum of log sin(enter) - log sin(leave) along the path, times k.
    fn put_path(&self, r: &mut Rel, p: &[Visit], sign: i32, k: i32) {
        for x in p {
            if x.t == NO {
                special_log(r, x.enter, sign * k / 2);
                special_log(r, x.leave, -sign * k / 2);
                continue;
            }
            let v = self.v[x.t as usize];
            let c = v[(3 - x.enter - x.leave) as usize];
            r.put(var(v[x.leave as usize], c), sign * k);
            r.put(var(v[x.enter as usize], c), -sign * k);
        }
    }

    fn points(&self, p: &[Visit]) -> impl Iterator<Item = u8> {
        p.iter().flat_map(|x| {
            if x.t == NO {
                return [NONE, x.enter as u8, x.leave as u8];
            }
            let v = self.v[x.t as usize];
            [x.enter, x.leave, 3 - x.enter - x.leave].map(|i| v[i as usize])
        })
    }

    /// The corner e of triangle t: the vertex, then the others in order.
    fn corner(&self, t: u32, e: i32) -> [u8; 3] {
        let (v, e) = (self.v[t as usize], e as usize);
        [v[e], v[(e + 1) % 3], v[(e + 2) % 3]]
    }

    /// Two corners in the same class: the angles are equal or supplementary. A corner is a triangle
    /// and a vertex; (NO, angle) is a constant. With `known`, the relation must already follow.
    fn same_angle(&self, f: &Figure, a: (u32, i32), b: (u32, i32), known: bool) -> Option<Rel> {
        match (a.0 == NO, b.0 == NO) {
            (true, true) => None,
            (true, _) => self.same_angle(f, b, a, known),
            (_, true) => constant(f, self.corner(a.0, a.1), b.1, known),
            _ => [1, -1].into_iter().find_map(|s| {
                let r = f.corner(self.corner(a.0, a.1), self.corner(b.0, b.1), s);
                (f.error(&r) < 1e-4 && (!known || f.implies(&r))).then_some(r)
            }),
        }
    }

    /// Premises: consecutive corners of a path are in the same class.
    fn links(&self, f: &Figure, p: &[Visit], closed: bool) -> Vec<Rel> {
        let end = p.len() - !closed as usize;
        let link = |i: usize| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if a.t == b.t && a.leave == b.enter {
                return None;
            }
            self.same_angle(f, (a.t, a.leave), (b.t, b.enter), true)
        };
        (0..end).filter_map(link).filter(|r| !r.terms().is_empty()).collect()
    }

    /// The edge from class c to corner e of triangle t closes a cycle with a nonzero sum.
    fn add_cycle(&mut self, f: &mut Figure, c: usize, t: usize, e: usize) {
        let up = self.tup[t];
        let mut p = vec![Visit { t: t as u32, enter: e as i32, leave: up as i32 }];
        let Some(rest) = self.path(f, self.cls[t][up as usize] as usize, c, MAXPATH) else {
            return;
        };
        p.extend(rest);
        let mut r = Rel::new(LOG);
        self.put_path(&mut r, &p, 1, factor(&p));
        let points = self.recorded(f, &p);
        f.derive(&r, Rule::Sines, &points, |f: &Figure| self.links(f, &p, true));
    }

    fn recorded(&self, f: &Figure, p: &[Visit]) -> Vec<u8> {
        if f.recording { self.points(p).collect() } else { vec![] }
    }

    /// Classes a and b have the same sine, so the angles are equal or supplementary, and the diagram
    /// tells which. It does not if they are right angles: then one of them must be known to be
    /// right.
    fn add_arcsine(&mut self, f: &mut Figure, a: usize, b: usize) {
        let right = (self.size[b] - 90.0).abs() < 1e-4;
        if right && b >= NSPECIAL {
            return;
        }
        let Some(p) = self.path(f, a, b, MAXPATH) else {
            return;
        };
        let end = p[p.len() - 1];
        let Some(r) = self.same_angle(f, (p[0].t, p[0].enter), (end.t, end.leave), false) else {
            return;
        };
        let points = self.recorded(f, &p);
        f.derive(&r, Rule::Arcsine, &points, |f| {
            let mut premises = self.links(f, &p, false);
            if right && end.t != NO {
                premises.extend(self.same_angle(f, (end.t, end.leave), (NO, 90), true));
            }
            let mut lengths = Rel::new(LOG);
            self.put_path(&mut lengths, &p, 1, factor(&p));
            premises.push(lengths);
            premises
        });
    }

    // Two equal angles, cut in the same ratio of sines, are cut at the same place: if APB = A'P'B'
    // and sin APX : sin XPB = sin A'P'X' : sin X'P'B', then APX = A'P'X'. With both angles at one
    // vertex this is Ceva's theorem and its relatives, such as isogonal conjugates.

    /// That the angle a, which is in the class of corner e of triangle t, equals it or its
    /// supplement.
    fn tie(&self, f: &Figure, t: u32, e: i32, a: Angle) -> Option<Rel> {
        let a = [a.p, a.y, a.z];
        let r = if t == NO {
            constant(f, a, e, true)
        } else {
            [1, -1].into_iter().find_map(|s| {
                let r = f.corner(a, self.corner(t, e), s);
                (f.error(&r) < 1e-4 && f.implies(&r)).then_some(r)
            })
        };
        r.filter(|r| !r.terms().is_empty())
    }

    fn class(&self, a: u8, b: u8, c: u8) -> usize {
        self.angle[(a as usize * self.n + b as usize) * self.n + c as usize] as usize
    }

    fn cut_alike(&mut self, f: &mut Figure, one: Angle, b: u8, two: Angle, d: u8) -> bool {
        let (p, a, x) = (one.p, one.y, one.z);
        let (q, c, y) = (two.p, two.y, two.z);
        let k = [self.class(p, a, x), self.class(p, x, b), self.class(q, c, y), self.class(q, y, d)];
        let comp = k.map(|k| self.ccomp[k]);
        let pot = k.map(|k| self.cpot[k]);
        if comp.contains(&NO) || fp::add(pot[0], pot[3]) != fp::add(pot[1], pot[2]) {
            return false;
        }
        // which classes are joined by paths
        let (from, to) = if comp[0] != comp[1] { ([0, 1], [2, 3]) } else { ([0, 2], [1, 3]) };
        if comp[from[0]] != comp[to[0]] || comp[from[1]] != comp[to[1]] {
            return false;
        }
        let found: Option<(Rel, Rel)> = [1, -1].into_iter().find_map(|s| {
            let whole = f.corner([p, a, b], [q, c, d], s);
            let part = f.corner([p, a, x], [q, c, y], s);
            let ok = f.error(&whole) < 1e-4 && f.implies(&whole) && f.error(&part) < 1e-4;
            ok.then_some((whole, part))
        });
        let Some((whole, r)) = found.filter(|(_, r): &(Rel, Rel)| !f.implies(r)) else {
            return false;
        };
        let ends = [0, 1].map(|i| (k[from[i]], k[to[i]]));
        let Some(mut u) = self.path(f, ends[0].0, ends[0].1, MAXPATH - 1) else {
            return false;
        };
        let Some(mut v) = self.path(f, ends[1].0, ends[1].1, MAXPATH - 1) else {
            return false;
        };
        if u.len() + v.len() > MAXPATH {
            // the tree may take the long way round
            u = self.short_path(ends[0].0, ends[0].1, MAXPATH - 1).unwrap_or_default();
            v = self.short_path(ends[1].0, ends[1].1, MAXPATH - 1).unwrap_or_default();
            if u.len() + v.len() > MAXPATH {
                return false;
            }
        }
        if u.is_empty() || v.is_empty() {
            return false;
        }
        let mut points = vec![];
        if f.recording {
            points.extend([p, a, x, b, q, c, y, d, u.len() as u8]);
            points.extend(self.points(&u).chain(self.points(&v)));
        }
        f.derive(&r, Rule::Ceva, &points, |f| {
            let angle = |p, y, z| Angle { p, y, z };
            let part = [angle(p, a, x), angle(p, x, b), angle(q, c, y), angle(q, y, d)];
            let mut premises = vec![];
            let mut lengths = Rel::new(LOG);
            let k = factor(&u).max(factor(&v));
            premises.extend(Some(whole).filter(|r| !r.terms().is_empty()));
            for (i, v) in [&u, &v].into_iter().enumerate() {
                let (first, last) = (v[0], v[v.len() - 1]);
                premises.extend(self.tie(f, first.t, first.enter, part[from[i]]));
                premises.extend(self.links(f, v, false));
                premises.extend(self.tie(f, last.t, last.leave, part[to[i]]));
                self.put_path(&mut lengths, v, if i == 0 { 1 } else { -1 }, k);
            }
            premises.extend(Some(lengths).filter(|r| !r.terms().is_empty()));
            premises
        })
    }

    /// One corner per pair of rays: larger triangles on the same rays say the same thing.
    fn rays(&self, f: &Figure, c: usize, out: &mut Vec<Angle>) {
        out.clear();
        for &edge in self.corners(c) {
            if out.len() == 12 {
                break;
            }
            let [p, y, z] = self.corner(edge / 3, (edge % 3) as i32);
            let (dy, dz) = (f.d(p, y), f.d(p, z));
            let seen = |b: &Angle| {
                let (by, bz) = (f.d(p, b.y), f.d(p, b.z));
                dy == by && dz == bz || dy == bz && dz == by
            };
            if !out.iter().any(|b| b.p == p && seen(b)) {
                out.push(Angle { p, y, z });
            }
        }
    }

    /// Classes that look equal on the diagram, but are not known to be. Uses the graph and the
    /// potentials of the last search.
    fn ceva(&mut self, f: &mut Figure) {
        let n = f.n as u8;
        let mut order: Vec<u32> = (NSPECIAL as u32..self.size.len() as u32)
            .filter(|&c| self.ccomp[c as usize] != NO)
            .collect();
        order.sort_unstable_by(|&a, &b| {
            self.size[a as usize].total_cmp(&self.size[b as usize]).then(a.cmp(&b))
        });
        let (mut s, mut t) = (vec![], vec![]);
        for (i, &u) in order.iter().enumerate() {
            for &v in &order[i + 1..] {
                let (u, v) = (u as usize, v as usize);
                if self.size[v] - self.size[u] >= 1e-5 {
                    break;
                }
                self.rays(f, u, &mut s);
                self.rays(f, v, &mut t);
                self.compare(f, n, &s, &t);
            }
        }
    }

    /// Looks for a cut that makes the angles s and t of two classes equal.
    fn compare(&mut self, f: &mut Figure, n: u8, s: &[Angle], t: &[Angle]) {
        for k in 0..s.len() * t.len() * 4 {
            let (mut a, mut c) = (s[k / 4 / t.len()], t[k / 4 % t.len()]);
            if k & 1 != 0 {
                (a.y, a.z) = (a.z, a.y);
            }
            if k & 2 != 0 {
                (c.y, c.z) = (c.z, c.y);
            }
            // y is the common side, z the cut; look for the other sides
            for b in 0..n {
                if b == a.p || f.turn(a.p, a.y, b) == 0 || f.turn(a.p, a.z, b) == 0 {
                    continue;
                }
                let whole = self.class(a.p, a.y, b);
                for d in 0..n {
                    if self.class(c.p, c.y, d) == whole
                        && d != c.p
                        && f.turn(c.p, c.y, d) != 0
                        && f.turn(c.p, c.z, d) != 0
                        && self.cut_alike(f, a, b, c, d)
                    {
                        return;
                    }
                }
            }
        }
    }
}

/// That the angle at a corner is g degrees or its supplement.
fn constant(f: &Figure, [p, y, z]: [u8; 3], g: i32, known: bool) -> Option<Rel> {
    [g, -g].into_iter().find_map(|g| {
        let mut r = Rel::new(DIR);
        r.put(var(p, z), 1);
        r.put(var(p, y), -1);
        (f.angle(&mut r, g) && (!known || f.implies(&r))).then_some(r)
    })
}
