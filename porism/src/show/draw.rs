//! A proof as an animated drawing, in one SVG file without scripts.
//!
//! Top left, the figure is drawn hypothesis by hypothesis; then every deduction lights up the
//! triangle, circle or line it is about. Top right, the same steps in words. Below, the argument as
//! a piano roll: a row for every theorem, a note for every use of it, a thread from each fact to
//! where it is used.

use super::prose::{Row, lines, point, rule};
use super::{Points, Premise, Proof, Step};
use crate::check::relation::System;
use crate::language::{Call, Clause, Fact, Problem, definition};
use std::f64::consts::PI;
use std::fmt::Write;

/// Short names for the rows of the piano roll.
const SHORT: [(&str, &str); 26] = [
    ("given", "given"),
    ("line", "parallels"),
    ("circle", "inscribed angles"),
    ("isosceles", "base angles"),
    ("base-angles", "base angles, converse"),
    ("centre", "angle at the centre"),
    ("on-circle", "centre, converse"),
    ("perpendicular-bisector", "perpendicular bisector"),
    ("AA", "similar, AA"),
    ("SAS", "similar, SAS"),
    ("SSS", "similar, SSS"),
    ("bisector", "bisector theorem"),
    ("bisector-converse", "bisector, converse"),
    ("thales", "Thales"),
    ("thales-converse", "Thales, converse"),
    ("between", "between"),
    ("straight", "triangle inequality"),
    ("scale", "rational ratio"),
    ("pythagoras", "Pythagoras"),
    ("stewart", "Stewart"),
    ("stewart-converse", "Stewart, converse"),
    ("power-converse", "power, converse"),
    ("sines", "law of sines"),
    ("arcsine", "equal sines"),
    ("same-point", "curves cross once"),
    ("ceva", "Ceva"),
];

/// Constructions whose equal lengths are the radii of a circle one would draw.
const ROUND: [&str; 12] = [
    "circle",
    "circumcenter",
    "on_circle",
    "intersection_lc",
    "intersection_cc",
    "tangent",
    "cc_tangent0",
    "cc_tangent",
    "incenter2",
    "excenter2",
    "ninepoints",
    "2l1c",
];

/// Colours: what is given is ink, what follows blue, what is invented orange, the goal green.
struct Theme {
    surface: &'static str,
    border: &'static str,
    ink: &'static str,
    quiet: &'static str,
    faint: &'static str,
    grid: &'static str,
    follows: &'static str,
    invented: &'static str,
    proved: &'static str,
}

const LIGHT: Theme = Theme {
    surface: "#ffffff",
    border: "#d1d9e0",
    ink: "#1f2328",
    quiet: "#59636e",
    faint: "#9aa4ae",
    grid: "#e6eaef",
    follows: "#257de0",
    invented: "#f47230",
    proved: "#00b894",
};
const DARK: Theme = Theme {
    surface: "#0d1117",
    border: "#3d444d",
    ink: "#f0f6fc",
    quiet: "#9198a1",
    faint: "#656c76",
    grid: "#21262d",
    follows: "#338ced",
    invented: "#e76624",
    proved: "#00a888",
};

const STYLE: &str = r#"
svg{font-family:system-ui,-apple-system,"Segoe UI",Helvetica,Arial,sans-serif}
.mono{font-family:ui-monospace,SFMono-Regular,"SF Mono",Menlo,Consolas,monospace}
.fx{transform-box:fill-box;transform-origin:center}
.on{animation:on .4s ease both}
.pop{animation:pop .45s cubic-bezier(.2,.9,.3,1.4) both}
.draw{stroke-dasharray:1 1;animation:draw .7s ease-out both}
.hit{opacity:0;animation:hit .8s ease-out both}
.thread{animation:thread .9s ease-out both}
.live{opacity:0;animation:live 2.6s ease-out infinite}
.flow{opacity:0}
@keyframes on{from{opacity:0}}
@keyframes pop{from{opacity:0;transform:scale(0)}}
@keyframes draw{from{stroke-dashoffset:1}}
@keyframes hit{0%{opacity:0}18%{opacity:1}100%{opacity:0}}
@keyframes thread{0%{opacity:0}25%{opacity:1}}
@keyframes live{0%{opacity:.8;transform:scale(.4)}100%{opacity:0;transform:scale(2.8)}}
@media (prefers-reduced-motion:reduce){*{animation:none!important}.flow{display:none}}"#;

const WIDTH: f64 = 1040.0;
const FIGURE: f64 = 470.0;
const LEFT: f64 = 24.0;
const TOP: f64 = 30.0;

/// Adds to the drawing; writing to a string cannot fail.
macro_rules! put {
    ($out:expr, $($text:tt)*) => { let _ = write!($out, $($text)*); };
}

