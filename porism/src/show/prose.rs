//! Proofs a person can read.
//!
//! A claim is a linear equation in one of four languages: directions of lines, logarithms of
//! lengths, lengths, squared lengths. This module turns it back into the sentence it came from.

use super::{Claim, Premise, Proof, Term};
use crate::check::relation::{Fraction, Key, System, statements};
use crate::json::Json;
use crate::language::Fact;

const RULES: [(&str, &str); 29] = [
    ("line", "parallels through one point"),
    ("circle", "inscribed angles"),
    ("isosceles", "equal sides, equal base angles"),
    ("base-angles", "equal base angles, equal sides"),
    ("centre", "angle at the centre"),
    ("on-circle", "angle at the centre, converse"),
    ("perpendicular-bisector", "perpendicular bisector"),
    ("median", "midpoint of the hypotenuse"),
    ("AA", "similar triangles, AA"),
    ("SAS", "similar triangles, SAS"),
    ("SSS", "similar triangles, SSS"),
    ("bisector", "angle bisector theorem"),
    ("bisector-converse", "angle bisector theorem, converse"),
    ("split", "ratios on a line"),
    ("thales", "parallels cut proportional segments"),
    ("thales-converse", "proportional segments, parallels"),
    ("between", "a point between two others"),
    ("straight", "equality in the triangle inequality"),
    ("scale", "a rational ratio"),
    ("pythagoras", "Pythagoras, twice"),
    ("pythagoras-converse", "Pythagoras, converse"),
    ("stewart", "Stewart's theorem"),
    ("stewart-converse", "Stewart's theorem, converse"),
    ("power", "power of a point"),
    ("power-converse", "power of a point, converse"),
    ("sines", "law of sines around a cycle"),
    ("arcsine", "equal sines, equal angles"),
    ("same-point", "two curves cross once here"),
    ("ceva", "equal angles cut in the same ratio of sines"),
];

/// The name of a theorem.
pub fn rule(name: &str) -> &str {
    RULES.iter().find(|r| r.0 == name).map_or(name, |r| r.1)
}

/// `x1` becomes X₁, `pa` becomes Pa: a capital starts a new point.
pub fn point(name: &str) -> String {
    let small = |c: char| match c.to_digit(10) {
        Some(d) => char::from_u32('₀' as u32 + d).unwrap_or(c),
        None => c,
    };
    let mut rest = name.chars();
    let first = rest.next().into_iter().flat_map(char::to_uppercase);
    first.chain(rest).map(small).collect()
}

pub fn segment(a: &str, b: &str) -> String {
    let (a, b) = (point(a), point(b));
    if a <= b { a + &b } else { b + &a }
}

fn points(names: &[String]) -> String {
    names.iter().map(|n| point(n)).collect()
}

fn listed(names: &[String]) -> String {
    names.iter().map(|n| point(n)).collect::<Vec<_>>().join(", ")
}

fn and(words: &[String]) -> String {
    match words {
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
        [] => String::new(),
    }
}

/// The sentence of a relation, for example `AB ⟂ CD` or `AB · CD = AC · BD`.
pub fn claim(c: &Claim) -> String {
    match c.system {
        System::Dir => direction(c),
        System::Log => product(c),
        System::Len => sum(c, ""),
        System::Sqr => sum(c, "²"),
    }
}

/// The sentence of a fact, for example `B, C, O on a line`.
pub fn hypothesis(fact: &Fact) -> String {
    let sentence = |forms: &Vec<crate::check::relation::Relation>| {
        let term = |(key, c): &(Key, Fraction)| match key {
            Key::Pair(a, b) => Term::Pair(c.num as i64, a.clone(), b.clone()),
            Key::Number(n) => Term::Number(c.num as i64, *n),
        };
        claim(&Claim { system: forms[0].system, terms: forms[0].terms.iter().map(term).collect() })
    };
    match statements(fact) {
        Ok(all) => all.iter().map(sentence).collect::<Vec<_>>().join(" and "),
        Err(_) => fact.to_string(),
    }
}

// ---------- discoveries ----------

