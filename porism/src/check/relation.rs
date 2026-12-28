//! What a claim says: a linear equation between directions, logarithms of lengths, lengths or
//! squared lengths, with exact rational coefficients.

use crate::json::Json;
use crate::language::Fact;

/// A fraction in lowest terms with a positive denominator. Operations give None when a number
/// outgrows 127 bits, which no honest proof comes near.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fraction {
    pub num: i128,
    pub den: i128,
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

impl Fraction {
    pub fn new(num: i128, den: i128) -> Option<Fraction> {
        if den == 0 {
            return None;
        }
        let g = gcd(num, den) * den.signum();
        Some(Fraction { num: num / g, den: den / g })
    }
    pub fn whole(x: i64) -> Fraction {
        Fraction { num: x as i128, den: 1 }
    }
    pub fn plus(self, o: Fraction) -> Option<Fraction> {
        let (a, b) = (self.num.checked_mul(o.den)?, o.num.checked_mul(self.den)?);
        Fraction::new(a.checked_add(b)?, self.den.checked_mul(o.den)?)
    }
    pub fn times(self, o: Fraction) -> Option<Fraction> {
        Fraction::new(self.num.checked_mul(o.num)?, self.den.checked_mul(o.den)?)
    }
    pub fn over(self, o: Fraction) -> Option<Fraction> {
        self.times(Fraction::new(o.den, o.num)?)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum System {
    Dir,
    Log,
    Len,
    Sqr,
}

/// An unknown: a pair of points in alphabetical order, or a number, which is one degree in `Dir` and
/// a prime standing for its logarithm in `Log`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Key {
    Pair(String, String),
    Number(i64),
}

pub fn pair(a: &str, b: &str) -> Key {
    Key::Pair(a.min(b).into(), a.max(b).into())
}

/// `sum(c * u) = 0` over the unknowns of one system; a direction is meant modulo 180 degrees.
#[derive(Clone, PartialEq, Debug)]
pub struct Relation {
    pub system: System,
    /// in the order of the keys, without zeros
    pub terms: Vec<(Key, Fraction)>,
}

const DEGREE: Key = Key::Number(1);
const PRIMES: [i64; 4] = [2, 3, 5, 7];

impl Relation {
    /// Adds up terms with equal keys.
    pub fn of(system: System, mut terms: Vec<(Key, Fraction)>) -> Option<Relation> {
        terms.sort_by(|a, b| a.0.cmp(&b.0));
        let mut kept: Vec<(Key, Fraction)> = vec![];
        for (key, c) in terms {
            match kept.last_mut() {
                Some(last) if last.0 == key => last.1 = last.1.plus(c)?,
                _ => kept.push((key, c)),
            }
        }
        kept.retain(|t| t.1.num != 0);
        Some(Relation { system, terms: kept })
    }

    pub fn from_json(data: &Json) -> Option<Relation> {
        let system = match data.get("sys")?.str()? {
            "dir" => System::Dir,
            "log" => System::Log,
            "len" => System::Len,
            "sqr" => System::Sqr,
            _ => return None,
        };
        let term = |t: &Json| {
            let key = match t.list() {
                [_, a, b] => pair(a.str()?, b.str()?),
                [_, n] => Key::Number(n.int()?),
                _ => return None,
            };
            Some((key, Fraction::whole(t.list()[0].int()?)))
        };
        Relation::of(system, data.get("terms")?.list().iter().map(term).collect::<Option<_>>()?)
    }

    pub fn points(&self) -> impl Iterator<Item = &String> {
        self.terms.iter().flat_map(|(key, _)| match key {
            Key::Pair(a, b) => vec![a, b],
            Key::Number(_) => vec![],
        })
    }

    /// The terms without whole degrees, and these.
    fn parts(&self) -> (Vec<&(Key, Fraction)>, Fraction) {
        let degree = |t: &&(Key, Fraction)| self.system == System::Dir && t.0 == DEGREE;
        let turn = self.terms.iter().find(degree).map_or(Fraction::whole(0), |t| t.1);
        (self.terms.iter().filter(|t| !degree(t)).collect(), turn)
    }

