//! What is always true about a figure?
//!
//! Pictures propose: the figure is moved a little, twice, and what holds on both pictures is taken to
//! hold in general. The closure decides which of these facts follow, and after how many rounds of
//! theorems.
//!
//! What is left is to say it well, because a hundred true facts are usually a few theorems and their
//! shadows. So facts are collected in their largest form, sorted by how interesting they are likely
//! to be, and left out if they are a corollary of what has been said before.
//!
//! Points whose name starts with an underscore are hidden: they only mark the direction of a line
//! that was drawn through one point, and no fact is about them.

use super::field::stream;
use super::figure::Figure;
use super::findings::{Finder, Finding, Kind, Shape, covered, known};
use super::problem::{Fact, Pred, Problem, Vec2, info};
use super::sketch;
use super::view::{CIRCLES, Mask, View, bit, list, mask};
use crate::text::general;
use std::fmt::Write;

const ROUNDS: usize = 60;
const NKIND: usize = Kind::Corners as usize + 1;

/// What a problem-setter asks for. The score of a fact is linear in its features: its kind, then how
/// it was found, how much of the figure it needs and how much of it is drawn. The probability that a
/// true fact is the question that comes with a figure goes with the exponential of its score. No
/// problem ever asks whether two points are the same, or whether curves touch or meet in a point
/// without a name; those weights are a guess.
#[rustfmt::skip]
const WEIGHT: [f64; NKIND + 14] = [
    8.80, 7.54, 6.34, 8.00, 7.53, 8.64, 8.75, 8.78, 7.75, 7.56, 5.96, 6.88, 5.80, 4.79, 6.53, 6.12,
    6.02, 5.29, 3.79, 3.23, 2.70,
    3.03,  // true on the pictures, but no theorem gives it: it needs an idea
    -0.74, // after one round of theorems,
    0.53,  // two,
    1.20,  // three,
    2.23,  // or more
    -3.21, // a property of one shape, such as the diagonals of a square
    0.04,  // points on the line or circle beyond the first three or four
    1.91,  // it is about what was constructed last,
    0.51,  // or about what came before that
    1.10,  // how late its points were constructed, 0 to 1
    1.58,  // how much of it is drawn, 0 to 1
    1.12,  // two segments with an end in common, or on one line
    -0.02, // number of points / 4
    -0.03, // the part of its points that the figure starts from
];

/// What does not have to be said any more.
struct Ledger {
    /// what the constructions say in so many words, circles and angles aside
    literal: Figure,
    /// that, and what has been said
    told: Figure,
    /// everything given or said, and what follows by adding angles
    given: Figure,
    /// that, and one round of theorems
    near: Option<Figure>,
    /// circles that are given or have been said
    rounds: Vec<Mask>,
    /// points without a name about which something has been said
    spots: Vec<Vec2>,
}

/// All angles over the chords of a circle.
fn teach_round(f: &mut Figure, on: Mask) {
    let q: Vec<usize> = list(on).collect();
    for j in 3..q.len() {
        for i in 2..j {
            f.given(&super::findings::fact(Pred::Cyclic, &[q[0], q[1], q[i], q[j]]));
        }
    }
}

/// Two circles with three common points are one.
fn add_round(rounds: &mut Vec<Mask>, mut on: Mask) {
    while let Some(i) = rounds.iter().position(|r| (r & on).count_ones() > 2) {
        if on & !rounds[i] == 0 {
            return;
        }
        on |= rounds.swap_remove(i);
    }
    if rounds.len() < CIRCLES {
        rounds.push(on);
    }
}

fn all_known(f: &Figure, g: &Finding) -> bool {
    g.goals.iter().all(|h| f.knows(h))
}