/// What was discovered, for example `AD, BE and CF meet in one point`.
pub fn finding(fact: &Json) -> String {
    let text = |key: &str| fact.get(key).and_then(Json::str);
    let sets: Vec<Vec<String>> =
        fact.get("points").map_or(&[][..], Json::list).iter().map(Json::strings).collect();
    let first = sets.first().map_or(&[][..], |s| &s[..]);
    let segments = || sets.iter().filter(|s| s.len() == 2).map(|s| segment(&s[0], &s[1]));
    let joined = |by: &str| segments().collect::<Vec<_>>().join(by);
    let at = text("touch").map_or(String::new(), |t| format!(" in {}", point(t)));
    let kind = text("kind").unwrap_or("");
    let curves = || curves(fact, &sets);
    match (kind, first) {
        ("same", [a, b]) => format!("{} and {} are the same point", point(a), point(b)),
        ("line", p) => format!("{} on a line", listed(p)),
        ("circle", p) => {
            let centre = text("centre").map(|c| format!(" around {}", point(c)));
            format!("{} on a circle{}", listed(p), centre.unwrap_or_default())
        }
        ("meet", _) => format!("{} meet in one point", and(&curves())),
        ("tangent", _) => format!("{}{at}", curves().join(" touches ")),
        ("touch", _) => format!("{} touch{at}", and(&curves())),
        ("square" | "rectangle" | "rhombus" | "parallelogram", p) => {
            format!("{} is a {kind}", points(p))
        }
        ("equilateral", p) => format!("{} is equilateral", points(p)),
        ("midpoint", [m, a, b]) => format!("{} is the midpoint of {}", point(m), segment(a, b)),
        ("bisector", [v, on, a, b]) => {
            format!("{}{} bisects {}", point(v), point(on), corner(&[a, v, b]))
        }
        ("isogonal", [v, a, b, x, y]) => {
            format!("{} = {}", corner(&[a, v, x]), corner(&[y, v, b]))
        }
        ("perpendicular", _) => joined(" ⟂ "),
        ("parallel", _) => joined(" ∥ "),
        ("equal", _) => joined(" = "),
        ("angle", p) => {
            let degrees = fact.get("degrees").and_then(Json::int).unwrap_or(0);
            format!("∠{} = {degrees}°", points(p))
        }
        ("ratio", _) => {
            let ratio: Vec<i64> =
                fact.get("ratio").map_or(&[][..], Json::list).iter().filter_map(Json::int).collect();
            let sides = segments().zip(ratio.iter().rev()).map(|(s, &c)| times(c, &s));
            sides.collect::<Vec<_>>().join(" = ")
        }
        ("similar", _) => sets.iter().map(|s| points(s)).collect::<Vec<_>>().join(" ∼ "),
        ("corners", _) => {
            let corners = sets.iter().map(|s| format!("∠{}", points(s)));
            corners.collect::<Vec<_>>().join(" = ")
        }
        _ => kind.into(),
    }
}

fn corner(names: &[&String]) -> String {
    format!("∠{}", names.iter().map(|n| point(n)).collect::<String>())
}

fn curves(fact: &Json, sets: &[Vec<String>]) -> Vec<String> {
    let curves = fact.get("curves").map_or(vec![], Json::strings);
    let say = |(curve, p): (&String, &Vec<String>)| match (curve.as_str(), &p[..]) {
        ("line", [a, b]) => segment(a, b),
        ("circle", p) => format!("the circle {}", points(&p[..p.len().min(3)])),
        (_, [a, b, ..]) => format!("the circle around {} through {}", point(a), point(b)),
        _ => String::new(),
    };
    curves.iter().zip(sets).map(say).collect()
}

fn times(c: i64, what: &str) -> String {
    if c == 1 { what.into() } else { format!("{c} {what}") }
}

// ---------- directions ----------

type Pair<'a> = (&'a str, &'a str);

fn shared(p: Pair, q: Pair) -> usize {
    let both = |x: &str| x == q.0 || x == q.1;
    both(p.0) as usize + (both(p.1) && p.0 != p.1) as usize
}