/// A number with one decimal, or none if it is zero.
fn f(x: f64) -> String {
    let text = format!("{x:.1}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.into() }
}

fn seconds(x: f64) -> String {
    format!("{x:.2}s")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

// ---------- shapes ----------

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// a line through points
    Line,
    /// a circle about the first point through the second
    About,
    /// a circle through three
    Through,
    /// a triangle
    Area,
}
use Kind::*;

#[derive(Clone)]
struct Shape {
    kind: Kind,
    points: Vec<String>,
}

fn shape(kind: Kind, points: &[String]) -> Shape {
    Shape { kind, points: points.to_vec() }
}

fn segments(points: &[String]) -> Vec<Shape> {
    points.chunks_exact(2).map(|p| shape(Line, p)).collect()
}

/// What one would draw for a hypothesis or a goal.
fn shapes_of_fact(fact: &Fact, circles: bool) -> Vec<Shape> {
    let p = &fact.args[..];
    match fact.predicate.as_str() {
        "coll" | "midp" => vec![shape(Line, p)],
        "cyclic" => vec![shape(Through, p)],
        "cong" if circles && p[0] == p[2] => vec![shape(About, &p[..2])],
        "simtri" | "contri" => vec![shape(Area, &p[..3]), shape(Area, &p[3..])],
        _ => segments(p),
    }
}

/// How strongly a hypothesis is drawn, the strongest first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Look {
    Strong,
    Weak,
    Dashed,
    Invented,
}

/// The figure itself is strong, helper lines are weak or dashed.
fn look_of(call: &Call) -> Look {
    let made = definition(&call.name).map_or(0, |d| d.made.split(' ').count());
    match call.name.as_str() {
        _ if made == call.args.len() => Look::Strong,
        "circle" | "circumcenter" => Look::Strong,
        "reflect" | "mirror" => Look::Dashed,
        _ => Look::Weak,
    }
}

/// What one would draw for a construction.
fn shapes_of_call(call: &Call) -> Vec<Shape> {
    let Some(d) = definition(&call.name) else {
        return vec![];
    };
    let made: Vec<&str> = d.made.split(' ').collect();
    let n = call.args.len();
    if made.len() == call.params().len() && n > 1 {
        let side = |i: usize| shape(Line, &[call.args[i].clone(), call.args[(i + 1) % n].clone()]);
        return (0..n).map(side).collect();
    }
    let value = |w: &str| call.value(w).unwrap_or("").to_string();
    if ["reflect", "mirror"].contains(&call.name.as_str()) {
        return vec![shape(Line, &[value("a"), value("x")])];
    }
    let facts: Vec<Vec<&str>> =
        d.facts.split(", ").filter(|f| !f.is_empty()).map(|f| f.split(' ').collect()).collect();
    let middle = |w: &str| facts.iter().any(|f| f[0] == "coll" && f[1] == w);
    let mut out = vec![];
    for fact in &facts {
        let names = &fact[1..];
        let letter = |w: &&&str| w.bytes().all(|c| c.is_ascii_lowercase());
        let args: Vec<String> = names.iter().filter(letter).map(|w| value(w)).collect();
        match fact[0] {
            "cong" => {
                if ROUND.contains(&d.name) && names[0] == names[2] && !middle(names[0]) {
                    out.push(shape(About, &args[..2]));
                }
            }
            "eqangle" => {
                let mut own = names.to_vec();
                own.sort();
                own.dedup();
                let new = made.iter().find(|w| names.contains(w));
                if let (Some(new), 4) = (new, own.len()) {
                    // a bisector
                    let count = |w: &&&str| names.iter().filter(|x| x == w).count();
                    let corner = own.iter().filter(|w| !made.contains(w)).max_by_key(count);
                    let corner = corner.map_or(String::new(), |w| value(w));
                    out.push(shape(Line, &[corner, value(new)]));
                }
            }
            predicate => {
                let fact = Fact { predicate: predicate.into(), args, numbers: vec![] };
                out.extend(shapes_of_fact(&fact, true));
            }
        }
    }
    out
}

/// What a deduction is about.
fn shapes_of_step(step: &Step) -> Vec<Shape> {
    let p = &step.points[..];
    let mut claimed: Vec<[String; 2]> =
        step.claim.pairs().map(|(_, a, b)| [a.to_string(), b.to_string()]).collect();
    match step.rule.as_str() {
        "AA" | "SAS" | "SSS" => return vec![shape(Area, &p[..3]), shape(Area, &p[3..])],
        "isosceles" | "base-angles" | "median" => return vec![shape(Area, &p[..3])],
        "circle" => return vec![shape(Through, p)],
        "centre" | "on-circle" => {
            let radius = [p[1].clone(), p[3].clone()];
            return vec![shape(About, &p[..2]), shape(Area, &p[..3]), shape(Line, &radius)];
        }
        "line" => return vec![shape(Line, p)],
        "sines" | "arcsine" => {
            // a walk from corner to corner
            for c in p.chunks_exact(3) {
                claimed.extend([0, 2].map(|i| [c[1].clone(), c[i].clone()]));
            }
        }
        _ => (),
    }
    claimed.sort();
    claimed.dedup();
    let mut out: Vec<Shape> = claimed.iter().map(|pair| shape(Line, pair)).collect();
    if step.rule == "same-point" {
        let circle = |o: String| shape(About, &[o, p[0].clone()]);
        out.extend(step.premises.iter().flat_map(centres).map(circle));
    }
    out
}

/// The points that a premise says are equally far from two others.
fn centres(premise: &Premise) -> Vec<String> {
    let pairs: Vec<_> = premise.claim.pairs().collect();
    match pairs[..] {
        [(_, a, b), (_, c, d)] if premise.claim.system == System::Log => {
            [a, b].into_iter().filter(|x| [c, d].contains(x)).map(String::from).collect()
        }
        _ => vec![],
    }
}

