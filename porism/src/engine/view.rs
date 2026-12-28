//! The figure as the eye sees it: its lines, their directions, its circles, what is drawn.

use super::figure::{PAIR, at, nvars};
use super::problem::{MAXP, Pred, Problem, Vec2};
use super::sketch::remainder;

/// Pictures of the same figure: what holds on all of them is taken to hold in general.
pub const MOVES: usize = 2;
/// How far from true a fact may be on a picture of size 1.
pub const TOL: f64 = 1e-9;
pub const CIRCLES: usize = 128;
pub const DEG: f64 = 180.0 / std::f64::consts::PI;

/// A set of points, by number.
pub type Mask = u64;

pub fn bit(m: Mask, i: usize) -> bool {
    m >> i & 1 == 1
}
pub fn list(mut m: Mask) -> impl Iterator<Item = usize> + Clone {
    std::iter::from_fn(move || {
        let i = m.trailing_zeros() as usize;
        m &= m.wrapping_sub(1);
        (i < 64).then_some(i)
    })
}
pub fn mask(points: &[usize]) -> Mask {
    points.iter().fold(0, |m, &i| m | 1 << i)
}

pub fn gap180(x: f64) -> f64 {
    remainder(x, 180.0).abs()
}
/// Twice the area of a triangle, with a sign.
pub fn area2(a: Vec2, b: Vec2, c: Vec2) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

#[derive(Clone, Copy)]
pub struct Ring {
    pub on: Mask,
    /// a point of the figure
    pub centre: Option<usize>,
    pub drawn: bool,
    pub c: [Vec2; MOVES],
    pub r: [f64; MOVES],
}

#[derive(Clone)]
pub struct Line {
    /// all points on it
    pub on: Mask,
    /// two of them, far apart
    pub end: [usize; 2],
    /// whether it is drawn
    pub seen: bool,
    /// class of parallel lines
    pub way: usize,
}

pub struct View<'a> {
    pub p: &'a Problem,
    pub n: usize,
    pub hidden: Mask,
    pub at: [Vec<Vec2>; MOVES],
    /// the size of the figure
    pub unit: f64,
    dir: [Vec<f64>; MOVES],
    len: [Vec<f64>; MOVES],
    pub drawn: Vec<[bool; MAXP]>,
    pub lines: Vec<Line>,
    /// a line of each class of parallels, by direction
    pub ways: Vec<usize>,
    line_of: Vec<[Option<u16>; MAXP]>,
    pub rings: Vec<Ring>,
}

pub fn v(i: usize, j: usize) -> usize {
    at(i as u8, j as u8)
}

