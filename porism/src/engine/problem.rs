//! The problem language as the engine reads it: parsing, printing, and the facts of a construction.
//!
//!   a b c = triangle a b c; h = on_tline h b a c, on_tline h c a b ? perp a h b c

use crate::defs::{DEFINITIONS, Sketch};
use std::fmt::{self, Write};
use std::sync::{Arc, LazyLock};

pub const MAXP: usize = 64;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

/// The name of a point: at most eleven bytes, padded with zeros.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Name([u8; 12]);

impl Name {
    pub fn new(s: &str) -> Option<Name> {
        let mut b = [0; 12];
        b.get_mut(..s.len()).filter(|_| s.len() < 12)?.copy_from_slice(s.as_bytes());
        Some(Name(b))
    }
    pub fn as_str(&self) -> &str {
        let n = self.0.iter().position(|&b| b == 0).unwrap_or(12);
        std::str::from_utf8(&self.0[..n]).unwrap_or("?")
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Call {
    pub def: u8,
    pub narg: u8,
    pub arg: [u8; 12],
    pub num: i16,
}

impl Call {
    pub fn args(&self) -> &[u8] {
        &self.arg[..self.narg as usize]
    }
    pub fn sketch(&self) -> Sketch {
        DEFINITIONS[self.def as usize].sketch
    }
    pub fn name(&self) -> &'static str {
        DEFINITIONS[self.def as usize].name
    }
}

/// New points `first..first + npt` and the constructions that place them.
#[derive(Clone, Default)]
pub struct Clause {
    pub first: u8,
    pub npt: u8,
    pub ncall: u8,
    pub calls: [Call; 4],
    pub fixed: Option<Arc<[Vec2]>>,
}

impl Clause {
    pub fn calls(&self) -> &[Call] {
        &self.calls[..self.ncall as usize]
    }
    pub fn points(&self) -> std::ops::Range<usize> {
        self.first as usize..(self.first + self.npt) as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pred {
    #[default]
    Coll,
    Para,
    Perp,
    Cong,
    Eqangle,
    Eqratio,
    Cyclic,
    Midp,
    Simtri,
    Contri,
    Rconst,
    Aconst,
}

/// Name, points, numbers.
const PREDICATES: [(Pred, &str, usize, usize); 12] = [
    (Pred::Coll, "coll", 3, 0),
    (Pred::Para, "para", 4, 0),
    (Pred::Perp, "perp", 4, 0),
    (Pred::Cong, "cong", 4, 0),
    (Pred::Eqangle, "eqangle", 8, 0),
    (Pred::Eqratio, "eqratio", 8, 0),
    (Pred::Cyclic, "cyclic", 4, 0),
    (Pred::Midp, "midp", 3, 0),
    (Pred::Simtri, "simtri", 6, 0),
    (Pred::Contri, "contri", 6, 0),
    (Pred::Rconst, "rconst", 4, 2),
    (Pred::Aconst, "aconst", 3, 1),
];

/// `simtrir` and `contrir` are other systems' names for mirror images; here the picture decides.
fn predicate(name: &str) -> Option<Pred> {
    let name = match name {
        "simtrir" => "simtri",
        "contrir" => "contri",
        n => n,
    };
    PREDICATES.iter().find(|p| p.1 == name).map(|p| p.0)
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Fact {
    pub pred: Pred,
    pub n: u8,
    pub p: [u8; 12],
    pub num: [i16; 2],
}

impl Fact {
    pub fn new(pred: Pred, points: &[u8]) -> Fact {
        let mut p = [0; 12];
        p[..points.len()].copy_from_slice(points);
        Fact { pred, n: points.len() as u8, p, num: [0; 2] }
    }
    pub fn points(&self) -> &[u8] {
        &self.p[..self.n as usize]
    }
}

#[derive(Clone, Default)]
pub struct Problem {
    pub names: Vec<Name>,
    /// clause that creates the point
    pub owner: Vec<u8>,
    pub clauses: Vec<Clause>,
    pub goal: Option<Fact>,
}

/// A problem and a picture of it.
#[derive(Clone, Default)]
pub struct Drawing {
    pub p: Problem,
    pub pts: Vec<Vec2>,
}

/// A fact of a construction: which argument goes where. -1 stands for the numeric argument.
struct Pattern {
    pred: Pred,
    args: Vec<u8>,
    nums: Vec<i16>,
}

pub struct Info {
    pub made: Vec<bool>,
    pub number: Option<usize>,
    facts: Vec<Pattern>,
}

/// The table of constructions, read once.
static INFO: LazyLock<Vec<Info>> = LazyLock::new(|| {
    let read = |d: &crate::defs::Definition| {
        let params: Vec<&str> = d.params.split(' ').collect();
        let capital = |w: &str| w.as_bytes()[0].is_ascii_uppercase();
        let facts = d.facts.split(", ").filter(|f| !f.is_empty()).map(|f| {
            let mut words = f.split(' ');
            let pred = predicate(words.next().unwrap_or("")).expect("a predicate");
            let (mut args, mut nums) = (vec![], vec![]);
            for w in words {
                match w.parse::<i16>() {
                    Ok(n) => nums.push(n),
                    _ if capital(w) => nums.push(-1),
                    _ => args.push(params.iter().position(|p| *p == w).expect("a parameter") as u8),
                }
            }
            Pattern { pred, args, nums }
        });
        Info {
            made: params.iter().map(|p| d.made.split(' ').any(|m| m == *p)).collect(),
            number: params.iter().position(|p| capital(p)),
            facts: facts.collect(),
        }
    };
    DEFINITIONS.iter().map(read).collect()
});

pub fn info(def: u8) -> &'static Info {
    &INFO[def as usize]
}

pub fn definition(name: &str) -> Option<u8> {
    DEFINITIONS.iter().position(|d| d.name == name).map(|i| i as u8)
}

struct Lexer<'a> {
    s: &'a str,
    tok: &'a str,
}

impl<'a> Lexer<'a> {
    fn next(&mut self) -> bool {
        self.s = self.s.trim_start_matches([' ', '\t']);
        let word = |c: char| c.is_ascii_alphanumeric() || "_@.-'".contains(c);
        let n = match self.s.chars().next() {
            None | Some('\n' | '\r') => 0,
            Some(c) if word(c) => self.s.find(|c| !word(c)).unwrap_or(self.s.len()),
            Some(c) => c.len_utf8(),
        };
        (self.tok, self.s) = self.s.split_at(n);
        n > 0
    }
}

impl Problem {
    pub fn npt(&self) -> usize {
        self.names.len()
    }

