//! Auxiliary points: random constructions, judged by the diagram. A point through which an unusual
//! number of lines and circles pass is worth a name.

use super::field::{below, mix};
use super::problem::{Call, Clause, Drawing, MAXP, Vec2, definition};
use super::sketch::{self, remainder, v2};
use std::sync::LazyLock;

/// The menu of constructions: weight, old points, and up to two constructions. Letters are existing
/// points; `x` is the new one.
#[rustfmt::skip]
const MENU: [(usize, usize, &[(&str, &str)]); 15] = [
    (24, 4, &[("on_line", "xab"), ("on_line", "xcd")]),
    (14, 3, &[("foot", "xabc")]),
    (9, 2, &[("midpoint", "xab")]),
    (8, 3, &[("circle", "xabc")]),
    (8, 3, &[("reflect", "xabc")]),
    (5, 2, &[("mirror", "xab")]),
    (10, 4, &[("on_line", "xab"), ("on_circum", "xacd")]),
    (6, 4, &[("on_line", "xab"), ("on_circle", "xcd")]),
    (7, 5, &[("on_circum", "xabc"), ("on_circum", "xade")]),
    (7, 5, &[("on_pline", "xabc"), ("on_line", "xde")]),
    (6, 5, &[("on_tline", "xabc"), ("on_line", "xde")]),
    (3, 3, &[("parallelogram", "abcx")]),
    (3, 3, &[("on_circle", "xab"), ("on_line", "xac")]),
    (2, 4, &[("on_bline", "xab"), ("on_line", "xcd")]),
    (2, 3, &[("incenter", "xabc")]),
];
const TOTAL: usize = 114;

static MENU_DEF: LazyLock<Vec<Vec<u8>>> = LazyLock::new(|| {
    let read = |calls: &[(&str, &str)]| calls.iter().filter_map(|c| definition(c.0)).collect();
    MENU.iter().map(|m| read(m.2)).collect()
});

fn call(def: u8, args: impl IntoIterator<Item = u8>) -> Call {
    let mut q = Call { def, ..Call::default() };
    for a in args {
        q.arg[q.narg as usize] = a;
        q.narg += 1;
    }
    q
}

/// How conspicuous x is: lines and circles through x that already pass through two or three points,
/// circles through x centred at one, points of the figure at the same distance from x.
pub fn coincidences(pts: &[Vec2], x: Vec2) -> i32 {
    let n = pts.len();
    let mut d2 = [0.0; MAXP];
    let mut u = [Vec2::default(); MAXP];
    let (mut ix, mut iy) = ([0.0; MAXP], [0.0; MAXP]);
    for i in 0..n {
        u[i] = pts[i] - x;
        d2[i] = u[i].dot(u[i]);
        (ix[i], iy[i]) = (u[i].x / d2[i], u[i].y / d2[i]);
    }
    let mut score = 0;
    let mut seen = 0u64; // points on a line through x that was counted
    for i in 0..n {
        let (mut line, mut circle) = (0, false);
        for j in 0..n {
            if j == i {
                continue;
            }
            if j > i {
                let (p, q) = (u[i].x * u[j].y, u[i].y * u[j].x);
                if (p - q).abs() < 1e-9 * (p.abs() + q.abs()) && seen >> i & 1 == 0 {
                    line += 1;
                    seen |= 1 << j;
                }
                score += ((d2[i] - d2[j]).abs() < 1e-9 * d2[i]) as i32;
            }
            let d = pts[i] - pts[j];
            circle |= (d.x * d.x + d.y * d.y - d2[i]).abs() < 1e-9 * d2[i]; // centred at i
        }
        score += 2 * line + 2 * circle as i32;
    }
    // an inversion centred at x turns circles through x into lines
    for k in 2..n {
        for j in 1..k {
            let (ax, ay) = (ix[k] - ix[j], iy[k] - iy[j]);
            let m = 1e-9 * (ax.abs() + ay.abs());
            let flat = |x: f64, y: f64| {
                let (bx, by) = (x - ix[j], y - iy[j]);
                (ax * by - ay * bx).abs() < m * (bx.abs() + by.abs())
            };
            let hits = ix[..j].iter().zip(&iy[..j]).fold(0u32, |h, (&x, &y)| h + flat(x, y) as u32);
            if hits == 0 {
                continue;
            }
            let (q, r) = (pts[j], pts[k]);
            for (i, p) in pts[..j].iter().enumerate() {
                let l = p.x * (q.y - r.y) + q.x * (r.y - p.y) + r.x * (p.y - q.y);
                score += (flat(ix[i], iy[i]) && l.abs() > 1e-7) as i32;
            }
        }
    }
    score
}

/// A random construction and its point, if it can be drawn.
pub fn random_clause(d: &mut Drawing, rng: &mut u64, recent: bool) -> Option<(Clause, Vec2)> {
    let (mut w, mut k) = (below(rng, TOTAL), 0);
    while w >= MENU[k].0 {
        w -= MENU[k].0;
        k += 1;
    }
    let (_, count, forms) = MENU[k];
    let n = d.p.npt();
    if count > n {
        return None;
    }
    let mut pick = [0u8; 5];
    for i in 0..count {
        pick[i] = loop {
            let a = below(rng, n) as u8;
            if !pick[..i].contains(&a) {
                break a;
            }
        };
    }
    // sometimes insist on the most recent auxiliary point
    if recent && mix(rng) & 1 == 1 {
        let last = (n - 1) as u8;
        if !pick[..count].contains(&last) {
            pick[below(rng, count)] = last;
        }
    }
    let mut c = Clause { first: n as u8, npt: 1, ncall: forms.len() as u8, ..Clause::default() };
    for ((q, form), &def) in c.calls.iter_mut().zip(forms).zip(&MENU_DEF[k]) {
        let point = |b| if b == b'x' { n as u8 } else { pick[(b - b'a') as usize] };
        *q = call(def, form.1.bytes().map(point));
    }
    d.pts.push(Vec2::default());
    let ok = sketch::clause(&c, &mut d.pts, rng);
    let x = d.pts.pop()?;
    let clear = |p: &Vec2| x.far(*p) >= 1e-3;
    (ok && x.x.abs() < 12.0 && x.y.abs() < 12.0 && d.pts.iter().all(clear)).then_some((c, x))
}