// ---------- coordinates ----------

type Xy = [f64; 2];

fn dist(a: Xy, b: Xy) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The two points that are farthest apart, the first of several such pairs.
fn farthest(points: &[Xy]) -> (Xy, Xy) {
    let mut best = (-1.0, ([0.0; 2], [0.0; 2]));
    for (i, &a) in points.iter().enumerate() {
        for &b in &points[i + 1..] {
            if dist(a, b) > best.0 {
                best = (dist(a, b), (a, b));
            }
        }
    }
    best.1
}

/// Diagram coordinates to pixels, and shapes to path data.
struct Canvas<'a> {
    at: &'a Points,
    corner: Xy,
    size: Xy,
    scale: f64,
    shift: Xy,
}

impl<'a> Canvas<'a> {
    fn new<'s>(at: &'a Points, corner: Xy, size: Xy, keep: impl Iterator<Item = &'s Shape>) -> Self {
        let mut c = Canvas { at, corner, size, scale: 1.0, shift: [0.0; 2] };
        let mut inside: Vec<Xy> = at.iter().map(|p| p.1).collect();
        c.fit(&inside);
        for s in keep.filter(|s| matches!(s.kind, About | Through)) {
            // circles count too, unless they would make the rest small
            let before = c.scale;
            let ([x, y], r) = c.circle(s);
            inside.extend([[x - r, y - r], [x + r, y + r]]);
            c.fit(&inside);
            if c.scale <= 0.75 * before {
                inside.truncate(inside.len() - 2);
            }
        }
        c.fit(&inside);
        c
    }

    fn fit(&mut self, points: &[Xy]) {
        let range = |i: usize| {
            let start = (f64::INFINITY, f64::NEG_INFINITY);
            points.iter().fold(start, |(lo, hi), p| (lo.min(p[i]), hi.max(p[i])))
        };
        let ((x0, x1), (y0, y1)) = (range(0), range(1));
        self.scale = (self.size[0] / (x1 - x0)).min(self.size[1] / (y1 - y0));
        let middle = |i: usize| (2.0 * self.corner[i] + self.size[i]) / 2.0;
        self.shift = [
            middle(0) - self.scale * (x1 + x0) / 2.0,
            middle(1) + self.scale * (y1 + y0) / 2.0,
        ];
    }

    fn raw(&self, name: &str) -> Xy {
        self.at.iter().find(|p| p.0 == name).map_or([0.0; 2], |p| p.1)
    }
    fn pixel(&self, p: Xy) -> Xy {
        [self.shift[0] + self.scale * p[0], self.shift[1] - self.scale * p[1]]
    }
    fn point(&self, name: &str) -> Xy {
        self.pixel(self.raw(name))
    }
    fn corners(&self, s: &Shape) -> Vec<Xy> {
        s.points.iter().map(|p| self.point(p)).collect()
    }

    fn circle(&self, s: &Shape) -> (Xy, f64) {
        let (a, b) = (self.raw(&s.points[0]), self.raw(&s.points[1]));
        if s.kind == About {
            return (a, dist(a, b));
        }
        let c = self.raw(&s.points[2]);
        let ([bx, by], [cx, cy]) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
        let d = 2.0 * (bx * cy - by * cx);
        let (bb, cc) = (bx * bx + by * by, cx * cx + cy * cy);
        let (x, y) = ((cy * bb - by * cc) / d, (bx * cc - cx * bb) / d);
        ([a[0] + x, a[1] + y], x.hypot(y))
    }

    fn path(&self, s: &Shape) -> String {
        let show = |p: &Xy| format!("{} {}", f(p[0]), f(p[1]));
        match s.kind {
            Line => {
                let (a, b) = farthest(&self.corners(s));
                format!("M{}L{}", show(&a), show(&b))
            }
            Area => {
                let corners: Vec<String> = self.corners(s).iter().map(show).collect();
                format!("M{}Z", corners.join("L"))
            }
            About | Through => {
                let (centre, radius) = self.circle(s);
                let ([cx, cy], r) = (self.pixel(centre), f(radius * self.scale));
                let start = self.point(&s.points[(s.kind == About) as usize]);
                let end = [2.0 * cx - start[0], 2.0 * cy - start[1]];
                let arc = format!("A{r} {r} 0 1 1");
                format!("M{0}{arc} {1}{arc} {0}", show(&start), show(&end))
            }
        }
    }

    /// Equal for shapes that look the same.
    fn look(&self, s: &Shape) -> Vec<[i64; 2]> {
        let round = |x: f64| x.round_ties_even() as i64;
        if matches!(s.kind, Line | Area) {
            let mut out: Vec<_> = self.corners(s).iter().map(|p| p.map(round)).collect();
            out.sort();
            return out;
        }
        let (centre, radius) = self.circle(s);
        vec![self.pixel(centre).map(round), [round(radius * self.scale), i64::MAX]]
    }

    /// Points along a shape, in pixels.
    fn trail(&self, s: &Shape) -> Vec<Xy> {
        const STEP: f64 = 5.0;
        if matches!(s.kind, Line | Area) {
            let mut corners = self.corners(s);
            if s.kind == Line {
                let (a, b) = farthest(&corners);
                corners = vec![a, b];
            }
            let along = |w: &[Xy]| {
                let (a, b) = (w[0], w[1]);
                let n = ((dist(a, b) / STEP) as usize).max(1);
                let part = move |i: usize, k: usize| a[k] + (b[k] - a[k]) * i as f64 / n as f64;
                (0..n).map(move |i| [part(i, 0), part(i, 1)]).collect::<Vec<_>>()
            };
            return corners.windows(2).flat_map(along).collect();
        }
        let (centre, radius) = self.circle(s);
        let ([cx, cy], r) = (self.pixel(centre), radius * self.scale);
        let n = ((2.0 * PI * r / STEP) as usize).max(8);
        let turn = |i: usize| i as f64 * (2.0 * PI / n as f64);
        (0..n).map(|i| [cx + r * turn(i).cos(), cy + r * turn(i).sin()]).collect()
    }
}