    pub fn find(&self, name: &str) -> Option<u8> {
        self.names.iter().position(|n| n.as_str() == name).map(|i| i as u8)
    }

    fn parse_clause(&mut self, lx: &mut Lexer) -> Result<(), String> {
        if self.clauses.len() >= MAXP {
            return Err("too many clauses".into());
        }
        let mut c = Clause { first: self.npt() as u8, ..Clause::default() };
        let mut fixed = vec![];
        lx.tok = "";
        while lx.next() && lx.tok != "=" {
            if c.npt >= 8 || self.npt() >= MAXP {
                return Err("too many points".into());
            }
            let (name, at) = lx.tok.split_once('@').map_or((lx.tok, None), |(n, a)| (n, Some(a)));
            if let Some(at) = at {
                let (x, y) = at.split_once('_').unwrap_or((at, "0"));
                fixed.resize(c.npt as usize, Vec2::default());
                fixed.push(Vec2 { x: x.parse().unwrap_or(0.0), y: y.parse().unwrap_or(0.0) });
            }
            let short = Name::new(name).ok_or_else(|| format!("point name too long: {name}"))?;
            if self.find(name).is_some() {
                return Err(format!("point defined twice: {name}"));
            }
            self.names.push(short);
            self.owner.push(self.clauses.len() as u8);
            c.npt += 1;
        }
        if lx.tok != "=" || c.npt == 0 {
            return Err("expected 'points = construction'".into());
        }
        if !fixed.is_empty() {
            fixed.resize(c.npt as usize, Vec2::default());
            c.fixed = Some(fixed.into());
        }
        let mut more = true;
        while more {
            if !lx.next() {
                return Err("expected a construction".into());
            }
            if c.ncall >= 4 {
                return Err("too many constructions in one clause".into());
            }
            let def = definition(lx.tok).ok_or_else(|| format!("unknown construction: {}", lx.tok))?;
            let made = &info(def).made;
            let mut call = Call { def, narg: made.len() as u8, ..Call::default() };
            let mut args: Vec<u8> = vec![];
            more = false;
            while lx.next() {
                match lx.tok {
                    "," => {
                        more = true;
                        break;
                    }
                    ";" | "?" => break,
                    _ => (),
                }
                if args.len() >= 12 {
                    return Err("too many arguments".into());
                }
                args.push(match self.find(lx.tok) {
                    Some(q) => q,
                    None => {
                        let v: f64 =
                            lx.tok.parse().map_err(|_| format!("unknown point: {}", lx.tok))?;
                        call.num = v as i16;
                        0
                    }
                });
            }
            let nmade = made.iter().filter(|&&m| m).count();
            if args.len() == made.len() {
                call.arg[..args.len()].copy_from_slice(&args);
            } else if args.len() + nmade == made.len() && nmade == c.npt as usize {
                let (mut new, mut old) = (c.first.., args.iter()); // the new points were left out
                for (a, &m) in call.arg.iter_mut().zip(made) {
                    *a = if m { new.next().unwrap_or(0) } else { *old.next().unwrap_or(&0) };
                }
            } else {
                return Err(format!("{} takes {} arguments", call.name(), made.len()));
            }
            c.calls[c.ncall as usize] = call;
            c.ncall += 1;
        }
        self.clauses.push(c);
        Ok(())
    }

