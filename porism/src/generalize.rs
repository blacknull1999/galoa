//! What a theorem did not need.
//!
//! AlphaGeometry's proof of IMO 2004 P1 never used that O is the midpoint of BC, and so it proved
//! more than the problem asked. That was noticed by reading the proof. Here the same is done on
//! purpose. A point is placed by one or two curves, such as a line and a circle; take one of them
//! away, draw the figure again, and see whether the theorem survives. What is left at the end is a
//! statement from which no single hypothesis can be dropped any more, as far as the search can tell.

use crate::check::{check, holds};
use crate::engine::api::{Answer, solve};
use crate::engine::search::Options;
use crate::json;
use crate::language::{Call, Clause, Fact, Problem, words};
use crate::show::Proof;

/// A construction of one point, as the curves that meet there.
const CROSSING: [(&str, &str); 16] = [
    ("midpoint x a b", "on_line x a b, on_bline x a b"),
    ("mirror x a b", "on_line x a b, on_circle x b a"),
    ("reflect x a b c", "on_circle x b a, on_circle x c a"),
    ("foot x a b c", "on_tline x a b c, on_line x b c"),
    ("intersection_ll x a b c d", "on_line x a b, on_line x c d"),
    ("intersection_lp x a b c m n", "on_line x a b, on_pline x c m n"),
    ("intersection_lt x a b c d e", "on_line x a b, on_tline x c d e"),
    ("intersection_pp x a b c d e f", "on_pline x a b c, on_pline x d e f"),
    ("intersection_tt x a b c d e f", "on_tline x a b c, on_tline x d e f"),
    ("intersection_lc x a o b", "on_line x a b, on_circle x o b"),
    ("intersection_cc x o w a", "on_circle x o a, on_circle x w a"),
    ("parallelogram a b c x", "on_pline x c a b, on_pline x a b c"),
    ("eq_triangle x b c", "on_circle x b c, on_circle x c b"),
    ("nsquare x a b", "on_circle x a b, on_tline x a a b"),
    ("psquare x a b", "on_circle x a b, on_tline x a a b"),
    ("shift x b c d", "eqdistance x b c d, eqdistance x c b d"),
];
/// Here any two of the three curves fix the point and imply the third.
const ANY_TWO: [(&str, &str); 5] = [
    ("circle x a b c", "on_bline x a b, on_bline x b c, on_bline x a c"),
    ("circumcenter x a b c", "on_bline x a b, on_bline x b c, on_bline x a c"),
    ("orthocenter x a b c", "on_tline x a b c, on_tline x b c a, on_tline x c a b"),
    ("incenter x a b c", "angle_bisector x b a c, angle_bisector x a b c, angle_bisector x a c b"),
    ("excenter x a b c", "angle_bisector x b a c, angle_bisector x a b c, angle_bisector x a c b"),
];
/// Several points at once, one after another.
const ONE_BY_ONE: [(&str, &str); 5] = [
    (
        "incenter2 x y z i a b c",
        "i = incenter i a b c; x = foot x i b c; y = foot y i c a; z = foot z i a b",
    ),
    (
        "excenter2 x y z i a b c",
        "i = excenter i a b c; x = foot x i b c; y = foot y i c a; z = foot z i a b",
    ),
    (
        "centroid x y z i a b c",
        "x = midpoint x b c; y = midpoint y c a; z = midpoint z a b; \
         i = on_line i a x, on_line i b y",
    ),
    (
        "ninepoints x y z i a b c",
        "x = midpoint x b c; y = midpoint y c a; z = midpoint z a b; i = circle i x y z",
    ),
    (
        "square a b x y",
        "x = on_circle x b a, on_tline x b a b; y = on_pline y x a b, on_pline y a b x",
    ),
];
/// The figure at the beginning.
const WEAKER_FIGURES: [(&str, &[&str]); 11] = [
    ("iso_triangle a b c", &["triangle a b c"]),
    ("r_triangle a b c", &["triangle a b c"]),
    ("risos a b c", &["r_triangle a b c", "iso_triangle a b c"]),
    ("ieq_triangle a b c", &["iso_triangle a b c", "iso_triangle b c a", "iso_triangle c a b"]),
    ("triangle12 a b c", &["triangle a b c"]),
    ("trapezoid a b c d", &["quadrangle a b c d"]),
    ("eq_quadrangle a b c d", &["quadrangle a b c d"]),
    ("eqdia_quadrangle a b c d", &["quadrangle a b c d"]),
    ("eq_trapezoid a b c d", &["trapezoid a b c d", "eq_quadrangle a b c d"]),
    ("iso_trapezoid a b c d", &["trapezoid a b c d", "eq_quadrangle a b c d"]),
    ("r_trapezoid a b c d", &["trapezoid a b c d"]),
];