fn direction(c: &Claim) -> String {
    let degrees: i64 = c.numbers().map(|t| t.0).sum();
    let side = |sign: i64| -> Vec<Pair> {
        let copies = |(c, a, b): (i64, _, _)| std::iter::repeat_n((a, b), (sign * c).max(0) as usize);
        c.pairs().flat_map(copies).collect()
    };
    let (plus, minus) = (side(1), side(-1)); // plus - minus + degrees = 0
    let extra = (-degrees).rem_euclid(180);
    let name = |p: &Pair| segment(p.0, p.1);
    match (&plus[..], &minus[..]) {
        (&[p], &[m]) => match extra {
            0 if shared(p, m) > 0 => {
                let mut on = vec![p.0, p.1, m.0, m.1];
                on.sort();
                on.dedup();
                let on: Vec<String> = on.into_iter().map(point).collect();
                format!("{} on a line", on.join(", "))
            }
            0 => format!("{} ∥ {}", name(&p), name(&m)),
            90 => format!("{} ⟂ {}", name(&p), name(&m)),
            _ => format!("{} = {extra}°", angle(m, p)),
        },
        (&[p, q], &[m, n]) => {
            // an angle between two lines that share a point has three letters
            let ways = [
                ((m, p), (q, n)),
                ((n, p), (q, m)),
                ((m, q), (p, n)),
                ((n, q), (p, m)),
            ];
            let letters = |w: &((Pair, Pair), (Pair, Pair))| {
                shared(w.0.0, w.0.1).min(1) + shared(w.1.0, w.1.1).min(1)
            };
            let most = ways.iter().map(letters).max();
            let best = ways.iter().find(|w| Some(letters(w)) == most).unwrap_or(&ways[0]);
            let more = if extra > 0 { format!(" + {extra}°") } else { String::new() };
            format!("{} = {}{more}", angle(best.0.0, best.0.1), angle(best.1.0, best.1.1))
        }
        _ => {
            let side = |pairs: &[Pair]| pairs.iter().map(|p| format!("dir {}", name(p))).collect();
            let (left, mut right): (Vec<String>, Vec<String>) = (side(&plus), side(&minus));
            if extra > 0 {
                right.push(format!("{extra}°"));
            }
            let left = if left.is_empty() { "0".into() } else { left.join(" + ") };
            format!("{left} = {}", right.join(" + "))
        }
    }
}

/// The directed angle from line m to line p.
fn angle(m: Pair, p: Pair) -> String {
    if shared(m, p) == 1 {
        let v = if m.0 == p.0 || m.0 == p.1 { m.0 } else { m.1 };
        let other = |q: Pair| point(if q.1 == v { q.0 } else { q.1 });
        return format!("∡{}{}{}", other(m), point(v), other(p));
    }
    format!("∡({}, {})", segment(m.0, m.1), segment(p.0, p.1))
}

// ---------- products of lengths ----------

fn product(claim: &Claim) -> String {
    let side = |sign: i64| -> Vec<(i64, String)> {
        let there = claim.pairs().filter(|t| t.0 * sign > 0);
        there.map(|(c, a, b)| (c * sign, segment(a, b))).collect()
    };
    let (mut left, mut right) = (side(1), side(-1));
    let (mut above, mut below) = (1i128, 1i128); // left * above = right * below
    for (c, prime) in claim.numbers() {
        let power = (prime as i128).saturating_pow(c.unsigned_abs() as u32);
        let part = if c > 0 { &mut above } else { &mut below };
        *part = part.saturating_mul(power);
    }
    let square = left.iter().chain(&right).all(|t| t.0 == 2);
    if square {
        left.iter_mut().chain(&mut right).for_each(|t| t.0 = 1);
    }
    let side = |items: &[(i64, String)], factor: i128| {
        let power = |(c, s): &(i64, String)| match c {
            1 => s.clone(),
            2 => format!("{s}²"),
            3 => format!("{s}³"),
            _ => format!("{s}^{c}"),
        };
        let mut text: Vec<String> = items.iter().map(power).collect();
        let root = (factor as f64).sqrt().round() as i128;
        if factor != 1 {
            let number = match square {
                true if root * root == factor => root.to_string(),
                true => format!("√{factor}"),
                false => factor.to_string(),
            };
            text.insert(0, number);
        }
        if text.is_empty() { "1".into() } else { text.join(" · ") }
    };
    format!("{} = {}", side(&left, above), side(&right, below))
}

// ---------- sums ----------

fn sum(claim: &Claim, mark: &str) -> String {
    let side = |sign: i64| -> Vec<(i64, Pair)> {
        let there = claim.pairs().filter(|t| t.0 * sign > 0);
        there.map(|(c, a, b)| (c * sign, (a, b))).collect()
    };
    let (plus, minus) = (side(1), side(-1));
    let name = |t: &(i64, Pair)| segment(t.1.0, t.1.1);
    let ones = plus.iter().chain(&minus).all(|t| t.0 == 1);
    if let ("²", true, [p, q], [m, n]) = (mark, ones, &plus[..], &minus[..]) {
        // PA² − PB² = QA² − QB²
        let (m, n) = if shared(p.1, m.1) >= shared(p.1, n.1) { (m, n) } else { (n, m) };
        return format!("{}² − {}² = {}² − {}²", name(p), name(m), name(n), name(q));
    }
    let say = |side: &[(i64, Pair)]| {
        let terms: Vec<String> = side.iter().map(|t| times(t.0, &(name(t) + mark))).collect();
        if terms.is_empty() { "0".into() } else { terms.join(" + ") }
    };
    let (left, right) = (say(&plus), say(&minus));
    let turned = plus.len() > 1 && minus.first().is_some_and(|m| minus.len() == 1 || m.0 > plus[0].0);
    if turned { format!("{right} = {left}") } else { format!("{left} = {right}") }
}