    /// Adds one clause, or leaves the problem as it was.
    pub fn append(&mut self, text: &str) -> Result<(), String> {
        let n = self.npt();
        self.parse_clause(&mut Lexer { s: text, tok: "" }).inspect_err(|_| self.truncate(n))
    }

    /// Forgets the points from number n on, and their clauses.
    pub fn truncate(&mut self, n: usize) {
        if n < self.npt() && n < self.owner.len() {
            self.clauses.truncate(self.owner[n] as usize);
        }
        self.names.truncate(n);
        self.owner.truncate(n);
    }

    pub fn parse(text: &str) -> Result<Problem, String> {
        let mut p = Problem::default();
        let mut lx = Lexer { s: text, tok: "" };
        loop {
            p.parse_clause(&mut lx)?;
            if lx.tok != ";" {
                break;
            }
            let rest = lx.s.trim_start_matches(' ');
            if rest.is_empty() || rest.starts_with('\n') {
                return Ok(p); // a trailing semicolon
            }
            if rest.starts_with('?') {
                lx.next();
                break;
            }
        }
        if lx.tok != "?" {
            return Ok(p);
        }
        if !lx.next() {
            return Err("expected a goal".into());
        }
        let pred = predicate(lx.tok).ok_or_else(|| format!("unknown predicate: {}", lx.tok))?;
        let (mut points, mut nums) = (vec![], vec![]);
        while lx.next() {
            if points.len() >= 12 {
                return Err("too many points in the goal".into());
            }
            match (p.find(lx.tok), lx.tok.parse::<i16>()) {
                (Some(q), _) => points.push(q),
                (None, Ok(n)) if n >= 0 && nums.len() < 2 => nums.push(n),
                _ => return Err(format!("unknown point: {}", lx.tok)),
            }
        }
        let (_, name, npt, nnum) = PREDICATES[pred as usize];
        if points.len() < npt || nums.len() != nnum {
            return Err(format!("{name} takes {npt} points"));
        }
        let mut goal = Fact::new(pred, &points);
        goal.num[..nnum].copy_from_slice(&nums);
        p.goal = Some(goal);
        Ok(p)
    }

