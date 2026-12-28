//! An independent checker for the engine's proofs.
//!
//! The checker shares no code with the engine. It does not know the engine's rules and does not read
//! their names. A proof is a list of claims, each a linear relation between directions, logarithms
//! of lengths, lengths or squared lengths, and it is accepted only if:
//!
//! 1. every hypothesis it uses is a fact of the problem, read again from the problem's text;
//! 2. every premise is an exact rational combination of earlier claims;
//! 3. every step is a theorem on its own: the points are moved at random, then corrected by Newton's
//!    method so that the premises of that one step hold again and nothing else is preserved, and the
//!    conclusion must still hold to 40 digits;
//! 4. the goal is an exact rational combination of the claims;
//! 5. on fresh random diagrams of the whole problem, every claim holds to 40 digits.
//!
//! Points 3 and 5 are randomised tests, not formal proofs, but a wrong step has to survive them by
//! accident. As in AlphaGeometry, a proof is about one configuration, because "equal or
//! supplementary" is decided by the picture. So the points move by a few percent of the figure, less
//! if the figure is close to a different configuration, and never by less than a millionth of it: a
//! false claim would then be off by about that much, or by its square, and not by 10^-40.

mod real;
pub mod relation;

use crate::json::Json;
use crate::language::{Fact, Problem};
use real::{Real, ZERO};
use relation::{Fraction, Key, Relation, System, statements};
use std::f64::consts::{PI, TAU};

const TOLERANCE: f64 = 1e-40;
/// Where the premises have a double root and Newton converges linearly.
const SLOW: f64 = 1e-18;
/// Gradients this close to a span add nothing.
const DEPENDENT: [f64; 2] = [1e-25, 1e-3];
const MOVES: [f64; 8] = [0.05, 0.02, 0.01, 0.004, 0.001, 0.0002, 0.00002, 0.000002];
/// Random diagrams that must agree where several families of solutions may cross.
const CROSSING: usize = 20;
const DIAGRAMS: usize = 2;

type Point = [Real; 2];
/// The points of a problem, by number.
type Diagram = Vec<Point>;

/// What was verified.
pub struct Report {
    pub hypotheses: usize,
    pub deductions: usize,
    pub diagrams: usize,
}

// ---------- measuring relations on a diagram ----------

/// A relation ready to be measured: its pairs of points by number, and the sum of its constants.
struct Form {
    system: System,
    terms: Vec<([usize; 2], Real)>,
    constant: Real,
}

impl Form {
    fn new(r: &Relation, names: &[String]) -> Result<Form, String> {
        let place = |n: &String| names.iter().position(|m| m == n);
        let mut f = Form { system: r.system, terms: vec![], constant: ZERO };
        for (key, c) in &r.terms {
            let c = Real::ratio(c.num, c.den);
            match key {
                Key::Pair(a, b) => {
                    let ends = place(a).zip(place(b)).filter(|(a, b)| a != b);
                    let (a, b) = ends.ok_or_else(|| format!("no segment {a}{b} in the diagram"))?;
                    f.terms.push(([a, b], c));
                }
                Key::Number(n) => {
                    let unit = match r.system {
                        System::Dir => real::pi() * Real::ratio(1, 180),
                        _ if *n > 1 => Real::from(*n as f64).ln(),
                        _ => return Err(format!("no logarithm of {n}")),
                    };
                    f.constant = f.constant + c * unit;
                }
            }
        }
        Ok(f)
    }

    /// The same relation about points that have moved to other places in the list.
    fn renumbered(&self, to: &[usize]) -> Form {
        let terms = self.terms.iter().map(|&([a, b], c)| ([to[a], to[b]], c)).collect();
        Form { system: self.system, terms, constant: self.constant }
    }