impl Ledger {
    fn new(p: &Problem, at: &[Vec2], rules: u8) -> Ledger {
        let mut given = Figure::load(p, at, rules, 2);
        let mut literal = Figure::new(rules, 3);
        literal.place(at);
        let mut rounds = vec![];
        for h in (0..p.clauses.len()).flat_map(|c| p.facts(c)) {
            match h.pred {
                Pred::Cyclic => {
                    let on: Vec<usize> = h.points().iter().map(|&i| i as usize).collect();
                    add_round(&mut rounds, mask(&on));
                }
                Pred::Eqangle | Pred::Eqratio => (),
                _ => literal.given(&h),
            }
        }
        literal.tidy();
        let n = p.npt();
        for o in 0..n {
            // points at the same distance from o
            for a in (0..n).filter(|&a| a != o) {
                let same = |&b: &usize| b != o && known(&literal, Pred::Cong, &[o, a, o, b]);
                let on = (a + 1..n).filter(same).fold(1u64 << a, |m, b| m | 1 << b);
                if on.count_ones() > 2 {
                    add_round(&mut rounds, on);
                }
            }
        }
        rounds.iter().for_each(|&on| teach_round(&mut given, on));
        given.tidy();
        Ledger { told: literal.copy(n), literal, given, near: None, rounds, spots: vec![] }
    }

    /// Whether the constructions already say it.
    fn is_given(&self, g: &Finding) -> bool {
        if !g.extra.is_empty() || g.goals.is_empty() {
            return g.extra.is_empty();
        }
        match g.kind {
            Kind::Circle => covered(&self.rounds, g.on(0)),
            Kind::Bisector | Kind::Isogonal | Kind::Corners | Kind::Similar => {
                all_known(&self.given, g)
            }
            _ => all_known(&self.literal, g),
        }
    }

    fn news(&mut self, g: &Finding) -> News {
        if let Some((_, at)) = g.extra.last() {
            let old = self.spots.iter().any(|s| s.far(*at) < 1e-6);
            return if old { News::Old } else { News::New };
        }
        let old = match g.kind {
            Kind::Circle => covered(&self.rounds, g.on(0)),
            _ => all_known(&self.told, g),
        };
        if old {
            return News::Old;
        }
        if !g.minor && (g.level == Some(1) || g.kind == Kind::Ratio) {
            return News::New;
        }
        let near = self.near.get_or_insert_with(|| {
            let mut f = self.given.copy(self.given.n);
            f.recording = true; // one layer of theorems
            f.close(None, 1);
            f
        });
        if all_known(near, g) { News::Corollary } else { News::New }
    }

    fn say(&mut self, g: &Finding) {
        if let Some((_, at)) = g.extra.last() {
            if self.spots.len() < CIRCLES {
                self.spots.push(*at);
            }
            return;
        }
        if matches!(g.kind, Kind::Circle | Kind::Square | Kind::Rectangle) {
            add_round(&mut self.rounds, g.on(0));
            teach_round(&mut self.given, g.on(0));
        }
        for h in &g.goals {
            if h.pred != Pred::Cyclic {
                self.told.given(h);
            }
            self.given.given(h);
        }
        self.told.tidy();
        self.given.tidy();
        self.near = None;
    }
}

#[derive(PartialEq)]
enum News {
    /// it has been said in other words
    Old,
    Corollary,
    New,
}

// ---------- how deep ----------

/// The figure with the points that a finding is about.
fn with_extra(p: &Problem, g: &Finding) -> Option<Problem> {
    let mut q = p.clone();
    g.extra.iter().all(|(clause, _)| q.append(clause).is_ok()).then_some(q)
}

/// Rounds of theorems until all that can be known is known; sets the levels. While recording, the
/// theorems of a round only see what earlier rounds have found, so a level is a depth.
fn climb(f: &mut Figure, mut open: Vec<&mut Finding>) -> usize {
    f.recording = true;
    let mut round = 0;
    while !open.is_empty() && round < ROUNDS {
        open.retain_mut(|g| {
            let known = all_known(f, g);
            if known {
                g.level = Some(round.max(1));
            }
            !known
        });
        let before = f.added;
        if !open.is_empty() {
            f.close(None, 1);
        }
        if f.added == before {
            break;
        }
        round += 1;
    }
    round
}