fn split(text: &str, by: &str) -> Vec<String> {
    text.split(by).map(String::from).collect()
}

/// The row of a table for a construction, written with the arguments of the call.
fn row<'t, T>(table: &'t [(&str, T)], call: &Call) -> Option<(&'t T, impl Fn(&str) -> String)> {
    let named = |r: &&(&str, T)| r.0.split(' ').next() == Some(&call.name);
    let (pattern, value) = table.iter().find(named)?;
    let params = words(pattern);
    let args = call.args.clone();
    let fill = move |text: &str| {
        let word = |w: &str| {
            let bare = w.trim_end_matches([',', ';']);
            let place = params[1..].iter().position(|p| p == bare);
            place.map_or(w.to_string(), |i| format!("{}{}", args[i], &w[bare.len()..]))
        };
        text.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
    };
    Some((value, fill))
}

/// How one clause places its points.
#[derive(Clone)]
struct Place {
    points: Vec<String>,
    how: How,
}

#[derive(Clone)]
enum How {
    /// the curves through a new point
    Curves(Vec<String>),
    /// three curves, any two of which are enough
    AnyTwo(Vec<String>),
    /// a starting figure
    Figure(String),
}

impl Place {
    fn text(&self) -> String {
        let how = match &self.how {
            How::Figure(f) => f.clone(),
            How::AnyTwo(c) => c[..2].join(", "),
            How::Curves(c) if c.is_empty() => format!("free {}", self.points[0]),
            How::Curves(c) => c.join(", "),
        };
        format!("{} = {how}", self.points.join(" "))
    }

    /// Every way to ask for one thing less.
    fn weaker(&self) -> Vec<Place> {
        let place = |how: How| Place { points: self.points.clone(), how };
        match &self.how {
            How::Figure(figure) => {
                let mut args = words(figure);
                let call = Call { name: args.remove(0), args };
                row(&WEAKER_FIGURES, &call).map_or(vec![], |(figures, fill)| {
                    figures.iter().map(|f| place(How::Figure(fill(f)))).collect()
                })
            }
            How::AnyTwo(c) => {
                c.iter().map(|c| place(How::Curves(vec![c.clone()]))).collect()
            }
            How::Curves(c) => {
                let without = |i: usize| [&c[..i], &c[i + 1..]].concat();
                (0..c.len()).map(|i| place(How::Curves(without(i)))).collect()
            }
        }
    }
}

/// A clause that mentions points defined elsewhere.
fn read_clause(text: &str) -> Clause {
    let (left, right) = text.split_once('=').unwrap_or((text, ""));
    let call = |c: &str| {
        let mut args = words(c);
        Call { name: args.remove(0), args }
    };
    Clause { points: words(left), calls: right.split(',').map(call).collect() }
}

fn expand(clause: &Clause) -> Vec<Place> {
    for call in &clause.calls {
        if let Some((parts, fill)) = row(&ONE_BY_ONE, call) {
            return fill(parts).split("; ").flat_map(|p| expand(&read_clause(p))).collect();
        }
    }
    let place = |how: How| vec![Place { points: clause.points.clone(), how }];
    if clause.points.len() > 1 {
        return place(How::Figure(clause.calls[0].to_string()));
    }
    let mut curves = vec![];
    for call in &clause.calls {
        if let Some((text, fill)) = row(&CROSSING, call) {
            curves.extend(split(&fill(text), ", "));
        } else if let Some((text, fill)) = row(&ANY_TWO, call) {
            curves.extend(split(&fill(text), ", "));
            if clause.calls.len() == 1 {
                return place(How::AnyTwo(curves));
            }
        } else {
            curves.push(call.to_string());
        }
    }
    place(How::Curves(if clause.calls[0].name == "free" { vec![] } else { curves }))
}