/// Turns the diagram so that the second and third point lie on a level, the first above.
pub fn upright(points: &mut Points, problem: &Problem) {
    let at = |n: &String| points.iter().find(|p| p.0 == *n).map(|p| p.1);
    let first: Vec<Xy> = problem.points.iter().filter_map(at).take(3).collect();
    let &[a, b, c] = &first[..] else {
        return;
    };
    let mut turn = -(c[1] - b[1]).atan2(c[0] - b[0]);
    if turn.sin() * (a[0] - b[0]) + turn.cos() * (a[1] - b[1]) < 0.0 {
        turn += PI;
    }
    let (sin, cos) = (turn.sin(), turn.cos());
    for (_, [x, y]) in points {
        (*x, *y) = (cos * *x - sin * *y, sin * *x + cos * *y);
    }
}

/// A free spot next to every point: as far as possible from curves, points and labels.
fn labels(canvas: &Canvas, names: &[String], drawn: &[&Shape]) -> Vec<Xy> {
    const SIZE: f64 = 14.0;
    const FAR: f64 = 40.0;
    let ink: Vec<Xy> = drawn.iter().flat_map(|s| canvas.trail(s)).collect();
    let dots: Vec<Xy> = names.iter().map(|n| canvas.point(n)).collect();
    let mut placed: Vec<Xy> = vec![];
    for &dot in &dots {
        let near: Vec<Xy> = ink.iter().copied().filter(|&p| dist(p, dot) < FAR).collect();
        let (mut best, mut spot) = (-1.0, dot);
        for reach in [0.95, 1.2] {
            for i in 0..24 {
                let angle = i as f64 * PI / 12.0;
                let at = [
                    dot[0] + reach * SIZE * angle.cos(),
                    dot[1] + reach * SIZE * angle.sin(),
                ];
                let ink = near.iter().map(|&p| dist(p, at));
                let others = dots.iter().filter(|&&d| d != dot).map(|&d| 1.2 * dist(d, at));
                let words = placed.iter().map(|&q| 0.6 * dist(q, at));
                let clear = ink.chain(others).chain(words).fold(FAR, f64::min);
                if clear > best + 0.8 {
                    (best, spot) = (clear, at);
                }
            }
        }
        placed.push(spot);
    }
    placed
}

// ---------- the drawing ----------

/// A proof with the times, in seconds, at which its parts appear.
struct Scene<'a> {
    proof: &'a Proof,
    colour: &'static Theme,
    invented: &'a [String],
    /// when each step appears
    time: Vec<f64>,
    goal: f64,
}

impl Scene<'_> {
    fn delay(&self, t: f64) -> String {
        format!("style=\"animation-delay:{}\"", seconds(t))
    }
    fn is_invented(&self, points: &[String]) -> bool {
        points.iter().any(|p| self.invented.contains(p))
    }
}