/// The number of rounds, or None if the engine contradicts the picture.
fn find_levels(w: &View, k: &Ledger, all: &mut [Finding], rules: u8) -> Option<usize> {
    let mut open = vec![];
    let mut bad = 0;
    for g in all {
        if k.is_given(g) {
            g.level = Some(0);
        } else if g.extra.is_empty() {
            open.push(g);
        } else if let Some(p) = with_extra(w.p, g) {
            let mut at = w.at[0].clone();
            at.extend(g.extra.iter().map(|e| e.1));
            let mut f = Figure::load(&p, &at, rules, 1);
            climb(&mut f, vec![g]);
            bad += f.bad;
        }
    }
    let mut f = k.given.copy(w.n);
    let rounds = climb(&mut f, open);
    (bad + f.bad == 0).then_some(rounds)
}

/// The points that each point depends on, and how freely they move.
#[derive(Clone, Copy, Default)]
struct Root {
    from: Mask,
    /// freedom of a point that nothing binds, or of its clause; 0 for the others of a clause
    own: i32,
}

fn find_roots(w: &View) -> Vec<Root> {
    let mut r = vec![Root::default(); w.n];
    for (k, c) in w.p.clauses.iter().enumerate() {
        let bound = w.p.facts(k).next().is_some();
        let own = c.points().fold(0, |m: Mask, i| m | 1 << i);
        let mut from = 0;
        for q in c.calls() {
            // the last argument may be a number, instead of a point
            let points = q.args().len() - info(q.def).number.is_some() as usize;
            for &a in q.args()[..points].iter().filter(|&&a| !bit(own, a as usize)) {
                from |= r[a as usize].from;
            }
        }
        for x in c.points() {
            r[x] = match bound {
                true if x > c.first as usize => Root { from: from | own, own: 0 },
                true => Root { from: from | own, own: sketch::freedom(w.p, k, &w.at[0]) as i32 },
                false => Root { from: from | 1 << x, own: 2 },
            };
        }
    }
    r
}

/// The shapes that the points can take, apart from moving, turning and scaling them all.
fn freedom(r: &[Root], on: Mask) -> i32 {
    let all = list(on).fold(0, |m, i| m | r[i].from);
    list(all).map(|i| r[i].own).sum::<i32>() - 4
}

fn find_scores(w: &View, all: &mut [Finding]) {
    let r = find_roots(w);
    let last = w.p.clauses.len() - 1;
    for g in all {
        let on = (0..g.sets.len()).fold(0, |m, i| m | g.on(i));
        let n = on.count_ones() as f64;
        let mut x = vec![0.0; WEIGHT.len()];
        x[g.kind as usize] = 1.0;
        let depth = g.level.map_or(0, |l| l.min(4));
        let y = &mut x[NKIND..];
        if g.level != Some(0) {
            y[depth] = 1.0;
        }
        y[5] = (freedom(&r, on) <= 0) as i32 as f64;
        let least = match g.kind {
            Kind::Line => 3,
            Kind::Circle => 4,
            _ => usize::MAX,
        };
        y[6] = g.sets[0].p.len().saturating_sub(least).min(3) as f64;
        for q in list(on) {
            let c = w.p.owner[q] as usize;
            if c == last {
                y[7] = 1.0;
            }
            if c + 1 == last {
                y[8] = 1.0;
            }
            y[9] += (q as f64 + 1.0) / w.n as f64 / n;
            if c == 0 {
                y[13] += 1.0 / n;
            }
        }
        y[10] = g.sight;
        y[11] = g.joined as i32 as f64;
        y[12] = n / 4.0;
        g.score = WEIGHT.iter().zip(&x).fold(0.0, |s, (w, x)| s + w * x);
        g.features = x;
    }
}

// ---------- output ----------

fn quoted<T: std::fmt::Display>(items: impl Iterator<Item = T>) -> String {
    items.map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(",")
}

