//! Text in, proof out.

use super::field::Fe;
use super::figure::Figure;
use super::problem::{Drawing, Problem, Vec2};
use super::proof::Proof;
use super::search::{self, Options, Outcome};
use super::sketch::{self, NEARBY};

pub struct Answer {
    pub status: &'static str,
    pub attempts: u64,
    pub seconds: f64,
    /// the clauses of the points that were added
    pub auxiliary: Vec<String>,
    /// the proof in JSON
    pub proof: Option<String>,
}

/// Closes the figure while recording and writes the shortest proof over a few diagrams. If `near`,
/// they are all next to the first.
fn write_proof(name: &str, d: &Drawing, rules: u8, drafts: usize, near: bool) -> Option<String> {
    let p = &d.p;
    let goal = p.goal.as_ref()?;
    let draft = |i: usize| -> Option<(usize, String)> {
        let mut rng = 1000 + i as u64;
        let at = if i == 0 {
            d.pts.clone()
        } else if near {
            sketch::near(p, &d.pts, NEARBY, &mut rng).filter(|at| sketch::holds(goal, at, 1e-7))?
        } else {
            sketch::problem(p, &mut rng, 2000, 10)?
        };
        let mut f = Figure::load_with(p, &at, rules, 1 + i as u64, true);
        if !f.close(Some(goal), search::ROUNDS) || f.bad > 0 {
            return None;
        }
        let proof = Proof::find(&f, goal)?;
        Some((proof.weight(), proof.json(name, p, &f)))
    };
    // the first of the lightest
    let found: Vec<_> = std::thread::scope(|s| {
        let draft = &draft;
        let work: Vec<_> = (0..drafts).map(|i| s.spawn(move || draft(i))).collect();
        work.into_iter().filter_map(|w| w.join().ok().flatten()).collect()
    });
    found.into_iter().min_by_key(|f| f.0).map(|f| f.1)
}

/// A diagram is used only if the goal is true on it, so when there is none, look again without.
fn status(p: &Problem, r: &Outcome) -> &'static str {
    if r.solved {
        return "proved";
    }
    if r.drawn {
        return "open";
    }
    let mut p = p.clone();
    p.goal = None;
    let mut rng: Fe = 1;
    if sketch::problem(&p, &mut rng, 2000, 10).is_some() { "false" } else { "no diagram" }
}

/// `drafts`: the number of proofs to write before keeping the shortest; 0 returns only the outcome.
pub fn solve(name: &str, text: &str, o: &Options, drafts: usize) -> Result<Answer, String> {
    let p = Problem::parse(text)?;
    if p.goal.is_none() {
        return Err("the problem has no goal".into());
    }
    let mut o = o.clone();
    o.picture = o.picture.take().and_then(|at| complete(text, at, o.seed));
    let r = search::solve(&p, &o);
    let all = &r.drawing.p;
    let added = if r.solved { p.clauses.len()..all.clauses.len() } else { 0..0 };
    let near = o.picture.is_some();
    let write = r.solved && drafts > 0;
    Ok(Answer {
        status: status(&p, &r),
        attempts: r.attempts,
        seconds: r.seconds,
        auxiliary: added.map(|k| all.show_clause(k)).collect(),
        proof: if write { write_proof(name, &r.drawing, o.rules, drafts, near) } else { None },
    })
}

fn complete(text: &str, at: Vec<Vec2>, mut seed: u64) -> Option<Vec<Vec2>> {
    let mut at = super::board::complete(text, at)?;
    sketch::upright(&mut at, &mut seed);
    Some(at)
}