/// Draws a proof. `auxiliary` names the points the search added.
pub fn svg(
    proof: &Proof,
    dark: bool,
    title: &str,
    auxiliary: &[String],
) -> Result<String, String> {
    let problem = Problem::parse(&proof.problem)?;
    let clauses = &problem.clauses;
    let given = |s: &&Step| s.rule == "given";
    let deductions = proof.steps.iter().filter(|s| !given(s)).count();
    let old = |c: &&Clause| !c.points.iter().any(|p| auxiliary.contains(p));
    let own = clauses.iter().filter(old).count();

    // when things happen
    let each = (2.8 / clauses.len().max(1) as f64).min(0.3);
    let invent = 0.4 + each * own as f64 + 0.9;
    let time = |i: usize| {
        if i < own { 0.4 + each * i as f64 } else { invent + 0.5 * (i - own) as f64 }
    };
    let clause_time: Vec<f64> = (0..clauses.len()).map(time).collect();
    let pause = if clauses.len() > own { 1.3 } else { 0.9 };
    let start = clause_time.iter().copied().fold(0.0, f64::max) + pause;
    let pace = (7.5 / deductions.max(1) as f64).max(0.13).min(0.6);
    let made_at = |p: &String| {
        let k = clauses.iter().position(|c| c.points.contains(p));
        k.map_or(0.0, |k| clause_time[k])
    };
    let mut done = 0;
    let when = |s: &Step| {
        if s.rule == "given" {
            return s.points.iter().map(made_at).fold(0.0, f64::max) + 0.1;
        }
        done += 1;
        start + pace * (done - 1) as f64
    };
    let time: Vec<f64> = proof.steps.iter().map(when).collect();
    let goal = start + pace * deductions as f64 + 0.2;
    let colour = if dark { &DARK } else { &LIGHT };
    let scene = Scene { proof, colour, invented: auxiliary, time, goal };

    let mut out = figure(&scene, &problem, &clause_time, &made_at);
    let x0 = LEFT + FIGURE + 26.0;
    let mut y = 44.0;
    if !title.is_empty() {
        put!(
            out,
            "<text x=\"{x0}\" y=\"44.0\" font-size=\"16\" font-weight=\"650\" fill=\"{}\">{}</text>",
            colour.ink,
            escape(title)
        );
        y += 22.0;
    }
    let rows = lines(proof);
    ledger(&scene, &rows, &mut out, x0, y + 4.0);
    let bottom = roll(&scene, &mut out, TOP + FIGURE + 16.0);

    let height = (bottom + 22.0) as i64;
    let name = [title, &proof.name, "A proof"].into_iter().find(|n| !n.is_empty()).unwrap_or("");
    let names: Vec<String> = auxiliary.iter().map(|p| point(p)).collect();
    let extra = match names.len() {
        0 => String::new(),
        _ => format!(", auxiliary points {}", names.join(", ")),
    };
    let givens = proof.steps.len() - deductions;
    let conclusion = rows.last().map_or("", |r| &r.claim);
    let words = format!(
        "{givens} given facts, {deductions} deductions{extra}. Conclusion: {conclusion}."
    );
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {WIDTH} {height}\" \
         width=\"{WIDTH}\" height=\"{height}\" role=\"img\" aria-labelledby=\"t d\">\
         <title id=\"t\">{}: animated proof</title><desc id=\"d\">{}</desc><style>{STYLE}</style>\
         <rect x=\".5\" y=\".5\" width=\"{}\" height=\"{}\" rx=\"12\" fill=\"{}\" stroke=\"{}\"/>\
         {out}</svg>\n",
        escape(name),
        escape(&words),
        WIDTH - 1.0,
        height - 1,
        colour.surface,
        colour.border,
    ))
}

/// A shape of the figure, the clause it comes from, and how it is drawn.
type Drawn = (Shape, usize, Look);

/// Everything one would draw for the hypotheses.
fn drawn(problem: &Problem, invented: &[String]) -> Vec<Drawn> {
    let mut out = vec![];
    for (k, clause) in problem.clauses.iter().enumerate() {
        let new = clause.points.iter().any(|p| invented.contains(p));
        for call in &clause.calls {
            let look = if new { Look::Invented } else { look_of(call) };
            let shapes = shapes_of_call(call).into_iter();
            let real = shapes.filter(|s| s.points.iter().any(|p| *p != s.points[0]));
            out.extend(real.map(|s| (s, k, look)));
        }
    }
    out
}

/// The canvas on which the figure fits; the given shapes matter more than the invented ones.
fn frame<'a>(at: &'a Points, all: &[Drawn], corner: Xy, size: Xy) -> Canvas<'a> {
    let invented = |h: &&Drawn| h.2 == Look::Invented;
    let keep = all.iter().filter(|h| !invented(h)).chain(all.iter().filter(invented));
    Canvas::new(at, corner, size, keep.map(|h| &h.0))
}

/// Of two equal shapes the stronger one stays; the strongest come last, on top.
fn strongest<'a>(canvas: &Canvas, all: &'a [Drawn]) -> impl Iterator<Item = &'a Drawn> {
    let mut order: Vec<&Drawn> = all.iter().collect();
    order.sort_by_key(|h| h.2);
    let mut seen: Vec<Vec<[i64; 2]>> = vec![];
    order.retain(|h| {
        let look = canvas.look(&h.0);
        let new = !seen.contains(&look);
        if new {
            seen.push(look);
        }
        new
    });
    order.into_iter().rev()
}

/// A stroke for programs that draw by themselves: a segment (x, y, x, y), a circle (x, y, radius)
/// or a triangle (six numbers). `look`: 0 given, 1 helper, 2 dashed, 3 invented, 4 goal, 5 step.
pub struct Mark {
    pub look: u8,
    pub at: Vec<f64>,
}

/// A point and the middle of its name.
pub struct Dot {
    pub name: String,
    pub at: Xy,
    pub tag: Xy,
    pub invented: bool,
}

pub struct Outline {
    pub dots: Vec<Dot>,
    pub marks: Vec<Mark>,
    /// what each step of the proof is about
    pub steps: Vec<Vec<Mark>>,
}