/// A finding in JSON, without the closing brace.
fn show(p: &Problem, g: &Finding) -> String {
    let name = |i: &usize| p.names[*i];
    let sets: Vec<_> = g.sets.iter().map(|s| format!("[{}]", quoted(s.p.iter().map(name)))).collect();
    let mut b = format!("{{\"kind\":\"{}\",\"points\":[{}]", g.kind.name(), sets.join(","));
    if matches!(g.kind, Kind::Meet | Kind::Tangent | Kind::Touch) {
        let curves = g.sets.iter().map(|s| match s.shape {
            Shape::Line => "line",
            Shape::Circle => "circle",
            Shape::Round => "round",
        });
        let _ = write!(b, ",\"curves\":[{}]", quoted(curves));
    }
    for (key, point) in [("centre", &g.centre), ("touch", &g.touch)] {
        if let Some(i) = point {
            let _ = write!(b, ",\"{key}\":\"{}\"", name(i));
        }
    }
    let _ = match g.kind {
        Kind::Ratio => write!(b, ",\"ratio\":[{},{}]", g.num[0], g.num[1]),
        Kind::Angle => write!(b, ",\"degrees\":{}", g.num[0]),
        _ => Ok(()),
    };
    if !g.extra.is_empty() {
        let _ = write!(b, ",\"with\":[{}]", quoted(g.extra.iter().map(|e| &e.0)));
    }
    let q = with_extra(p, g);
    let q = q.as_ref().unwrap_or(p);
    let level = g.level.map_or(-1, |l| l as i64);
    let goals = quoted(g.goals.iter().map(|h| q.show_fact(h)));
    let _ = write!(b, ",\"goals\":[{goals}],\"level\":{level},\"score\":{:.3}", g.score);
    b
}

/// Teaches f a fact; returns whether it now knows the goal, by adding angles and ratios.
fn teach(f: &mut Figure, g: &Finding, goal: &Fact) -> bool {
    if g.kind == Kind::Circle {
        teach_round(f, g.on(0));
    }
    if g.extra.is_empty() {
        g.goals.iter().for_each(|h| f.given(h));
    }
    f.tidy();
    f.knows(goal)
}

fn joined(items: Vec<String>) -> String {
    items.iter().map(|i| format!("\n{i}")).collect::<Vec<_>>().join(",")
}

/// Every true fact with its features, and whether it is what the problem asks for.
fn list_features(p: &Problem, k: &Ledger, all: &[Finding]) -> String {
    let news = |g: &&Finding| {
        g.level != Some(0) && (!g.extra.is_empty() || !all_known(&k.literal, g))
    };
    let line = |g: &Finding| {
        let x: Vec<_> = g.features.iter().map(|&x| general(x, 4)).collect();
        let asked = p.goal.is_some_and(|goal| teach(&mut k.given.copy(k.given.n), g, &goal));
        format!("{},\"features\":[{}],\"asked\":{}}}", show(p, g), x.join(","), asked as i32)
    };
    joined(all.iter().filter(news).map(line).collect())
}

/// The facts worth telling, and what follows from them at once; where the goal is among them.
fn list_facts(p: &Problem, k: &mut Ledger, all: &[Finding], limit: usize) -> String {
    let mut ask = p.goal.map(|goal| (k.given.copy(k.given.n), goal));
    let mut asked = ask.as_ref().filter(|(f, goal)| f.knows(goal)).map(|_| 0);
    let (mut facts, mut more) = (vec![], vec![]);
    let mut of_kind = [0; NKIND];
    let mut left = vec![false; all.len()];
    for minor in [false, true] {
        for (i, g) in all.iter().enumerate() {
            if facts.len() >= limit {
                break;
            }
            if g.minor != minor || g.level == Some(0) {
                continue;
            }
            let news = k.news(g);
            left[i] |= news != News::Old;
            if news != News::New || of_kind[g.kind as usize] == g.kind.most() {
                continue;
            }
            facts.push(show(p, g) + "}");
            k.say(g);
            of_kind[g.kind as usize] += 1;
            left[i] = false;
            if let (None, Some((f, goal))) = (asked, &mut ask)
                && teach(f, g, goal)
            {
                asked = Some(facts.len());
            }
        }
    }
    // corollaries, and what would be too much of one kind
    for (g, left) in all.iter().zip(left) {
        if more.len() >= limit {
            break;
        }
        if !left || k.news(g) == News::Old {
            continue;
        }
        more.push(show(p, g) + "}");
        if let (None, Some((f, goal))) = (asked, &mut ask)
            && teach(f, g, goal)
        {
            asked = Some(facts.len() + more.len());
        }
    }
    let mut b = format!("{}],\"more\":[{}]", joined(facts), joined(more));
    if ask.is_some() {
        let _ = write!(b, ",\"asked\":{}", asked.map_or(-1, |a| a as i64));
    }
    b
}