    /// How far a diagram is from satisfying the relation. `slope` gets two numbers for each of the
    /// points `first..`, the gradient; it can be empty. None if two points coincide.
    fn measure(&self, at: &[Point], first: usize, slope: &mut [Real]) -> Option<Real> {
        let mut value = self.constant;
        slope.fill(ZERO);
        for &([a, b], c) in &self.terms {
            let (x, y) = (at[b][0] - at[a][0], at[b][1] - at[a][1]);
            let square = x * x + y * y;
            if square.below(Real::from(1e-120)) {
                return None;
            }
            let more = !slope.is_empty();
            let inverse = |s: Real| if more { s.inverse() } else { ZERO };
            let (v, g) = match self.system {
                System::Dir => {
                    let s = inverse(square);
                    (Real::atan2(y, x), [-y * s, x * s])
                }
                System::Log => {
                    let s = inverse(square);
                    (square.ln().half(), [x * s, y * s])
                }
                System::Len => {
                    let (length, s) = square.sqrt();
                    (length, [x * s, y * s])
                }
                System::Sqr => (square, [x + x, y + y]),
            };
            value = value + c * v;
            for (point, sign) in [(a, -c), (b, c)] {
                if more && point >= first {
                    let row = &mut slope[2 * (point - first)..][..2];
                    row[0] = row[0] + sign * g[0];
                    row[1] = row[1] + sign * g[1];
                }
            }
        }
        if self.system == System::Dir {
            let turns = (value.to_f64() / PI).round();
            value = value - real::pi() * Real::from(turns);
        }
        Some(value)
    }

    /// The distance from being true; a large number if two points coincide.
    fn error(&self, at: &[Point]) -> Real {
        self.measure(at, 0, &mut []).map_or(Real::from(1e9), Real::abs)
    }
}

/// Whether a fact is true on a diagram, as far as double precision can tell.
pub fn holds(fact: &Fact, points: &[(String, [f64; 2])]) -> Result<bool, String> {
    let names: Vec<String> = points.iter().map(|p| p.0.clone()).collect();
    let at: Diagram = points.iter().map(|p| p.1.map(Real::from)).collect();
    for forms in statements(fact)? {
        let mut near = false;
        for form in &forms {
            near |= Form::new(form, &names)?.error(&at).to_f64() < 1e-7;
        }
        if !near {
            return Ok(false);
        }
    }
    Ok(true)
}

// ---------- Newton's method ----------

/// Rows of an orthonormal basis of the gradients, each with the value it should take.
struct Basis {
    width: usize,
    rows: Vec<Real>,
    targets: Vec<Real>,
}

fn dot(a: &[Real], b: &[Real]) -> Real {
    a.iter().zip(b).fold(ZERO, |s, (&x, &y)| s + x * y)
}

impl Basis {
    fn new(width: usize) -> Basis {
        Basis { width, rows: vec![], targets: vec![] }
    }

    /// Adds a gradient, unless it depends on the others (Gram-Schmidt).
    fn add(&mut self, row: &mut [Real], mut value: Real, dependent: f64) {
        let size = dot(row, row).sqrt().0;
        for (other, &target) in self.rows.chunks(self.width).zip(&self.targets) {
            let d = dot(row, other);
            row.iter_mut().zip(other).for_each(|(x, &o)| *x = *x - d * o);
            value = value - d * target;
        }
        let (length, inverse) = dot(row, row).sqrt();
        if (size * Real::from(dependent)).below(length) {
            self.rows.extend(row.iter().map(|&x| x * inverse));
            self.targets.push(value * inverse);
        }
    }

    /// The shortest step with the wanted values.
    fn step(&self) -> Vec<Real> {
        let mut out = vec![ZERO; self.width];
        for (row, &target) in self.rows.chunks(self.width).zip(&self.targets) {
            out.iter_mut().zip(row).for_each(|(s, &x)| *s = *s + x * target);
        }
        out
    }
}

/// Moves the points `first..first + many` as little as possible until all the relations hold
/// (Gauss-Newton). Returns the precision that can be expected of their consequences.
///
/// A relation that follows from the others has a dependent gradient, and dividing by what rounding
/// leaves of it throws the points far away. If that happens, the search starts again and passes over
/// gradients that are nearly dependent; at the end all the relations must hold in either case.
fn correct(at: &mut [Point], forms: &[&Form], first: usize, many: usize) -> Option<f64> {
    let start = at[first..first + many].to_vec();
    let width = 2 * many;
    let mut slopes = vec![ZERO; width * forms.len()];
    let mut values = vec![ZERO; forms.len()];
    'again: for dependent in DEPENDENT {
        at[first..first + many].copy_from_slice(&start);
        for round in 0..90 {
            let mut size = 0.0f64;
            for ((f, v), slope) in forms.iter().zip(&mut values).zip(slopes.chunks_mut(width)) {
                let Some(value) = f.measure(at, first, slope) else {
                    continue 'again;
                };
                *v = value;
                size = size.max(value.to_f64().abs());
            }
            if size < TOLERANCE / 1000.0 {
                return Some(if round < 15 { TOLERANCE } else { SLOW });
            }
            if size > 3.0 || round == 14 && size > 1e-6 {
                break;
            }
            let mut basis = Basis::new(width);
            for (&v, slope) in values.iter().zip(slopes.chunks_mut(width)) {
                basis.add(slope, v, dependent);
            }
            for (p, d) in at[first..].iter_mut().zip(basis.step().chunks(2)) {
                *p = [p[0] - d[0], p[1] - d[1]];
            }
        }
    }
    None
}