/// The figure of a proof as numbers, in a square of side `size` with y downwards.
pub fn outline(proof: &Proof, invented: &[String], size: f64) -> Result<Outline, String> {
    const MARGIN: f64 = 24.0;
    let problem = Problem::parse(&proof.problem)?;
    let hypotheses = drawn(&problem, invented);
    let inside = size - 2.0 * MARGIN;
    let canvas = frame(&proof.points, &hypotheses, [MARGIN; 2], [inside; 2]);
    let mark = |s: &Shape, look: u8| {
        let at = match s.kind {
            Line => {
                let (a, b) = farthest(&canvas.corners(s));
                vec![a[0], a[1], b[0], b[1]]
            }
            Area => canvas.corners(s).concat(),
            About | Through => {
                let (centre, radius) = canvas.circle(s);
                let [x, y] = canvas.pixel(centre);
                vec![x, y, radius * canvas.scale]
            }
        };
        Mark { look, at }
    };
    let goal = problem.goal.as_ref().map_or(vec![], |g| shapes_of_fact(g, false));
    let mut marks: Vec<Mark> =
        strongest(&canvas, &hypotheses).map(|h| mark(&h.0, h.2 as u8)).collect();
    marks.extend(goal.iter().map(|s| mark(s, 4)));
    let all: Vec<&Shape> = hypotheses.iter().map(|h| &h.0).chain(&goal).collect();
    let dot = |(name, tag): (&String, Xy)| Dot {
        name: point(name),
        at: canvas.point(name),
        tag,
        invented: invented.contains(name),
    };
    let steps = |s: &Step| shapes_of_step(s).iter().map(|s| mark(s, 5)).collect();
    Ok(Outline {
        dots: problem.points.iter().zip(labels(&canvas, &problem.points, &all)).map(dot).collect(),
        marks,
        steps: proof.steps.iter().map(steps).collect(),
    })
}

/// The figure, its deductions one after another, its points and their names.
fn figure(
    scene: &Scene,
    problem: &Problem,
    clause_time: &[f64],
    made_at: &dyn Fn(&String) -> f64,
) -> String {
    const MARGIN: f64 = 24.0;
    let colour = scene.colour;
    let hypotheses = drawn(problem, scene.invented);
    let goal = problem.goal.as_ref().map_or(vec![], |g| shapes_of_fact(g, false));
    let canvas = frame(
        &scene.proof.points,
        &hypotheses,
        [LEFT + MARGIN, TOP + MARGIN],
        [FIGURE - 2.0 * MARGIN, FIGURE - 20.0 - 2.0 * MARGIN],
    );
    let mut out = format!(
        "<clipPath id=\"panel\"><rect x=\"{LEFT}\" y=\"{TOP}\" width=\"{FIGURE}\" height=\"{}\" \
         rx=\"8\"/></clipPath><g clip-path=\"url(#panel)\"><g fill=\"none\">",
        FIGURE - 12.0
    );
    for (s, clause, look) in strongest(&canvas, &hypotheses) {
        let (ink, faint, new) = (colour.ink, colour.faint, colour.invented);
        let look = match look {
            Look::Strong => {
                format!("class=\"draw\" pathLength=\"1\" stroke=\"{ink}\" stroke-width=\"1.5\"")
            }
            Look::Weak => {
                format!("class=\"draw\" pathLength=\"1\" stroke=\"{faint}\" stroke-width=\"1.2\"")
            }
            Look::Dashed => format!(
                "class=\"on\" stroke=\"{faint}\" stroke-width=\"1.1\" stroke-dasharray=\"2 4\""
            ),
            Look::Invented => {
                format!("class=\"draw\" pathLength=\"1\" stroke=\"{new}\" stroke-width=\"1.4\"")
            }
        };
        put!(out, "<path {look} d=\"{}\" {}/>", canvas.path(s), scene.delay(clause_time[*clause]));
    }
    for (step, &t) in scene.proof.steps.iter().zip(&scene.time) {
        if step.rule == "given" {
            continue;
        }
        let (blue, delay) = (colour.follows, scene.delay(t));
        let shapes = shapes_of_step(step);
        let join = |areas: bool| -> String {
            shapes.iter().filter(|s| (s.kind == Area) == areas).map(|s| canvas.path(s)).collect()
        };
        let (areas, curves) = (join(true), join(false));
        if !areas.is_empty() {
            put!(
                out,
                "<path class=\"hit\" d=\"{areas}\" fill=\"{blue}\" fill-opacity=\".22\" \
                 stroke=\"{blue}\" stroke-width=\"1.6\" stroke-linejoin=\"round\" {delay}/>"
            );
        }
        if !curves.is_empty() {
            put!(
                out,
                "<path class=\"hit\" d=\"{curves}\" stroke=\"{blue}\" stroke-width=\"2.4\" \
                 stroke-linecap=\"round\" {delay}/>"
            );
        }
    }
    for s in &goal {
        let green = colour.proved;
        let area = format!("fill=\"{green}\" fill-opacity=\".15\" ");
        put!(
            out,
            "<path class=\"draw\" d=\"{}\" pathLength=\"1\" {}stroke=\"{green}\" \
             stroke-width=\"2.6\" stroke-linecap=\"round\" {}/>",
            canvas.path(s),
            if s.kind == Area { &area } else { "" },
            scene.delay(scene.goal)
        );
    }
    put!(
        out,
        "</g><g font-size=\"14\" font-style=\"italic\" \
         font-family=\"Georgia,'Times New Roman',serif\" fill=\"{}\">",
        colour.ink
    );
    let all: Vec<&Shape> = hypotheses.iter().map(|h| &h.0).chain(&goal).collect();
    let spots = labels(&canvas, &problem.points, &all);
    for (name, [u, v]) in problem.points.iter().zip(spots) {
        let [x, y] = canvas.point(name).map(f);
        let when = scene.delay(made_at(name) + 0.15);
        let new = scene.invented.contains(name);
        let (fill, r) = if new { (colour.invented, 4.5) } else { (colour.ink, 3.2) };
        if new {
            put!(
                out,
                "<circle class=\"fx live\" cx=\"{x}\" cy=\"{y}\" r=\"9\" fill=\"none\" \
                 stroke=\"{fill}\" stroke-width=\"1.6\" {when}/>"
            );
        }
        put!(
            out,
            "<circle class=\"pop fx\" cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"{fill}\" \
             stroke=\"{}\" stroke-width=\"1.4\" {when}/>\
             <text class=\"on\" x=\"{}\" y=\"{}\" text-anchor=\"middle\"{} {when}>{}</text>",
            colour.surface,
            f(u),
            f(v + 4.5),
            if new { " font-weight=\"700\"" } else { "" },
            point(name)
        );
    }
    out + "</g></g>"
}

