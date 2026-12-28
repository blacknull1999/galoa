//! Proofs and discoveries for people: in words, and as an animated drawing.

pub mod draw;
pub mod prose;

use crate::check::relation::System;
use crate::json::Json;

/// An unknown with its coefficient, in the order in which the engine wrote it.
pub enum Term {
    Pair(i64, String, String),
    Number(i64, i64),
}

pub struct Claim {
    pub system: System,
    pub terms: Vec<Term>,
}

/// A claim and the earlier steps that it combines, with coefficients.
pub struct Premise {
    pub claim: Claim,
    pub from: Vec<(usize, i64, i64)>,
}

pub struct Step {
    pub rule: String,
    pub points: Vec<String>,
    pub premises: Vec<Premise>,
    pub claim: Claim,
}

pub type Points = Vec<(String, [f64; 2])>;

pub struct Proof {
    pub name: String,
    pub problem: String,
    pub points: Points,
    pub steps: Vec<Step>,
    pub goal: Vec<Premise>,
}

impl Claim {
    fn read(j: &Json) -> Option<Claim> {
        let system = match j.get("sys")?.str()? {
            "dir" => System::Dir,
            "log" => System::Log,
            "len" => System::Len,
            _ => System::Sqr,
        };
        let term = |t: &Json| match t.list() {
            [c, a, b] => Some(Term::Pair(c.int()?, a.str()?.into(), b.str()?.into())),
            [c, n] => Some(Term::Number(c.int()?, n.int()?)),
            _ => None,
        };
        let terms = j.get("terms")?.list().iter().map(term).collect::<Option<_>>()?;
        Some(Claim { system, terms })
    }

    fn pairs(&self) -> impl Iterator<Item = (i64, &str, &str)> {
        self.terms.iter().filter_map(|t| match t {
            Term::Pair(c, a, b) => Some((*c, a.as_str(), b.as_str())),
            Term::Number(..) => None,
        })
    }

    fn numbers(&self) -> impl Iterator<Item = (i64, i64)> {
        self.terms.iter().filter_map(|t| match t {
            Term::Number(c, n) => Some((*c, *n)),
            Term::Pair(..) => None,
        })
    }
}

impl Premise {
    fn read(j: &Json) -> Option<Premise> {
        let origin = |o: &Json| match o.list() {
            [i, p, q] => Some((usize::try_from(i.int()?).ok()?, p.int()?, q.int()?)),
            _ => None,
        };
        let from = j.get("from")?.list().iter().map(origin).collect::<Option<_>>()?;
        Some(Premise { claim: Claim::read(j.get("claim")?)?, from })
    }
}

impl Proof {
    pub fn read(j: &Json) -> Option<Proof> {
        let premises = |j: &Json| j.list().iter().map(Premise::read).collect::<Option<Vec<_>>>();
        let step = |s: &Json| {
            Some(Step {
                rule: s.get("rule")?.str()?.into(),
                points: s.get("points")?.strings(),
                premises: premises(s.get("premises")?)?,
                claim: Claim::read(s.get("claim")?)?,
            })
        };
        let point = |(n, p): &(String, Json)| match p.list() {
            [x, y] => Some((n.clone(), [x.number()?, y.number()?])),
            _ => None,
        };
        Some(Proof {
            name: j.get("name").and_then(Json::str).unwrap_or("").into(),
            problem: j.get("problem")?.str()?.into(),
            points: j.get("points")?.items().iter().map(point).collect::<Option<_>>()?,
            steps: j.get("steps")?.list().iter().map(step).collect::<Option<_>>()?,
            goal: premises(j.get("goal")?)?,
        })
    }
}
