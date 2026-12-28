//! The AlphaGeometry problem language, read independently of the engine.
//!
//! ```text
//! a b c = triangle a b c; h = on_tline h b a c, on_tline h c a b ? perp a h b c
//! ```
//!
//! The table of constructions is the only thing shared with the engine.

use crate::defs::{DEFINITIONS, Definition};
use std::fmt;

/// A predicate applied to points, for example `perp a h b c`.
#[derive(Clone, PartialEq)]
pub struct Fact {
    pub predicate: String,
    pub args: Vec<String>,
    pub numbers: Vec<i64>,
}

/// One use of a construction, with every argument spelled out.
#[derive(Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub args: Vec<String>,
}

/// New points and the one or more constructions that place them.
#[derive(Clone, PartialEq)]
pub struct Clause {
    pub points: Vec<String>,
    pub calls: Vec<Call>,
}

/// A figure described by clauses, and possibly a statement to prove about it.
#[derive(Clone)]
pub struct Problem {
    pub clauses: Vec<Clause>,
    pub goal: Option<Fact>,
    pub points: Vec<String>,
}

pub fn definition(name: &str) -> Option<&'static Definition> {
    DEFINITIONS.iter().find(|d| d.name == name)
}

pub fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

fn is_number(param: &str) -> bool {
    param.bytes().all(|c| c.is_ascii_uppercase())
}

impl fmt::Display for Fact {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {}", self.predicate, self.args.join(" "))?;
        self.numbers.iter().try_for_each(|n| write!(f, " {n}"))
    }
}

impl fmt::Display for Call {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {}", self.name, self.args.join(" "))
    }
}

impl fmt::Display for Clause {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let calls: Vec<String> = self.calls.iter().map(Call::to_string).collect();
        write!(f, "{} = {}", self.points.join(" "), calls.join(", "))
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let clauses: Vec<String> = self.clauses.iter().map(Clause::to_string).collect();
        write!(f, "{}", clauses.join("; "))?;
        self.goal.iter().try_for_each(|g| write!(f, " ? {g}"))
    }
}

impl Call {
    pub fn params(&self) -> Vec<&'static str> {
        definition(&self.name).map_or(vec![], |d| d.params.split(' ').collect())
    }

    /// What stands for a parameter.
    pub fn value(&self, param: &str) -> Option<&str> {
        let place = self.params().iter().position(|p| *p == param)?;
        self.args.get(place).map(String::as_str)
    }

    fn facts(&self) -> Vec<Fact> {
        let facts = definition(&self.name).map_or("", |d| d.facts);
        let fact = |text: &str| {
            let mut words = text.split(' ');
            let predicate = words.next().unwrap_or("").to_string();
            let (mut args, mut numbers) = (vec![], vec![]);
            for w in words {
                let value = self.value(w).unwrap_or(w);
                if is_number(w) || w.bytes().all(|c| c.is_ascii_digit()) {
                    numbers.push(value.parse().unwrap_or(0));
                } else {
                    args.push(value.to_string());
                }
            }
            Fact { predicate, args, numbers }
        };
        facts.split(", ").filter(|f| !f.is_empty()).map(fact).collect()
    }
}

impl Clause {
    /// The hypotheses this clause adds.
    pub fn facts(&self) -> Vec<Fact> {
        self.calls.iter().flat_map(Call::facts).collect()
    }
}

impl Problem {
    /// All hypotheses, in order.
    pub fn facts(&self) -> Vec<Fact> {
        self.clauses.iter().flat_map(Clause::facts).collect()
    }

    pub fn parse(text: &str) -> Result<Problem, String> {
        let (body, goal) = text.split_once('?').unwrap_or((text, ""));
        let mut p = Problem { clauses: vec![], goal: None, points: vec![] };
        for chunk in body.split(';').map(str::trim).filter(|c| !c.is_empty()) {
            let (left, right) = chunk.split_once('=').unwrap_or((chunk, ""));
            let name = |w: &str| w.split('@').next().unwrap_or("").to_string();
            let points: Vec<String> = left.split_whitespace().map(name).collect();
            if right.is_empty() || points.is_empty() {
                return Err(format!("expected 'points = construction': {chunk}"));
            }
            for point in &points {
                if p.points.contains(point) {
                    return Err(format!("point defined twice: {point}"));
                }
                p.points.push(point.clone());
            }
            let calls = right.split(',').map(|c| call(c, &points, &p.points));
            let calls = calls.collect::<Result<_, _>>()?;
            p.clauses.push(Clause { points, calls });
        }
        let mut goal = goal.split_whitespace();
        if let Some(predicate) = goal.next() {
            // other systems' names for similar and congruent mirror images; here the picture decides
            let predicate = match predicate {
                "simtrir" => "simtri",
                "contrir" => "contri",
                same => same,
            };
            let (args, numbers): (Vec<&str>, _) =
                goal.partition(|w| p.points.iter().any(|q| q == w));
            let number = |w: &str| w.parse().map_err(|_| format!("unknown point: {w}"));
            p.goal = Some(Fact {
                predicate: predicate.into(),
                args: args.into_iter().map(String::from).collect(),
                numbers: numbers.into_iter().map(number).collect::<Result<_, _>>()?,
            });
        }
        Ok(p)
    }
}

fn call(text: &str, new: &[String], known: &[String]) -> Result<Call, String> {
    let mut args = words(text);
    let d = args.first().and_then(|n| definition(n));
    let d = d.ok_or_else(|| format!("unknown construction: {}", text.trim()))?;
    args.remove(0);
    let params: Vec<&str> = d.params.split(' ').collect();
    let made: Vec<&str> = d.made.split(' ').collect();
    if args.len() + made.len() == params.len() && new.len() == made.len() {
        let (mut made_now, mut given) = (new.iter(), args.iter());
        let next = |p: &&str| if made.contains(p) { made_now.next() } else { given.next() };
        args = params.iter().filter_map(next).cloned().collect();
    }
    if args.len() != params.len() {
        return Err(format!("{} takes {} arguments: {}", d.name, params.len(), text.trim()));
    }
    for (param, arg) in params.iter().zip(&args) {
        if !is_number(param) && !known.contains(arg) {
            return Err(format!("unknown point: {arg}"));
        }
    }
    Ok(Call { name: d.name.into(), args })
}

/// Reads a benchmark file: a line with the name, then a line with the problem.
pub fn read_problems(path: &str) -> Result<Vec<(String, String)>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    let lines: Vec<&str> = lines.collect();
    if lines.len() % 2 == 1 {
        return Err(format!("{path}: the last problem has a name and no text"));
    }
    Ok(lines.chunks(2).map(|c| (c[0].into(), c[1].into())).collect())
}