/// The number of independent gradients.
fn rank(forms: &[&Form], at: &[Point]) -> usize {
    let mut slope = vec![ZERO; 2 * at.len()];
    let mut basis = Basis::new(slope.len());
    for f in forms {
        if f.measure(at, 0, &mut slope).is_some() {
            basis.add(&mut slope, ZERO, 1e-10);
        }
    }
    basis.targets.len()
}

// ---------- chance ----------

struct Random(u64);

impl Random {
    /// Between 0 and 1.
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ z >> 31) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Moves every point at random, with a normal distribution.
    fn shake(&mut self, at: &[Point], size: f64) -> Diagram {
        let mut moved = |&[x, y]: &Point| {
            let r = size * (-2.0 * (1.0 - self.unit()).ln()).sqrt();
            let turn = TAU * self.unit();
            [x + Real::from(r * turn.cos()), y + Real::from(r * turn.sin())]
        };
        at.iter().map(&mut moved).collect()
    }
}

fn flat(at: &[Point]) -> Vec<[f64; 2]> {
    at.iter().map(|p| p.map(Real::to_f64)).collect()
}

/// Whether two points came much closer: a claim about them would then hold for no reason.
fn collapsed(before: &[Point], after: &[Point]) -> bool {
    let (p, q) = (flat(before), flat(after));
    let far = |p: &[[f64; 2]], i: usize, j: usize| (p[i][0] - p[j][0]).hypot(p[i][1] - p[j][1]);
    (0..p.len()).any(|i| {
        (0..i).any(|j| {
            let was = far(&p, i, j);
            was > 1e-12 && far(&q, i, j) < was / 3.0
        })
    })
}

/// Left turn, right turn or straight, for every triple of points.
fn orientations(at: &[Point]) -> Vec<i8> {
    let p = flat(at);
    let mut out = vec![];
    for (i, a) in p.iter().enumerate() {
        for (j, b) in p.iter().enumerate().skip(i + 1) {
            for c in &p[j + 1..] {
                let u = (b[0] - a[0]) * (c[1] - a[1]);
                let v = (b[1] - a[1]) * (c[0] - a[0]);
                let straight = (u - v).abs() <= 1e-9 * (u.abs() + v.abs());
                out.push(if straight { 0 } else if u > v { 1 } else { -1 });
            }
        }
    }
    out
}

// ---------- the checker ----------

/// Verifies a proof. A proof carries the problem it solves. Pass the original `statement` to make
/// sure that it is the same problem, with nothing added but auxiliary points.
pub fn check(proof: &Json, statement: Option<&str>, seed: u64) -> Result<Report, String> {
    let text = proof.get("problem").and_then(Json::str).ok_or("the proof has no problem")?;
    let problem = Problem::parse(text)?;
    if let Some(statement) = statement {
        let asked = Problem::parse(statement)?;
        if !problem.clauses.starts_with(&asked.clauses) {
            return Err("the proof is about another figure".into());
        }
        if problem.goal != asked.goal {
            return Err("the proof is about another goal".into());
        }
    }
    Checker::new(proof, &problem, seed)?.run(proof, &problem)
}

struct Checker {
    names: Vec<String>,
    base: Diagram,
    rng: Random,
    /// what has been proved, with the same ready to be measured
    claims: Vec<Relation>,
    forms: Vec<Form>,
}

/// The points of a clause and the relations that place them.
struct Placed {
    points: std::ops::Range<usize>,
    forms: Vec<Form>,
}