/// Appends one auxiliary point to a drawing: the best of `contest` candidates.
pub fn propose(d: &mut Drawing, rng: &mut u64, contest: usize, recent: bool) -> bool {
    if d.p.npt() >= MAXP || d.p.clauses.len() >= MAXP {
        return false;
    }
    let (mut best, mut top, mut entered, mut tries) = (None, -1, 0, 0);
    while entered < contest && tries < 40 * contest {
        tries += 1;
        let Some((c, x)) = random_clause(d, rng, recent) else {
            continue;
        };
        entered += 1;
        let s = if contest > 1 { coincidences(&d.pts, x) } else { 0 };
        if s > top {
            top = s;
            best = Some((c, x));
        }
    }
    best.map(|(c, x)| d.push(x, c)).is_some()
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// ab
    Line,
    /// around a through b
    Centred,
    /// abc
    Through,
}

/// A curve through a point of the figure; `at`: its direction, or its centre.
struct Curve {
    shape: Shape,
    p: [u8; 3],
    at: Vec2,
}

fn put_curve(list: &mut Vec<Curve>, shape: Shape, p: [u8; 3], at: Vec2) {
    let same = |c: &Curve| match (c.shape == Shape::Line, shape == Shape::Line) {
        (true, true) => remainder(c.at.x - at.x, std::f64::consts::PI).abs() < 1e-9,
        (false, false) => c.at.far(at) < 1e-7,
        _ => false,
    };
    if list.len() < 64 && !list.iter().any(same) {
        list.push(Curve { shape, p, at });
    }
}

/// The lines and circles of the figure that pass through point g.
fn curves_through(pts: &[Vec2], g: usize, rng: &mut u64) -> Vec<Curve> {
    let x = pts[g];
    let mut order: Vec<u8> =
        (0..pts.len() as u8).filter(|&i| pts[i as usize].far(x) > 1e-8).collect();
    for i in (1..order.len()).rev() {
        order.swap(i, below(rng, i + 1)); // so that the names of a curve vary
    }
    let mut list = vec![];
    let mut inv = vec![];
    for (i, &a) in order.iter().enumerate() {
        let p = pts[a as usize];
        let u = p - x;
        let d = u.dot(u);
        inv.push(v2(u.x / d, u.y / d));
        for (j, &b) in order.iter().enumerate() {
            let q = pts[b as usize];
            let v = q - x;
            let pq = p.far(q);
            if j == i || pq < 1e-8 {
                continue;
            }
            let (s, t) = (u.x * v.y, u.y * v.x);
            if j < i && (s - t).abs() < 1e-9 * (s.abs() + t.abs()) {
                put_curve(&mut list, Shape::Line, [a, b, 0], v2(u.arg(), 0.0));
            }
            if (pq * pq - d).abs() < 1e-9 * d {
                put_curve(&mut list, Shape::Centred, [a, b, 0], p);
            }
        }
    }
    for c in 2..order.len() {
        for b in 1..c {
            let e = inv[c] - inv[b];
            let l = e.x.abs() + e.y.abs();
            for a in 0..b {
                let h = inv[a] - inv[b];
                if e.cross(h).abs() > 1e-9 * l * (h.x.abs() + h.y.abs()) {
                    continue;
                }
                // the image of a circle is the line q . inv = 1 with q the diameter from g
                let w = inv[b].cross(e);
                if w.abs() < 1e-7 * l {
                    continue; // a line, not a circle
                }
                let centre = v2(x.x + e.y / w / 2.0, x.y - e.x / w / 2.0);
                put_curve(&mut list, Shape::Through, [order[a], order[b], order[c]], centre);
            }
        }
    }
    list
}

/// A phantom: a point of the goal, constructed again from two curves that seem to pass through it.
/// If the new point can be shown to have the property, and to be the old one, that is a proof.
pub fn phantom(d: &mut Drawing, rng: &mut u64) -> bool {
    let n = d.p.npt();
    let Some(goal) = d.p.goal.filter(|_| n < MAXP && d.p.clauses.len() < MAXP) else {
        return false;
    };
    let g = goal.points()[below(rng, goal.n as usize)] as usize;
    let c = &d.p.clauses[d.p.owner[g] as usize];
    if c.npt != 1 || c.calls[0].narg < 3 {
        return false; // a free point
    }
    let list = curves_through(&d.pts, g, rng);
    let m = list.len();
    if m < 2 {
        return false;
    }
    let i = below(rng, m);
    let j = (i + 1 + below(rng, m - 1)) % m;
    let mut c = Clause { npt: 1, ncall: 2, ..Clause::default() };
    for (q, u) in c.calls.iter_mut().zip([&list[i], &list[j]]) {
        let (name, narg) = match u.shape {
            Shape::Line => ("on_line", 2),
            Shape::Centred => ("on_circle", 2),
            Shape::Through => ("on_circum", 3),
        };
        let args = std::iter::once(n as u8).chain(u.p[..narg].iter().copied());
        *q = call(definition(name).unwrap_or(0), args);
    }
    d.push(d.pts[g], c);
    true
}