impl<'a> View<'a> {
    pub fn new(p: &'a Problem, at: [Vec<Vec2>; MOVES], drawn: Option<&str>) -> Option<View<'a>> {
        let n = p.npt();
        let hidden = (0..n).filter(|&i| p.names[i].as_str().starts_with('_'));
        let mut w = View {
            p,
            n,
            hidden: hidden.fold(0, |m, i| m | 1 << i),
            at,
            unit: 1e300,
            dir: std::array::from_fn(|_| vec![0.0; nvars(n)]),
            len: std::array::from_fn(|_| vec![0.0; nvars(n)]),
            drawn: vec![[false; MAXP]; n],
            lines: vec![],
            ways: vec![],
            line_of: vec![[None; MAXP]; n],
            rings: vec![],
        };
        for d in 0..MOVES {
            let mut size = 0.0f64;
            for &[i, j] in &PAIR[..n * n.saturating_sub(1) / 2] {
                let (i, j) = (i as usize, j as usize);
                let (a, b) = (w.at[d][i], w.at[d][j]);
                let (l, way) = (a.far(b), (b - a).arg() * DEG);
                if !l.is_finite() || l > 1e5 {
                    return None;
                }
                size = size.max(l);
                w.len[d][v(i, j)] = l;
                w.dir[d][v(i, j)] =
                    if way < 0.0 { way + 180.0 } else if way >= 180.0 { way - 180.0 } else { way };
            }
            w.unit = w.unit.min(size);
        }
        w.draw(drawn, false);
        for i in 0..n {
            for j in i + 1..n {
                if mask(&[i, j]) & w.hidden != 0 && !w.drawn[i][j] {
                    continue;
                }
                if w.line_of[i][j].is_none() && w.shortest(i, j) > 1e-6 * w.unit {
                    w.find_line_through(i, j);
                }
            }
        }
        w.find_ways();
        Some(w)
    }

    fn shortest(&self, i: usize, j: usize) -> f64 {
        self.len.iter().fold(1e300, |m, l| m.min(l[v(i, j)]))
    }
    pub fn length(&self, d: usize, i: usize, j: usize) -> f64 {
        self.len[d][v(i, j)]
    }
    pub fn line_of(&self, i: usize, j: usize) -> Option<usize> {
        self.line_of[i][j].map(usize::from)
    }
    pub fn hides(&self, points: &[usize]) -> bool {
        points.iter().any(|&i| bit(self.hidden, i))
    }

    // ---------- what is drawn ----------

    /// Draws segments, or circles: those in the text if there is one, otherwise those that the
    /// constructions name.
    pub fn draw(&mut self, text: Option<&str>, circles: bool) {
        match text {
            Some(text) => self.draw_given(text, circles),
            None if circles => self.draw_named_circles(),
            None => self.draw_named_lines(),
        }
    }

    fn draw_side(&mut self, a: usize, b: usize) {
        if a != b {
            self.drawn[a][b] = true;
            self.drawn[b][a] = true;
        }
    }

    fn draw_named_lines(&mut self) {
        let p = self.p;
        for (k, c) in p.clauses.iter().enumerate() {
            for q in c.calls() {
                // the sides of a polygon that starts the figure
                if q.narg == c.npt && q.narg > 1 {
                    let a = q.args();
                    for (i, &x) in a.iter().enumerate() {
                        self.draw_side(x as usize, a[(i + 1) % a.len()] as usize);
                    }
                }
            }
            for h in p.facts(k) {
                let step = match h.pred {
                    Pred::Coll => 1,
                    Pred::Para | Pred::Perp | Pred::Eqangle => 2,
                    _ => continue,
                };
                for two in h.points().windows(2).step_by(step) {
                    self.draw_side(two[0] as usize, two[1] as usize);
                }
            }
        }
    }

    fn draw_named_circles(&mut self) {
        // the centre and a point, or three points
        const ROUND: [(&str, &[usize]); 7] = [
            ("on_circle", &[1, 2]),
            ("circle", &[0, 1]),
            ("circumcenter", &[0, 1]),
            ("incenter2", &[3, 0]),
            ("excenter2", &[3, 0]),
            ("tangent", &[3, 4]),
            ("on_circum", &[1, 2, 3]),
        ];
        for q in self.p.clauses.iter().flat_map(|c| c.calls()) {
            if let Some((_, a)) = ROUND.iter().find(|r| r.0 == q.name()) {
                self.draw_ring(&a.iter().map(|&i| q.arg[i] as usize).collect::<Vec<_>>());
            }
        }
    }

    /// "a b, c d e, o (f)": a segment, the circle through three points, the circle around o through
    /// f.
    fn draw_given(&mut self, text: &str, circles: bool) {
        for item in text.split(',') {
            let words = item.split([' ', '(', ')']).filter(|w| !w.is_empty());
            let points = words.filter_map(|w| self.p.find(w)).map(usize::from);
            let q: Vec<usize> = points.take(3).collect();
            match (q.len(), item.contains('(')) {
                (2, false) if !circles => self.draw_side(q[0], q[1]),
                (2, true) | (3, _) if circles => self.draw_ring(&q),
                _ => (),
            }
        }
    }

    /// Two points are the centre and a point of the circle, three are on it.
    fn draw_ring(&mut self, q: &[usize]) {
        let o = match *q {
            [centre, a] => {
                let c = std::array::from_fn(|d| self.at[d][centre]);
                let r = std::array::from_fn(|d| self.at[d][centre].far(self.at[d][a]));
                Some(Ring { on: 0, centre: Some(centre), drawn: true, c, r })
            }
            [a, b, c] => self.circumcircle(a, b, c),
            _ => None,
        };
        let Some(mut o) = o else {
            return;
        };
        o.drawn = true;
        for i in 0..self.n {
            if o.centre.is_none() && self.is_centre(&o, i) {
                o.centre = Some(i);
            }
            if !bit(self.hidden, i) && self.on_ring(&o, i) {
                o.on |= 1 << i;
            }
        }
        let same = |r: &&mut Ring| r.on == o.on && (o.on.count_ones() > 2 || r.centre == o.centre);
        if let Some(r) = self.rings.iter_mut().find(same) {
            r.drawn = true;
        } else if self.rings.len() < CIRCLES {
            self.rings.push(o);
        }
    }

    // ---------- circles ----------

    fn circumcircle(&self, i: usize, j: usize, k: usize) -> Option<Ring> {
        let (mut centre, mut radius) = ([Vec2::default(); MOVES], [0.0; MOVES]);
        for d in 0..MOVES {
            let (a, b, c) = (self.at[d][i], self.at[d][j], self.at[d][k]);
            let s = 2.0 * area2(a, b, c);
            let (b, c) = (b - a, c - a);
            let (bb, cc) = (b.dot(b), c.dot(c));
            if s.abs() < 1e-5 * (bb + cc) {
                return None;
            }
            let (x, y) = ((c.y * bb - b.y * cc) / s, (b.x * cc - c.x * bb) / s);
            centre[d] = Vec2 { x: a.x + x, y: a.y + y };
            radius[d] = x.hypot(y);
            if radius[d] > 1e3 * self.unit {
                return None;
            }
        }
        Some(Ring { on: 0, centre: None, drawn: false, c: centre, r: radius })
    }

    fn on_ring(&self, o: &Ring, i: usize) -> bool {
        (0..MOVES).all(|d| {
            let off = self.at[d][i].far(o.c[d]) - o.r[d];
            off.abs() <= 4.0 * TOL * (self.unit + o.r[d])
        })
    }

    fn is_centre(&self, o: &Ring, i: usize) -> bool {
        let there = |d: usize| self.at[d][i].far(o.c[d]) <= 4.0 * TOL * (self.unit + o.r[d]);
        (0..MOVES).all(there) && !bit(self.hidden, i)
    }

    pub fn find_rings(&mut self) {
        let n = self.n;
        let mut done = vec![false; n * n * n];
        for i in 0..n {
            for j in i + 1..n {
                for k in j + 1..n {
                    if self.rings.len() >= CIRCLES {
                        return;
                    }
                    if done[(i * n + j) * n + k] || self.hides(&[i, j, k]) {
                        continue;
                    }
                    let Some(mut o) = self.circumcircle(i, j, k) else {
                        continue;
                    };
                    o.on = mask(&[i, j, k]);
                    for x in 0..n {
                        if !bit(self.hidden, x) && self.on_ring(&o, x) {
                            o.on |= 1 << x;
                        }
                        if o.centre.is_none() && self.is_centre(&o, x) {
                            o.centre = Some(x);
                        }
                    }
                    let q: Vec<usize> = list(o.on).collect();
                    if q.len() < 4 {
                        continue;
                    }
                    for (x, &a) in q.iter().enumerate() {
                        for (y, &b) in q.iter().enumerate().skip(x + 1) {
                            q[y + 1..].iter().for_each(|&c| done[(a * n + b) * n + c] = true);
                        }
                    }
                    self.rings.push(o);
                }
            }
        }
    }

    // ---------- lines ----------

    fn flat(&self, i: usize, j: usize, k: usize) -> bool {
        self.at.iter().all(|q| {
            let (a, b, c) = (q[i], q[j], q[k]);
            let longest = a.far(b).max(b.far(c).max(c.far(a)));
            area2(a, b, c).abs() <= TOL * self.unit * longest
        })
    }

    fn find_line_through(&mut self, i: usize, j: usize) {
        let more = (0..self.n).filter(|&k| k != i && k != j && self.flat(i, j, k));
        let on = more.fold(mask(&[i, j]), |m, k| m | 1 << k);
        let l = self.lines.len() as u16;
        let mut line = Line { on, end: [0, 0], seen: false, way: usize::MAX };
        let mut far = 0.0;
        for b in list(on) {
            for a in list(on).take_while(|&a| a < b) {
                // directions should be sharp on all pictures
                let shortest = self.shortest(a, b);
                if shortest < 1e-6 * self.unit {
                    continue;
                }
                self.line_of[a][b] = Some(l);
                self.line_of[b][a] = Some(l);
                line.seen |= self.drawn[a][b];
                if shortest > far {
                    far = shortest;
                    line.end = [a, b];
                }
            }
        }
        self.lines.push(line);
    }

    /// The direction of line l, 0 to 180 degrees.
    pub fn way_of(&self, d: usize, l: usize) -> f64 {
        let [a, b] = self.lines[l].end;
        self.dir[d][v(a, b)]
    }

    pub fn same_way(&self, i: usize, j: usize, turn: f64) -> bool {
        let off = |d| gap180(self.way_of(d, j) - self.way_of(d, i) - turn);
        (0..MOVES).all(|d| off(d) <= 60.0 * TOL)
    }

    /// Lines by direction, so that parallels are neighbours.
    fn find_ways(&mut self) {
        let mut order: Vec<usize> = (0..self.lines.len()).collect();
        order.sort_by(|&i, &j| self.way_of(0, i).total_cmp(&self.way_of(0, j)));
        for (i, &l) in order.iter().enumerate() {
            if self.lines[l].way != usize::MAX {
                continue;
            }
            for &m in &order[i..] {
                if self.way_of(0, m) - self.way_of(0, l) >= 1e-6 {
                    break;
                }
                if self.lines[m].way == usize::MAX && self.same_way(l, m, 0.0) {
                    self.lines[m].way = self.ways.len();
                }
            }
            self.ways.push(l);
        }
    }

    // ---------- what the eye prefers ----------

    /// 1 if the segment is drawn, a little less if it lies on a drawn line, half if it is not
    /// visible.
    pub fn sight(&self, a: usize, b: usize) -> f64 {
        if self.drawn[a][b] {
            1.0
        } else if self.line_of(a, b).is_some_and(|l| self.lines[l].seen) {
            0.92
        } else {
            0.5
        }
    }

    /// The two points that name a line best: drawn, visible, early in the alphabet; and how well one
    /// sees them.
    pub fn name_line(&self, l: usize, must: Option<usize>) -> (f64, usize, usize) {
        let (mut best, mut name) = (-9.0, (0.0, 0, 0));
        let on = self.lines[l].on;
        for b in list(on) {
            for a in list(on).take_while(|&a| a < b) {
                if must.is_some_and(|m| a != m && b != m) || self.line_of(a, b) != Some(l) {
                    continue;
                }
                let s = self.sight(a, b);
                let hidden = self.hides(&[a, b]) as i32 as f64;
                let value = s - 1e-3 * (a + b) as f64 / self.n as f64 - 2.0 * hidden;
                if value > best {
                    best = value;
                    name = (s, a, b);
                }
            }
        }
        name
    }

    /// An angle at p from a to b, as the eye measures it: 0 to 180 degrees.
    pub fn opening(&self, d: usize, p: usize, a: usize, b: usize) -> f64 {
        let (o, u, v) = (self.at[d][p], self.at[d][a], self.at[d][b]);
        area2(o, u, v).abs().atan2((u - o).dot(v - o)) * DEG
    }

    /// The points that a line shows on either side of p, the best of each side.
    pub fn arms(&self, l: usize, p: usize) -> Vec<usize> {
        let mut best = [(-1.0, None); 2];
        let (o, [s, e]) = (self.at[0][p], self.lines[l].end.map(|i| self.at[0][i]));
        for q in list(self.lines[l].on & !self.hidden & !(1 << p)) {
            let side = (self.at[0][q] - o).dot(e - s) > 0.0;
            let value = self.sight(p, q) - 1e-3 * q as f64 / self.n as f64;
            if value > best[side as usize].0 {
                best[side as usize] = (value, Some(q));
            }
        }
        best.into_iter().filter_map(|b| b.1).collect()
    }

    /// The lines through p that a second point marks.
    pub fn spokes(&self, p: usize, seen: bool) -> Vec<usize> {
        if bit(self.hidden, p) {
            return vec![];
        }
        let marks = |l: &Line| {
            bit(l.on, p) && (l.seen || !seen) && l.on & !self.hidden & !(1 << p) != 0
        };
        (0..self.lines.len()).filter(|&i| marks(&self.lines[i])).collect()
    }
}
