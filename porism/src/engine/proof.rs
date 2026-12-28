//! From a closed figure back to a proof.
//!
//! While recording, the closure keeps every step it could make at each level, including redundant
//! ones, so there are usually many ways to derive a relation. A premise is certified by writing it
//! as a rational combination of conclusions from lower levels. Among the possible combinations we
//! look for one whose complete ancestry is small, by exchanging elements of the basis, and then try
//! to delete steps from the finished proof.

use super::field::{self as fp, Fe};
use super::figure::{Figure, NCONST, NONE, PAIR, PRIMES, Rule};
use super::problem::{Fact, Name, Problem};
use super::system::{DIR, NSYS, Term};
use crate::text::g17;
use std::fmt::Write;

const NO_LIMIT: u32 = u32::MAX;
/// Terms in a combination while it is being shortened.
const LONGEST: usize = 256;

/// A step and its rational coefficient.
#[derive(Clone, Copy)]
struct Coef {
    step: u32,
    num: i64,
    den: i64,
}
type Combo = Vec<Coef>;

/// A combination of steps over the field.
type Support = Vec<(u32, Fe)>;

/// Sparse rows, one behind the other.
#[derive(Default)]
struct Rows {
    data: Vec<(u32, Fe)>,
    /// where each row ends
    end: Vec<u32>,
}

impl Rows {
    fn push(&mut self, row: impl Iterator<Item = (u32, Fe)>) {
        self.data.extend(row);
        self.end.push(self.data.len() as u32);
    }
    fn get(&self, k: usize) -> &[(u32, Fe)] {
        let start = if k == 0 { 0 } else { self.end[k - 1] };
        &self.data[start as usize..self.end[k] as usize]
    }
}

/// The steps of one system: a basis, and how the other steps depend on it.
struct Pool {
    nv: usize,
    item: Vec<u32>,
    pivot: Vec<u32>,
    /// rows in reduced form, sparse
    row: Rows,
    /// each row as a combination of the basis steps
    comb: Rows,
    /// a step and how it depends on the basis; short ones only, the others are never used
    circuits: Vec<u32>,
    parts: Rows,
}

/// Memory of a finished call of `certify`, which calls itself.
#[derive(Default)]
struct Scratch {
    v: Vec<Fe>,
    coef: Vec<Fe>,
    set: Vec<u64>,
    t: Support,
}

struct Prover<'a> {
    f: &'a Figure,
    words: usize,
    /// ancestors of each step that was settled, itself included
    ancestors: Vec<Option<Box<[u64]>>>,
    /// chosen certificate of each premise; None if there is none
    cert: Vec<Vec<Option<Combo>>>,
    spare: Vec<Scratch>,
}

fn sparse(v: &[Fe]) -> impl Iterator<Item = (u32, Fe)> {
    v.iter().enumerate().filter(|(_, c)| **c != 0).map(|(i, &c)| (i as u32, c))
}

impl Pool {
    fn new(f: &Figure, sys: usize, allowed: Option<&[bool]>) -> Pool {
        let list = &f.steps.list;
        let mut order: Vec<u32> = (0..list.len() as u32)
            .filter(|&i| {
                let i = i as usize;
                list[i].claim.sys as usize == sys && allowed.is_none_or(|a| a[i])
            })
            .collect();
        order.sort_by_key(|&i| {
            let s = &list[i as usize];
            (s.level, 8 * s.premises.n as u32 + s.claim.terms.n as u32, i)
        });
        let nv = f.sys[sys].nv;
        let mut q = Pool {
            nv,
            item: vec![],
            pivot: vec![],
            row: Rows::default(),
            comb: Rows::default(),
            circuits: vec![],
            parts: Rows::default(),
        };
        let (mut v, mut coef) = (vec![0; nv], vec![]);
        for i in order {
            let claim = f.steps.terms(list[i as usize].claim);
            if q.reduce(f, claim, NO_LIMIT, &mut v, &mut coef) {
                if sparse(&coef).nth(8).is_none() {
                    q.circuits.push(i);
                    q.parts.push(sparse(&coef).map(|(k, c)| (q.item[k as usize], c)));
                }
                continue;
            }
            let Some(pivot) = v.iter().rposition(|&x| x != 0) else {
                continue;
            };
            let inv = fp::inv(v[pivot]);
            v.iter_mut().filter(|x| **x != 0).for_each(|x| *x = fp::mul(*x, inv));
            coef.iter_mut().filter(|x| **x != 0).for_each(|x| *x = fp::neg(fp::mul(*x, inv)));
            coef.push(inv);
            q.row.push(sparse(&v));
            q.comb.push(sparse(&coef));
            q.item.push(i);
            q.pivot.push(pivot as u32);
        }
        q
    }