/// A picture of the figure, and the figure moved a little, twice.
fn look(p: &Problem, xy: Option<&[Vec2]>) -> Result<(Vec<Vec2>, [Vec<Vec2>; 2]), &'static str> {
    let mut rng = stream(1, 5, 0);
    let free = Problem { goal: None, ..p.clone() };
    let mut at = xy.map(<[Vec2]>::to_vec);
    if p.goal.is_some() {
        // a picture that shows the goal
        at = at.or_else(|| sketch::problem(p, &mut rng, 5000, 20));
    }
    let at = at
        .or_else(|| sketch::problem(&free, &mut rng, 5000, 20))
        .or_else(|| sketch::loose(&free, &mut rng, 5000, 20))
        .ok_or("the figure cannot be drawn")?;
    let mut from = at.clone();
    sketch::upright(&mut from, &mut rng);
    let mut moved = || sketch::near(p, &from, 0.12, &mut rng).ok_or("the figure cannot be moved");
    let both = [moved()?, moved()?];
    Ok((at, both))
}

/// The facts of a figure, as a JSON object. `xy`, if given, is the picture. `drawn` lists what the
/// picture shows: "a b" is a segment, "a b c" the circle through three points, "o (a)" the circle
/// around o through a, with commas between them; without it, lines and circles are read off the
/// constructions.
///
/// "picture" is the figure, "facts" are the theorems, the most interesting first, and "more" what
/// follows from them at once; at most `limit` of each. If the text ends with a goal, "asked" is the
/// place in this list after which the goal is clear without a theorem: 0 if it is given, -1 if it is
/// not found. With limit 0, "facts" is every true fact with the features that its score is made of.
pub fn discover(
    text: &str,
    xy: Option<&[Vec2]>,
    drawn: Option<&str>,
    rules: u8,
    limit: usize,
) -> Result<String, String> {
    let p = Problem::parse(text)?;
    let (at, moved) = look(&p, xy)?;
    let w = View::new(&p, moved, drawn).ok_or("the figure is out of proportion")?;
    let mut k = Ledger::new(&p, &w.at[0], rules);
    let mut finder = Finder::new(w, &k.literal, &k.rounds);
    finder.find_all(drawn);
    let Finder { w, out: mut all, .. } = finder;
    let rounds = find_levels(&w, &k, &mut all, rules);
    find_scores(&w, &mut all);
    all.sort_by(|a, b| {
        b.score.total_cmp(&a.score).then(a.kind.cmp(&b.kind)).then(a.sets.cmp(&b.sets))
    });
    let place = |(n, a): (_, &Vec2)| format!("\"{n}\":[{},{}]", general(a.x, 12), general(a.y, 12));
    let picture: Vec<_> = p.names.iter().zip(&at).map(place).collect();
    let facts = match limit {
        0 => list_features(&p, &k, &all) + "]",
        _ => list_facts(&p, &mut k, &all, limit),
    };
    let rounds = rounds.map_or(-1, |r| r as i64);
    let picture = picture.join(",");
    Ok(format!(
        "{{\"status\":\"ok\",\"rounds\":{rounds},\"picture\":{{{picture}}},\"facts\":[{facts}}}"
    ))
}