fn figure(places: &[Place]) -> String {
    places.iter().map(Place::text).collect::<Vec<_>>().join("; ")
}

/// Leaves out the points that nothing refers to.
fn needed(places: &[Place], goal: &Fact) -> Vec<Place> {
    let mut kept = vec![];
    let mut wanted = goal.args.clone();
    for place in places.iter().rev() {
        if place.points.iter().any(|p| wanted.contains(p)) {
            match &place.how {
                How::Figure(f) => wanted.extend(words(f)),
                How::Curves(c) | How::AnyTwo(c) => wanted.extend(c.iter().flat_map(|c| words(c))),
            }
            kept.push(place.clone());
        }
    }
    kept.reverse();
    kept
}

/// A theorem and a stronger one.
pub struct Generalization {
    /// hypotheses that the general theorem does without; on its diagram they are false
    pub dropped: Vec<Fact>,
    /// points that nothing depends on
    pub unused: Vec<String>,
    /// weaker statements that look true but were not proved within the budget
    pub open: usize,
    /// the general theorem
    pub result: Answer,
}

/// Drops hypotheses one after another for as long as the theorem can still be proved.
///
/// The outcome can depend on the order, since a theorem may survive without either of two hypotheses
/// and not without both. Every proof on the way is verified by the checker.
pub fn generalize(text: &str, o: &Options, backwards: bool) -> Result<Generalization, String> {
    let prove = |text: &str| -> Result<Answer, String> {
        let mut answer = solve("theorem", text, o, 4)?;
        for again in 1..4 {
            // a figure can have several shapes, and the theorem can hold on one
            if ["proved", "open"].contains(&answer.status) {
                break;
            }
            let o = Options { seed: o.seed + 100 * again, ..o.clone() };
            answer = solve("theorem", text, &o, 4)?;
        }
        Ok(answer)
    };
    let original = Problem::parse(text)?;
    let goal = original.goal.as_ref().ok_or("the problem has no goal")?;
    let statement = |places: &[Place]| format!("{} ? {goal}", figure(places));
    let facts = |places: &[Place]| Ok::<_, String>(Problem::parse(&figure(places))?.facts());
    let every: Vec<Place> = original.clauses.iter().flat_map(expand).collect();
    let mut places = needed(&every, goal);
    let kept = |p: &&String| places.iter().any(|q| q.points.contains(p));
    let unused = original.points.iter().filter(|p| !kept(p)).cloned().collect();
    let result = prove(&statement(&places))?;
    let mut out = Generalization { dropped: vec![], unused, open: 0, result };
    if out.result.status != "proved" {
        return Ok(out);
    }
    let mut order: Vec<usize> = (0..places.len()).collect();
    if backwards {
        order.reverse();
    }
    for i in order {
        'again: loop {
            for place in places[i].weaker() {
                let mut trial = places.clone();
                trial[i] = place;
                let text = statement(&trial);
                let result = prove(&text)?;
                out.open += (result.status == "open") as usize;
                let Some(proof) = &result.proof else {
                    continue;
                };
                let proof = json::parse(proof)?;
                check(&proof, Some(&text), 0)?;
                let points = Proof::read(&proof).ok_or("the proof cannot be read")?.points;
                let remaining = facts(&trial)?;
                let mut lost = vec![];
                for fact in facts(&places)? {
                    if !remaining.contains(&fact) && !holds(&fact, &points)? {
                        lost.push(fact);
                    }
                }
                if lost.is_empty() {
                    continue; // the hypothesis followed from the others
                }
                out.dropped.extend(lost);
                places = trial;
                out.result = result;
                continue 'again;
            }
            break;
        }
    }
    if !out.dropped.is_empty() || !out.unused.is_empty() {
        out.result = prove(&statement(&needed(&places, goal)))?;
    }
    Ok(out)
}