    /// Writes r over the basis rows whose level is below `limit`; `coef` gets one entry per row.
    fn reduce(&self, f: &Figure, r: &[Term], limit: u32, v: &mut Vec<Fe>, coef: &mut Vec<Fe>) -> bool {
        v.clear();
        v.resize(self.nv, 0);
        r.iter().for_each(|t| v[t.v as usize] = fp::int(t.c as i64));
        coef.clear();
        coef.resize(self.item.len(), 0);
        for (k, &pivot) in self.pivot.iter().enumerate() {
            let c = v[pivot as usize];
            if c == 0 || f.steps.list[self.item[k] as usize].level >= limit {
                continue;
            }
            for &(i, x) in self.row.get(k) {
                v[i as usize] = fp::sub(v[i as usize], fp::mul(c, x));
            }
            for &(j, x) in self.comb.get(k) {
                coef[j as usize] = fp::add(coef[j as usize], fp::mul(c, x));
            }
        }
        v.iter().all(|&x| x == 0)
    }
}

/// s with its k-th step replaced by the circuit; false if that is impossible or too long.
fn exchange(step: u32, circuit: &[(u32, Fe)], s: &Support, k: usize, out: &mut Support) -> bool {
    let Some(&(_, mu)) = circuit.iter().find(|c| c.0 == s[k].0) else {
        return false;
    };
    let alpha = fp::mul(s[k].1, fp::inv(mu)); // s = ... + alpha (e - sum mu_j b_j)
    out.clone_from(s);
    for &(at, c) in circuit {
        let c = fp::neg(fp::mul(alpha, c));
        match out.iter_mut().find(|x| x.0 == at) {
            Some(x) => x.1 = fp::add(x.1, c),
            None => out.push((at, c)),
        }
    }
    match out.iter_mut().find(|x| x.0 == step) {
        Some(x) => x.1 = fp::add(x.1, alpha),
        None => out.push((step, alpha)),
    }
    if out.len() > LONGEST {
        return false;
    }
    out.retain(|x| x.1 != 0);
    true
}