/// The proof in words; older lines scroll away.
fn ledger(scene: &Scene, rows: &[Row], out: &mut String, x0: f64, y0: f64) {
    const PITCH: f64 = 19.0;
    let (x1, y1) = (WIDTH - 24.0, TOP + FIGURE - 24.0);
    let colour = scene.colour;
    let window = ((y1 - y0) / PITCH) as usize;
    let when: Vec<f64> =
        rows.iter().map(|r| r.step.map_or(scene.goal, |i| scene.time[i])).collect();
    let hidden = rows.len().saturating_sub(window);
    let total = when.last().unwrap_or(&0.0) + 0.2;
    let wide = x1 - x0 + 8.0;
    let left = x0 - 4.0;
    if hidden > 0 {
        *out += "<style>@keyframes scroll{0%{transform:none}";
        for k in 0..hidden {
            // row window + k arrives, everything moves up
            let t = when[window + k];
            for (t, k) in [(t - 0.12, k), (t, k + 1)] {
                let up = f(-(k as f64) * PITCH);
                put!(out, "{:.2}%{{transform:translateY({up}px)}}", 100.0 * t / total);
            }
        }
        *out += "}</style>";
    }
    put!(
        out,
        "<clipPath id=\"words\"><rect x=\"{left}\" y=\"{}\" width=\"{wide}\" height=\"{}\"/>\
         </clipPath><linearGradient id=\"fade\" x2=\"0\" y2=\"1\"><stop stop-color=\"{}\"/>\
         <stop offset=\"1\" stop-color=\"{}\" stop-opacity=\"0\"/></linearGradient>\
         <g clip-path=\"url(#words)\"><g font-size=\"12.5\" ",
        f(y0 - 4.0),
        f(window as f64 * PITCH + 4.0),
        colour.surface,
        colour.surface
    );
    if hidden > 0 {
        put!(
            out,
            "style=\"transform:translateY({}px);animation:scroll {} linear both\"",
            f(-(hidden as f64) * PITCH),
            seconds(total)
        );
    }
    *out += ">";
    for (k, (row, &t)) in rows.iter().zip(&when).enumerate() {
        let y = y0 + (k as f64 + 0.72) * PITCH;
        let last = row.step.is_none();
        put!(out, "<g class=\"on\" {}>", scene.delay(t));
        if last {
            put!(
                out,
                "<rect x=\"{left}\" y=\"{}\" width=\"{wide}\" height=\"{PITCH:.1}\" rx=\"4\" \
                 fill=\"{}\" fill-opacity=\".16\"/>",
                f(y - 13.5),
                colour.proved
            );
        }
        let reason = row.reason.split(':').next().unwrap_or("");
        let ink = if reason == "given" && !last { colour.quiet } else { colour.ink };
        let weight = if last { " font-weight=\"650\"" } else { "" };
        let reason = if last { "proved".into() } else { escape(reason) };
        let (y, quiet) = (f(y), colour.quiet);
        put!(
            out,
            "<text x=\"{}\" y=\"{y}\" text-anchor=\"end\" fill=\"{quiet}\">{}</text>\
             <text x=\"{}\" y=\"{y}\" fill=\"{ink}\"{weight}>{}</text>\
             <text x=\"{x1}\" y=\"{y}\" text-anchor=\"end\" fill=\"{quiet}\">{reason}</text></g>",
            x0 + 18.0,
            row.number,
            x0 + 28.0,
            escape(&cut(&row.claim, 40))
        );
    }
    *out += "</g>";
    if hidden > 0 {
        let y = f(y0 - 4.0);
        put!(
            out,
            "<rect x=\"{left}\" y=\"{y}\" width=\"{wide}\" height=\"26\" fill=\"url(#fade)\"/>"
        );
    }
    *out += "</g>";
}

fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.into();
    }
    let short: String = text.chars().take(most - 1).collect();
    format!("{}…", short.trim_end())
}