    pub fn show_fact(&self, f: &Fact) -> String {
        let (_, name, _, nnum) = PREDICATES[f.pred as usize];
        let mut s = name.to_string();
        for &q in f.points() {
            let _ = write!(s, " {}", self.names[q as usize]);
        }
        for n in &f.num[..nnum] {
            let _ = write!(s, " {n}");
        }
        s
    }

    pub fn show_clause(&self, k: usize) -> String {
        let c = &self.clauses[k];
        let mut s = String::new();
        for i in c.points() {
            let _ = write!(s, "{} ", self.names[i]);
        }
        s.push('=');
        for (j, q) in c.calls().iter().enumerate() {
            let _ = write!(s, "{} {}", if j > 0 { "," } else { "" }, q.name());
            let number = info(q.def).number;
            for (i, &a) in q.args().iter().enumerate() {
                let _ = match number {
                    Some(n) if n == i => write!(s, " {}", q.num),
                    _ => write!(s, " {}", self.names[a as usize]),
                };
            }
        }
        s
    }

    pub fn show(&self) -> String {
        let clauses: Vec<_> = (0..self.clauses.len()).map(|k| self.show_clause(k)).collect();
        let text = clauses.join("; ");
        match &self.goal {
            Some(g) => format!("{text} ? {}", self.show_fact(g)),
            None => text,
        }
    }

    pub fn facts(&self, k: usize) -> impl Iterator<Item = Fact> + '_ {
        self.clauses[k].calls().iter().flat_map(facts)
    }

    /// x1, x2, ... without the names that are taken.
    pub fn fresh(&self) -> Name {
        let free = |id: &u32| self.find(&format!("x{id}")).is_none();
        Name::new(&format!("x{}", (1..).find(free).unwrap_or(0))).unwrap_or_default()
    }
}

pub fn facts(q: &Call) -> impl Iterator<Item = Fact> + '_ {
    info(q.def).facts.iter().map(|t| {
        let mut f = Fact { pred: t.pred, n: t.args.len() as u8, ..Fact::default() };
        for (p, &a) in f.p.iter_mut().zip(&t.args) {
            *p = q.arg[a as usize];
        }
        for (n, &v) in f.num.iter_mut().zip(&t.nums) {
            *n = if v < 0 { q.num } else { v };
        }
        f
    })
}

impl Drawing {
    /// One more point, placed by a clause.
    pub fn push(&mut self, at: Vec2, mut clause: Clause) {
        let n = self.p.npt();
        clause.first = n as u8;
        self.pts.truncate(n);
        self.pts.push(at);
        let name = self.p.fresh();
        self.p.names.push(name);
        self.p.owner.push(self.p.clauses.len() as u8);
        self.p.clauses.push(clause);
    }

    /// Removes point k, which has a clause of its own, unless something else uses it.
    pub fn remove(&mut self, k: usize) -> bool {
        let cl = self.p.owner[k] as usize;
        let uses = |c: &Clause| c.calls().iter().any(|q| q.args().contains(&(k as u8)));
        if self.p.clauses[cl + 1..].iter().any(uses) {
            return false;
        }
        self.p.names.remove(k);
        self.p.owner.remove(k);
        self.pts.remove(k);
        self.p.clauses.remove(cl);
        self.p.owner[k..].iter_mut().for_each(|o| *o -= 1);
        for c in &mut self.p.clauses[cl..] {
            c.first -= 1;
            let n = c.ncall as usize;
            for q in &mut c.calls[..n] {
                let n = q.narg as usize;
                q.arg[..n].iter_mut().filter(|a| **a > k as u8).for_each(|a| *a -= 1);
            }
        }
        true
    }
}