impl Prover<'_> {
    /// The weight of everything needed for a support, on top of `base`; `set` is what is needed.
    fn price(&mut self, pools: &[Pool], s: &Support, base: &[u64], set: &mut Vec<u64>) -> u32 {
        set.clear();
        set.extend_from_slice(base);
        for &(step, _) in s {
            self.settle(pools, step);
            if let Some(a) = &self.ancestors[step as usize] {
                set.iter_mut().zip(a).for_each(|(x, a)| *x |= a);
            }
        }
        set.iter().map(|x| x.count_ones()).sum()
    }

    /// The cheapest combination found that gives the relation; adds what it needs to `base`.
    fn certify(&mut self, pools: &[Pool], sys: usize, r: &[Term], limit: u32, base: &mut Vec<u64>) -> Option<Combo> {
        let q = &pools[sys];
        let Scratch { mut v, mut coef, mut set, mut t } = self.spare.pop().unwrap_or_default();
        if !q.reduce(self.f, r, limit, &mut v, &mut coef) {
            return None;
        }
        let some = coef.iter().zip(&q.item).filter(|(c, _)| **c != 0);
        let mut s: Support = some.map(|(&c, &i)| (i, c)).collect();
        if s.len() > LONGEST {
            return None;
        }
        let mut best = self.price(pools, &s, base, &mut set);
        loop {
            let mut top = None;
            for (c, &step) in q.circuits.iter().enumerate() {
                if self.f.steps.list[step as usize].level >= limit {
                    continue;
                }
                let circuit = q.parts.get(c);
                for k in 0..s.len() {
                    if !exchange(step, circuit, &s, k, &mut t) || t.len() > s.len() + 3 {
                        continue;
                    }
                    let w = self.price(pools, &t, base, &mut set);
                    if w < best || w == best && t.len() < top.as_ref().unwrap_or(&s).len() {
                        best = w;
                        top = Some(t.clone());
                    }
                }
            }
            match top {
                Some(t) => s = t,
                None => break,
            }
        }
        self.price(pools, &s, base, &mut set);
        base.clone_from(&set);
        self.spare.push(Scratch { v, coef, set, t });
        s.iter().map(|&(step, c)| fp::to_frac(c).map(|(num, den)| Coef { step, num, den })).collect()
    }

    /// Chooses the certificates of a step's premises.
    fn settle(&mut self, pools: &[Pool], id: u32) {
        let i = id as usize;
        if self.ancestors[i].is_some() {
            return;
        }
        let f = self.f;
        let s = &f.steps.list[i];
        let mut a = vec![0; self.words];
        a[i / 64] |= 1 << (i % 64);
        let premises = f.steps.premises(s).iter();
        self.cert[i] = premises
            .map(|p| self.certify(pools, p.sys as usize, f.steps.terms(*p), s.level, &mut a))
            .collect();
        self.ancestors[i] = Some(a.into());
    }
}

pub struct Proof {
    /// indices of steps, increasing
    steps: Vec<u32>,
    premises: Vec<Vec<Combo>>,
    /// a certificate for each relation of the goal
    goal: Vec<Combo>,
}

fn prove_within(f: &Figure, goal: &Fact, allowed: Option<&[bool]>) -> Option<Proof> {
    let pools: [Pool; NSYS] = std::array::from_fn(|s| Pool::new(f, s, allowed));
    let n = f.steps.list.len();
    let words = n.div_ceil(64);
    let cert = std::iter::repeat_with(Vec::new).take(n).collect();
    let mut p = Prover { f, words, ancestors: vec![None; n], cert, spare: vec![] };
    let mut all = vec![0; words];
    let goal = f
        .relations(goal)
        .iter()
        .map(|r| p.certify(&pools, r.sys as usize, r.terms(), NO_LIMIT, &mut all))
        .collect::<Option<Vec<_>>>()?;
    let steps: Vec<u32> =
        (0..n as u32).filter(|i| all[*i as usize / 64] >> (i % 64) & 1 == 1).collect();
    let premises = steps
        .iter()
        .map(|&i| std::mem::take(&mut p.cert[i as usize]).into_iter().collect())
        .collect::<Option<_>>()?;
    Some(Proof { steps, premises, goal })
}

impl Proof {
    /// The figure must have been closed while recording.
    pub fn find(f: &Figure, goal: &Fact) -> Option<Proof> {
        let mut best = prove_within(f, goal, None)?;
        let mut again = true;
        while again {
            again = false;
            for i in (0..best.steps.len()).rev() {
                if i >= best.steps.len() {
                    continue;
                }
                let mut allowed = vec![false; f.steps.list.len()];
                best.steps.iter().for_each(|&s| allowed[s as usize] = true);
                allowed[best.steps[i] as usize] = false;
                if let Some(r) = prove_within(f, goal, Some(&allowed))
                    && r.steps.len() < best.steps.len()
                {
                    best = r;
                    again = true;
                }
            }
        }
        Some(best)
    }

    /// Steps first, then the terms of all certificates.
    pub fn weight(&self) -> usize {
        1000 * self.steps.len() + self.premises.iter().flatten().map(Vec::len).sum::<usize>()
    }