/// A row for every theorem, a note for every use, a thread from every fact to its uses. Returns
/// where it ends.
fn roll(scene: &Scene, out: &mut String, top: f64) -> f64 {
    const PITCH: f64 = 13.0;
    let (steps, colour) = (&scene.proof.steps, scene.colour);
    let right = WIDTH - 24.0;
    let mut rows = vec!["given"];
    for s in steps {
        if !rows.contains(&s.rule.as_str()) {
            rows.push(&s.rule);
        }
    }
    rows.push("goal");
    let x0 = LEFT + 146.0;
    // hypotheses stand closer together than deductions
    let givens = steps.iter().filter(|s| s.rule == "given").count() as f64;
    let units = 0.55 * givens + steps.len() as f64 - givens + 1.0;
    let wide = ((right - 14.0 - x0) / units).min(26.0);
    let mut x = x0 + 6.0;
    let mut xs = vec![];
    for s in steps {
        xs.push(x);
        x += wide * if s.rule == "given" { 0.55 } else { 1.0 };
    }
    let goal_x = x + 0.2 * wide;
    let row_y = |k: usize| top + (k as f64 + 0.5) * PITCH;
    let y_of = |rule: &str| row_y(rows.iter().position(|r| *r == rule).unwrap_or(0));

    put!(out, "<g font-size=\"11\" fill=\"{}\" text-anchor=\"end\">", colour.quiet);
    for (k, name) in rows.iter().enumerate() {
        let short = SHORT.iter().find(|s| s.0 == *name).map_or(rule(name), |s| s.1);
        let y = f(row_y(k) + 3.8);
        put!(out, "<text x=\"{}\" y=\"{y}\">{}</text>", x0 - 10.0, escape(short));
    }
    put!(out, "</g><g stroke=\"{}\">", colour.grid);
    for y in (0..rows.len()).map(|k| f(row_y(k))) {
        put!(out, "<line x1=\"{x0}\" y1=\"{y}\" x2=\"{right}\" y2=\"{y}\"/>");
    }
    *out += "</g><g fill=\"none\" stroke-width=\"1\">";
    let sources = |premises: &[Premise]| {
        let mut all: Vec<usize> =
            premises.iter().flat_map(|p| &p.from).map(|o| o.0).filter(|&i| i < steps.len()).collect();
        all.sort();
        all.dedup();
        all
    };
    let threads = |sources: &[usize], x: f64, y: f64| -> String {
        let thread = |&j: &usize| {
            let (u, v) = (xs[j], y_of(&steps[j].rule));
            let bend = (x - u) / 2.0;
            let [u0, v, u1, x0, y, x] = [u, v, u + bend, x - bend, y, x].map(f);
            format!("M{u0} {v}C{u1} {v} {x0} {y} {x} {y}")
        };
        sources.iter().map(thread).collect()
    };
    for ((step, &x), &t) in steps.iter().zip(&xs).zip(&scene.time) {
        let sources = sources(&step.premises);
        if !sources.is_empty() {
            put!(
                out,
                "<path class=\"thread\" d=\"{}\" stroke=\"{}\" opacity=\".16\" {}/>",
                threads(&sources, x, y_of(&step.rule)),
                colour.follows,
                scene.delay(t)
            );
        }
    }
    let (sources, goal_y, green) = (sources(&scene.proof.goal), y_of("goal"), colour.proved);
    put!(
        out,
        "<path class=\"thread\" d=\"{}\" stroke=\"{green}\" opacity=\".6\" {}/></g>",
        threads(&sources, goal_x, goal_y),
        scene.delay(scene.goal)
    );
    for (k, &j) in sources.iter().step_by((sources.len() / 10).max(1)).enumerate() {
        let begin = seconds(scene.goal + 1.0 + 0.27 * k as f64);
        put!(
            out,
            "<circle class=\"flow\" r=\"2.2\" fill=\"{green}\"><animateMotion path=\"{}\" \
             dur=\"2.7s\" begin=\"{begin}\" repeatCount=\"indefinite\"/>\
             <animate attributeName=\"opacity\" values=\"0;1;1;0\" keyTimes=\"0;.1;.9;1\" \
             dur=\"2.7s\" begin=\"{begin}\" repeatCount=\"indefinite\"/></circle>",
            threads(&[j], goal_x, goal_y)
        );
    }
    let size = (0.72 * wide).min(11.0).max(3.0);
    for ((step, &x), &t) in steps.iter().zip(&xs).zip(&scene.time) {
        let (w, fill) = match step.rule == "given" {
            true if scene.is_invented(&step.points) => (size.min(0.44 * wide), colour.invented),
            true => (size.min(0.55 * wide * 0.8), colour.faint),
            false => (size, colour.follows),
        };
        put!(
            out,
            "<rect class=\"pop fx\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"8\" rx=\"2\" \
             fill=\"{fill}\" {}/>",
            f(x - w / 2.0),
            f(y_of(&step.rule) - 4.0),
            f(w),
            scene.delay(t)
        );
    }
    let (x, y) = (f(goal_x), f(goal_y));
    put!(
        out,
        "<circle class=\"fx live\" cx=\"{x}\" cy=\"{y}\" r=\"7\" fill=\"none\" stroke=\"{green}\" \
         stroke-width=\"1.6\" {}/><circle class=\"pop fx\" cx=\"{x}\" cy=\"{y}\" r=\"5\" \
         fill=\"{green}\" {}/>",
        scene.delay(scene.goal + 0.4),
        scene.delay(scene.goal)
    );
    top + rows.len() as f64 * PITCH
}