// ---------- whole proofs ----------

/// Where a premise comes from: `3 − ½·7` are steps with coefficients.
fn source(from: &Premise, number: &[usize]) -> String {
    let mut total: Vec<(usize, Fraction)> = vec![];
    for &(step, num, den) in &from.from {
        let Some(c) = Fraction::new(num as i128, den as i128) else {
            continue;
        };
        let step = number.get(step).copied().unwrap_or(0);
        match total.iter_mut().find(|t| t.0 == step) {
            Some(t) => t.1 = t.1.plus(c).unwrap_or(c),
            None => total.push((step, c)),
        }
    }
    total.sort_by_key(|t| t.1.num < 0);
    let mut text = String::new();
    for (step, c) in total.into_iter().filter(|t| t.1.num != 0) {
        let value = match (c.num.abs(), c.den) {
            (1, 1) => String::new(),
            (1, 2) => "½·".into(),
            (1, 3) => "⅓·".into(),
            (2, 3) => "⅔·".into(),
            (1, 4) => "¼·".into(),
            (3, 4) => "¾·".into(),
            (p, 1) => format!("{p}·"),
            (p, q) => format!("{p}/{q}·"),
        };
        text += match (c.num < 0, text.is_empty()) {
            (true, true) => "−",
            (true, false) => " − ",
            (false, true) => "",
            (false, false) => " + ",
        };
        text += &format!("{value}{step}");
    }
    text
}

/// The number of an earlier claim if that is all there is, perhaps read backwards.
fn alone(source: &str) -> Option<&str> {
    let digits = source.trim_start_matches('−');
    (!digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit())).then_some(digits)
}

pub struct Row {
    pub number: String,
    pub claim: String,
    pub reason: String,
    /// the theorem, `given`, or `goal`
    pub rule: String,
    /// what it is applied to
    pub uses: String,
    /// the step it comes from; none for the goal
    pub step: Option<usize>,
}

/// The proof as rows. One hypothesis can be several equations; it is said once.
pub fn lines(proof: &Proof) -> Vec<Row> {
    let mut rows: Vec<Row> = vec![];
    let mut number: Vec<usize> = vec![];
    let mut said: Vec<(String, usize)> = vec![];
    for (i, step) in proof.steps.iter().enumerate() {
        let text = claim(&step.claim);
        let given = step.rule == "given";
        if given && let Some(old) = said.iter().find(|s| s.0 == text) {
            number.push(old.1);
            continue;
        }
        let mut why = vec![];
        for premise in &step.premises {
            let source = source(premise, &number);
            if let Some(n) = alone(&source) {
                why.push(n.to_string());
            } else if step.rule == "line" {
                why.push(source);
            } else if !source.is_empty() {
                why.push(format!("{} ({source})", claim(&premise.claim)));
            }
        }
        number.push(rows.len() + 1);
        if given {
            said.push((text.clone(), rows.len() + 1));
        }
        let (name, uses) = (rule(&step.rule), why.join(", "));
        let reason = if why.is_empty() { name.into() } else { format!("{name}: {uses}") };
        let (number, rule) = (number[i].to_string(), step.rule.clone());
        rows.push(Row { number, claim: text, reason, rule, uses, step: Some(i) });
    }
    for goal in &proof.goal {
        let source = source(goal, &number);
        let reason = alone(&source).unwrap_or(&source).to_string();
        let (uses, rule) = (reason.clone(), "goal".into());
        let claim = claim(&goal.claim);
        rows.push(Row { number: "∴".into(), claim, reason, rule, uses, step: None });
    }
    rows
}

/// The proof as plain text.
pub fn render(proof: &Proof) -> String {
    const WIDTH: usize = 100;
    let rows = lines(proof);
    let long = |s: &str| s.chars().count();
    let column = rows.iter().map(|r| long(&r.claim)).max().unwrap_or(0).min(44);
    let mut out = vec![proof.problem.clone(), String::new()];
    for row in rows {
        let head = format!("{:>4}  {:<column$}  ", row.number, row.claim);
        let indent = long(&head);
        let room = WIDTH.saturating_sub(indent).max(40);
        let (mut line, mut start) = (String::new(), head);
        for word in row.reason.split(' ') {
            if !line.is_empty() && long(&line) + long(word) + 1 > room {
                out.push(format!("{start}{line}"));
                start = " ".repeat(indent);
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line += word;
        }
        out.push(format!("{start}{line}"));
    }
    out.join("\n")
}