    pub fn json(&self, name: &str, p: &Problem, f: &Figure) -> String {
        let mut b = String::new();
        let index: std::collections::HashMap<u32, usize> =
            self.steps.iter().enumerate().map(|(i, &s)| (s, i)).collect();
        let combo = |c: &Combo| {
            let c = c.iter().map(|c| format!("[{},{},{}]", index[&c.step], c.num, c.den));
            c.collect::<Vec<_>>().join(",")
        };
        let claim = |sys: u8, t: &[Term]| relation(&p.names, sys, t);
        let _ = write!(b, "{{\"name\":\"{name}\",\"problem\":\"{}\",\"points\":{{", p.show());
        for (i, (name, at)) in p.names.iter().zip(&f.pt).enumerate() {
            let comma = if i > 0 { "," } else { "" };
            let _ = write!(b, "{comma}\"{name}\":[{},{}]", g17(at.x), g17(at.y));
        }
        b.push_str("},\"steps\":[");
        for (i, (&id, premises)) in self.steps.iter().zip(&self.premises).enumerate() {
            let s = &f.steps.list[id as usize];
            let comma = if i > 0 { "," } else { "" };
            let points = show_points(&p.names, s.rule, f.steps.points(s));
            let _ = write!(
                b,
                "{comma}\n{{\"rule\":\"{}\",\"level\":{},\"points\":[{points}],\"premises\":[",
                s.rule.name(),
                s.level
            );
            for (j, (r, c)) in f.steps.premises(s).iter().zip(premises).enumerate() {
                let comma = if j > 0 { "," } else { "" };
                let r = claim(r.sys, f.steps.terms(*r));
                let _ = write!(b, "{comma}{{\"claim\":{r},\"from\":[{}]}}", combo(c));
            }
            let _ = write!(b, "],\"claim\":{}}}", claim(s.claim.sys, f.steps.terms(s.claim)));
        }
        b.push_str("],\"goal\":[");
        let goal = p.goal.map(|g| f.relations(&g)).unwrap_or_default();
        for (i, (r, c)) in goal.iter().zip(&self.goal).enumerate() {
            let comma = if i > 0 { "," } else { "" };
            let r = claim(r.sys, r.terms());
            let _ = write!(b, "{comma}{{\"claim\":{r},\"from\":[{}]}}", combo(c));
        }
        b.push_str("]}");
        b
    }
}

fn relation(names: &[Name], sys: u8, terms: &[Term]) -> String {
    let term = |t: &Term| match (t.v as usize).checked_sub(NCONST) {
        Some(v) => {
            let [i, j] = PAIR[v].map(|i| names[i as usize]);
            format!("[{},\"{i}\",\"{j}\"]", t.c)
        }
        None => format!("[{},{}]", t.c, if sys as usize == DIR { 1 } else { PRIMES[t.v as usize] }),
    };
    let terms: Vec<_> = terms.iter().map(term).collect();
    let sys = ["dir", "log", "len", "sqr"][sys as usize];
    format!("{{\"sys\":\"{sys}\",\"terms\":[{}]}}", terms.join(","))
}

/// The points of a step, some of which are numbers.
fn show_points(names: &[Name], rule: Rule, points: &[u8]) -> String {
    let show = |(j, &q): (usize, &u8)| {
        let number = match rule {
            Rule::Scale | Rule::Stewart => j >= 4,
            Rule::Ceva if j <= 8 => j == 8,
            Rule::Same => j == 5,
            // the constants of the law of sines follow a mark
            Rule::Sines | Rule::Arcsine | Rule::Ceva => points[j - j % 3] == NONE,
            _ => false,
        };
        match names.get(q as usize).filter(|_| !number) {
            Some(name) => format!("\"{name}\""),
            None => q.to_string(),
        }
    };
    points.iter().enumerate().map(show).collect::<Vec<_>>().join(",")
}