impl Checker {
    fn new(proof: &Json, problem: &Problem, seed: u64) -> Result<Checker, String> {
        let points = proof.get("points").ok_or("the proof has no diagram")?;
        let mut base = vec![];
        for name in &problem.points {
            let at = points.get(name).map(Json::list).unwrap_or(&[]);
            match (at.first().and_then(Json::number), at.get(1).and_then(Json::number)) {
                (Some(x), Some(y)) => base.push([x, y].map(Real::from)),
                _ => return Err(format!("the diagram has no point {name}")),
            }
        }
        let names = problem.points.clone();
        Ok(Checker { names, base, rng: Random(seed), claims: vec![], forms: vec![] })
    }

    fn run(mut self, proof: &Json, problem: &Problem) -> Result<Report, String> {
        let goal = problem.goal.as_ref().ok_or("nothing to prove")?;
        let mut report = Report { hypotheses: 0, deductions: 0, diagrams: 0 };
        let mut given = vec![];
        for fact in problem.facts() {
            given.extend(statements(&fact)?.into_iter().flatten());
        }
        let list = |j: &Json, key: &str| j.get(key).ok_or(format!("the proof has no {key}")).map(|_| ());
        list(proof, "steps")?;
        list(proof, "goal")?;
        for (number, step) in proof.get("steps").map_or(&[][..], Json::list).iter().enumerate() {
            let claim = step.get("claim").and_then(Relation::from_json);
            let claim = claim.ok_or(format!("step {number} makes no claim"))?;
            let form = Form::new(&claim, &self.names)?;
            if step.get("rule").and_then(Json::str) == Some("given") {
                if !given.iter().any(|r| claim.same_as(r)) {
                    return Err(format!("step {number} is not a hypothesis of the problem"));
                }
                report.hypotheses += 1;
            } else {
                let mut premises = vec![];
                for premise in step.get("premises").map_or(&[][..], Json::list) {
                    let premise = self.combination(premise, &format!("step {number}"))?;
                    premises.push(Form::new(&premise, &self.names)?);
                }
                if !self.follows(&premises, &form) {
                    return Err(format!("step {number} does not follow from its premises"));
                }
                report.deductions += 1;
            }
            self.claims.push(claim);
            self.forms.push(form);
        }
        let mut proved = vec![];
        for part in proof.get("goal").map_or(&[][..], Json::list) {
            let part = self.combination(part, "the goal")?;
            self.forms.push(Form::new(&part, &self.names)?);
            proved.push(part);
        }
        for forms in statements(goal)? {
            if !forms.iter().any(|f| proved.iter().any(|r| r.same_as(f))) {
                return Err(format!("the proof does not end with {goal}"));
            }
        }
        let clauses = self.clauses(problem)?;
        self.refine(&clauses)?;
        for _ in 0..DIAGRAMS {
            self.elsewhere(&clauses)?;
            report.diagrams += 1;
        }
        Ok(report)
    }

    /// Reads a claim that is said to be a linear combination of earlier ones.
    fn combination(&self, part: &Json, place: &str) -> Result<Relation, String> {
        let target = part.get("claim").and_then(Relation::from_json);
        let target = target.ok_or(format!("{place}: a premise makes no claim"))?;
        let mut total = vec![];
        for origin in part.get("from").map_or(&[][..], Json::list) {
            let numbers: Option<Vec<i64>> = origin.list().iter().map(Json::int).collect();
            let Some(&[index, num, den]) = numbers.as_deref() else {
                return Err(format!("{place}: a combination cannot be read"));
            };
            let claim = usize::try_from(index).ok().and_then(|i| self.claims.get(i));
            let claim = claim.ok_or(format!("{place} uses claim {index} before it is proved"))?;
            if claim.system != target.system {
                return Err(format!("{place} mixes systems"));
            }
            let factor = Fraction::new(num as i128, den as i128).ok_or(format!("{place}: x/0"))?;
            for (key, c) in &claim.terms {
                let c = c.times(factor).ok_or(format!("{place}: numbers too large"))?;
                total.push((key.clone(), c));
            }
        }
        if Relation::of(target.system, total).as_ref() != Some(&target) {
            return Err(format!("{place}: the linear combination does not give the premise"));
        }
        Ok(target)
    }