    /// Equality of statements: up to a factor, and up to half-turns for directions.
    pub fn same_as(&self, other: &Relation) -> bool {
        let ((a, turn), (b, other_turn)) = (self.parts(), other.parts());
        if self.system != other.system || a.is_empty() || a.len() != b.len() {
            return false;
        }
        let Some(ratio) = a[0].1.over(b[0].1) else {
            return false;
        };
        if !a.iter().zip(&b).all(|(x, y)| x.0 == y.0 && ratio.times(y.1) == Some(x.1)) {
            return false;
        }
        if self.system != System::Dir {
            return true;
        }
        let minus = Fraction { num: -ratio.num, den: ratio.den };
        let off = other_turn.times(minus).and_then(|t| turn.plus(t));
        ratio.num.abs() == 1 && ratio.den == 1 && off.is_some_and(|t| t.den == 1 && t.num % 180 == 0)
    }
}

// ---------- what the predicates mean ----------

type Signed<'a> = (i64, &'a str, &'a str);

fn linear(system: System, signed: &[Signed], numbers: Vec<(Key, Fraction)>) -> Option<Relation> {
    let terms = signed.iter().map(|&(c, a, b)| (pair(a, b), Fraction::whole(c)));
    Relation::of(system, terms.chain(numbers).collect())
}

fn directions(signed: &[Signed], degrees: i64) -> Option<Relation> {
    linear(System::Dir, signed, vec![(DEGREE, Fraction::whole(-degrees))])
}

fn lengths(signed: &[Signed], ratio: (i64, i64)) -> Option<Relation> {
    let mut numbers = vec![];
    for (mut n, sign) in [(ratio.0, -1), (ratio.1, 1)] {
        for prime in PRIMES {
            while n != 0 && n % prime == 0 {
                n /= prime;
                numbers.push((Key::Number(prime), Fraction::whole(sign)));
            }
        }
        if n != 1 {
            return None;
        }
    }
    linear(System::Log, signed, numbers)
}

/// A fact as a conjunction of relations; each one comes with its equivalent forms.
pub fn statements(fact: &Fact) -> Result<Vec<Vec<Relation>>, String> {
    meaning(fact).ok_or_else(|| format!("no meaning is known for: {fact}"))
}

fn meaning(fact: &Fact) -> Option<Vec<Vec<Relation>>> {
    let p: Vec<&str> = fact.args.iter().map(String::as_str).collect();
    let two = |i: usize| Some((*p.get(i)?, *p.get(i + 1)?));
    // c0 p0p1 + c1 p2p3 + ...
    let signed = |c: &[i64]| -> Option<Vec<Signed>> {
        let term = |(i, &c)| two(2 * i).map(|(a, b)| (c, a, b));
        if p.len() != 2 * c.len() { None } else { c.iter().enumerate().map(term).collect() }
    };
    let one = |r: Relation| Some(vec![vec![r]]);
    match fact.predicate.as_str() {
        "coll" if p.len() > 2 => {
            let forms = |&c: &&str| {
                let s = [(p[0], p[1]), (p[0], c), (p[1], c)];
                let equal = |(i, j): (usize, usize)| {
                    directions(&[(1, s[i].0, s[i].1), (-1, s[j].0, s[j].1)], 0)
                };
                [(0, 1), (0, 2), (1, 2)].into_iter().map(equal).collect()
            };
            p[2..].iter().map(forms).collect()
        }
        "para" => one(directions(&signed(&[1, -1])?, 0)?),
        "perp" => one(directions(&signed(&[1, -1])?, 90)?),
        "cong" => one(lengths(&signed(&[1, -1])?, (1, 1))?),
        "eqangle" => one(directions(&signed(&[-1, 1, 1, -1])?, 0)?),
        "eqratio" => one(lengths(&signed(&[1, -1, -1, 1])?, (1, 1))?),
        "cyclic" if p.len() > 3 => {
            let forms = |&d: &&str| {
                let (a, b, c) = (p[0], p[1], p[2]);
                let s = [((a, b), (c, d)), ((a, c), (b, d)), ((a, d), (b, c))];
                let equal = |(i, j): (usize, usize)| {
                    let ((x, y), (u, v)) = (s[i], s[j]);
                    directions(&[(1, x.0, x.1), (1, y.0, y.1), (-1, u.0, u.1), (-1, v.0, v.1)], 0)
                };
                [(0, 1), (0, 2), (1, 2)].into_iter().map(equal).collect()
            };
            p[3..].iter().map(forms).collect()
        }
        "midp" if p.len() == 3 => {
            let named = |predicate: &str, args: &[&str]| {
                let args = args.iter().map(|a| a.to_string()).collect();
                meaning(&Fact { predicate: predicate.into(), args, numbers: vec![] })
            };
            let mut out = named("coll", &p)?;
            out.extend(named("cong", &[p[0], p[1], p[0], p[2]])?);
            Some(out)
        }
        "rconst" => match fact.numbers[..] {
            [m, n] => one(lengths(&signed(&[1, -1])?, (m, n))?),
            _ => None,
        },
        "aconst" => match (&p[..], &fact.numbers[..]) {
            (&[a, b, c], &[degrees]) => one(directions(&[(1, b, c), (-1, b, a)], degrees)?),
            _ => None,
        },
        "simtri" | "contri" => {
            let &[a, b, c, d, e, f] = &p[..] else {
                return None;
            };
            let mut out = vec![];
            for ((x, y, z), (u, v, w)) in [((a, b, c), (d, e, f)), ((b, c, a), (e, f, d))] {
                let turned =
                    |s: i64| directions(&[(1, x, z), (-1, x, y), (-s, u, w), (s, u, v)], 0);
                out.push(vec![turned(1)?, turned(-1)?]);
            }
            out.push(vec![lengths(&[(1, a, b), (-1, b, c), (-1, d, e), (1, e, f)], (1, 1))?]);
            if fact.predicate == "contri" {
                out.push(vec![lengths(&[(1, a, b), (-1, d, e)], (1, 1))?]);
            }
            Some(out)
        }
        _ => None,
    }
}