    /// Tests that the premises alone imply the conclusion near the diagram.
    ///
    /// Where the premises have constant rank, the diagrams that satisfy them form one smooth family,
    /// and a random member decides. If the rank at the given diagram is lower than next to it,
    /// several families may cross there: two angles with equal sines are equal in one and
    /// supplementary in the other, and at 90 degrees they meet. Then many random diagrams in a row
    /// have to agree.
    fn follows(&mut self, premises: &[Form], claim: &Form) -> bool {
        // only the points that the step is about
        let mut to = vec![usize::MAX; self.names.len()];
        let mut start = vec![];
        for &([a, b], _) in premises.iter().chain([claim]).flat_map(|f| &f.terms) {
            for p in [a, b] {
                if to[p] == usize::MAX {
                    to[p] = start.len();
                    start.push(self.base[p]);
                }
            }
        }
        let claim = claim.renumbered(&to);
        let premises: Vec<Form> = premises.iter().map(|f| f.renumbered(&to)).collect();
        let premises: Vec<&Form> = premises.iter().collect();
        let mut trials = 0;
        let mut rank_here = None;
        for size in MOVES {
            // a large move can lead to another configuration, where the claim may fail
            let (mut agreed, mut wanted) = (0, 2);
            for _ in 0..3 * CROSSING {
                trials += 1;
                let mut at = self.rng.shake(&start, size);
                let many = at.len();
                let precision = correct(&mut at, &premises, 0, many);
                let Some(precision) = precision.filter(|_| !collapsed(&start, &at)) else {
                    if trials % 3 == 0 && agreed == 0 {
                        break;
                    }
                    continue;
                };
                if claim.error(&at).to_f64() >= precision {
                    break;
                }
                agreed += 1;
                if agreed == 1 {
                    let here = *rank_here.get_or_insert_with(|| rank(&premises, &start));
                    if precision == SLOW || here < rank(&premises, &at) {
                        wanted = CROSSING;
                    }
                }
                if agreed == wanted {
                    return true;
                }
            }
        }
        false
    }

    // ---------- the whole diagram ----------

    /// Of two mirror forms of a hypothesis, each clause keeps the one this diagram satisfies.
    fn clauses(&self, problem: &Problem) -> Result<Vec<Placed>, String> {
        let mut out: Vec<Placed> = vec![];
        for clause in &problem.clauses {
            let first = out.last().map_or(0, |c| c.points.end);
            let mut kept = vec![];
            for forms in clause.facts().iter().map(statements).collect::<Result<Vec<_>, _>>()? {
                for either in forms {
                    let forms: Vec<Form> =
                        either.iter().map(|r| Form::new(r, &self.names)).collect::<Result<_, _>>()?;
                    let error = |f: &Form| f.error(&self.base).to_f64();
                    kept.extend(forms.into_iter().min_by(|a, b| error(a).total_cmp(&error(b))));
                }
            }
            out.push(Placed { points: first..first + clause.points.len(), forms: kept });
        }
        Ok(out)
    }

    /// Constructs the diagram clause by clause; only the new points of a clause move.
    fn draw(mut at: Diagram, clauses: &[Placed]) -> Option<(Diagram, f64)> {
        let mut precision = TOLERANCE;
        for c in clauses {
            let forms: Vec<&Form> = c.forms.iter().collect();
            precision =
                correct(&mut at, &forms, c.points.start, c.points.len())?.max(precision);
        }
        Some((at, precision))
    }

    /// The same diagram to full precision.
    fn refine(&mut self, clauses: &[Placed]) -> Result<(), String> {
        let near = |a: &Point, b: &Point| (0..2).all(|i| (a[i] - b[i]).to_f64().abs() <= 1e-5);
        match Checker::draw(self.base.clone(), clauses) {
            Some((at, _)) if at.iter().zip(&self.base).all(|(a, b)| near(a, b)) => {
                self.base = at;
                Ok(())
            }
            _ => Err("the diagram does not satisfy the hypotheses".into()),
        }
    }

    /// Finds another diagram of the problem on which every claim holds.
    fn elsewhere(&mut self, clauses: &[Placed]) -> Result<(), String> {
        let shape = orientations(&self.base);
        let mut failed = "no other diagram was found".to_string();
        for size in MOVES {
            for _ in 0..3 {
                let guess = self.rng.shake(&self.base, size);
                let Some((at, precision)) = Checker::draw(guess, clauses) else {
                    continue;
                };
                if orientations(&at) != shape || collapsed(&self.base, &at) {
                    continue;
                }
                match self.forms.iter().position(|f| f.error(&at).to_f64() >= precision) {
                    None => return Ok(()),
                    Some(i) => failed = format!("claim {i} fails"),
                }
            }
        }
        Err(format!("on fresh diagrams of the problem, {failed}"))
    }
}
