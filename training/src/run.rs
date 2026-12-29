use crate::{data::{self, Label, State, Unit, LENGTH, MENU, SKIP, SLOTS}, model::{loss, Ranker, Shape}};
use burn::{module::{Module, ModuleMapper, ModuleVisitor, Param}, optim::{AdamWConfig, GradientsParams}, grad_clipping::GradientClippingConfig, prelude::*};
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use std::{collections::HashMap, path::{Path, PathBuf}, time::Instant};

const BUDGETS: [usize; 5] = [1, 2, 4, 8, MENU.len()];
const CLOSE: f32 = 2.0;
const TAIL: usize = 3;
const HIDE: f64 = 0.08;
const RENAME: f64 = 0.5;
const NAMES: [&str; 40] = ["a", "b", "c", "d", "e", "f", "g", "k", "l", "m", "n", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "h", "h₀", "h₁", "h₂", "h₃", "h₄", "hx", "hy", "hn", "ha", "hb", "α", "β", "x₁", "x₂", "y₁", "A", "S"];
const LAST: f32 = 1e6;

pub struct Plan { pub epochs: usize, pub batch: usize, pub rate: f64, pub seed: u64, pub out: PathBuf }
pub struct Sets { pub train: Vec<State>, pub check: Vec<State>, pub held: Vec<(String, Vec<State>)>, pub apart: Vec<(String, Vec<State>)> }
#[derive(Clone, Debug, Default)] pub struct Mark { pub saved: [f64; BUDGETS.len()], pub checks: usize, pub exist: f64, pub right: f64, pub delay: f64 }

impl Sets {
    pub fn load(dir: &Path, label: Label, unit: Unit, limit: usize, pools: &str) -> Result<Sets, String> {
        let named = |l: &[&str]| l.iter().map(|n| Ok((n.to_string(), data::load(dir, n)?))).collect::<Result<Vec<(String, Vec<data::Site>)>, String>>();
        let held = named(&["cm_minif2f", "cm_putnam_verified", "cm_axiom"])?;
        let apart = named(&["mathlib_heldout_sub3000"])?;
        let mut check = data::load(dir, "goedel_val")?;
        let mut train = vec![];
        for n in pools.split(',').filter(|n| !n.is_empty()) {
            let l = data::load(dir, n)?;
            let (keep, aside) = if n.starts_with("mathlib") { data::split(l, 20) } else { (l, vec![]) };
            println!("{n}: {} for training, {} for validation", keep.len(), aside.len());
            train.extend(keep);
            check.extend(aside);
        }
        let mut seen: Vec<&[data::Site]> = held.iter().chain(&apart).map(|h| &h.1[..]).collect();
        seen.push(&check);
        let train = data::apart(train, &seen);
        let turn = |l: &[data::Site]| l.iter().step_by(if limit == 0 { 1 } else { l.len().div_ceil(limit).max(1) }).map(|s| s.state(label, unit)).filter(|s| s.run.contains(&true)).collect::<Vec<_>>();
        let each = |l: &[(String, Vec<data::Site>)]| l.iter().map(|(n, l)| (n.clone(), turn(l))).collect::<Vec<_>>();
        let s = Sets { train: turn(&train), check: turn(&check), held: each(&held), apart: each(&apart) };
        println!("train {}, validation {}, held out {}, held out from Mathlib {}", s.train.len(), s.check.len(), s.held.iter().map(|h| h.1.len()).sum::<usize>(), s.apart.iter().map(|h| h.1.len()).sum::<usize>());
        if s.train.is_empty() || s.check.is_empty() { return Err("the pools are empty".into()) }
        Ok(s)
    }
    fn all(&self) -> Vec<State> { self.held.iter().flat_map(|h| h.1.clone()).collect() }
}

impl State {
    fn wish(&self) -> [f32; SLOTS] {
        let (best, mut out) = (self.best(), [0.0; SLOTS]);
        if best == 0 { out[SKIP] = 1.0; return out }
        for (o, g) in out.iter_mut().zip(self.gain) { if g > 0 { *o = (-((best - g) as f32) / CLOSE).exp() } }
        let sum: f32 = out.iter().sum();
        out.map(|x| x / sum)
    }
}
fn varied(s: &State, rng: &mut StdRng) -> State {
    let mut s = s.clone();
    if rng.random_bool(RENAME) {
        let mut free: Vec<i32> = NAMES.iter().map(|n| data::hash(n)).collect();
        free.shuffle(rng);
        let mut given: HashMap<i32, i32> = HashMap::new();
        for (w, _) in s.words.iter_mut().zip(&s.names).filter(|x| *x.1) { *w = *given.entry(*w).or_insert_with(|| free.pop().unwrap_or(data::HIDDEN)) }
    }
    for w in s.words.iter_mut().filter(|w| **w != 0) { if rng.random_bool(HIDE) { *w = data::HIDDEN } }
    s
}
fn inputs(l: &[&State], device: &Device) -> (Tensor<2, Int>, Tensor<2, Int>) {
    let t = |f: &dyn Fn(&State) -> &Vec<i32>| Tensor::<2, Int>::from_data(TensorData::new(l.iter().flat_map(|s| f(s).clone()).collect::<Vec<i32>>(), [l.len(), LENGTH]), device);
    (t(&|s| &s.words), t(&|s| &s.parts))
}
fn labels(l: &[&State], device: &Device) -> (Tensor<2>, Tensor<2>, Tensor<2>) {
    let (mut run, mut gain, mut want) = (vec![0f32; l.len() * SLOTS], vec![0f32; l.len() * SLOTS], vec![0f32; l.len() * SLOTS]);
    for (k, s) in l.iter().enumerate() {
        let best = s.best();
        for i in 0..MENU.len() { run[k * SLOTS + i] = s.run[i] as u8 as f32; if best > 0 { gain[k * SLOTS + i] = s.gain[i] as f32 / best as f32 } }
        run[k * SLOTS + SKIP] = 1.0;
        let wish = s.wish();
        want[k * SLOTS..(k + 1) * SLOTS].copy_from_slice(&wish);
        if best == 0 { gain[k * SLOTS + SKIP] = 1.0 }
    }
    let t = |v: Vec<f32>| Tensor::<2>::from_data(TensorData::new(v, [l.len(), SLOTS]), device);
    (t(run), t(gain), t(want))
}

pub fn scores(m: &Ranker, l: &[State], batch: usize, device: &Device) -> Vec<Vec<f32>> {
    let mut out = vec![];
    for c in l.chunks(batch) {
        let (w, p) = inputs(&c.iter().collect::<Vec<_>>(), device);
        let v: Vec<f32> = m.forward(w, p).into_data().convert::<f32>().try_to_vec().unwrap();
        out.extend(v.chunks(SLOTS).map(<[f32]>::to_vec));
    }
    out
}
pub fn measure(l: &[State], score: &[Vec<f32>]) -> Mark {
    let (mut m, mut most, mut open) = (Mark::default(), 0, 0);
    let mut rank = vec![];
    for (s, v) in l.iter().zip(score) {
        let mut order: Vec<usize> = (0..MENU.len()).filter(|&i| s.run[i]).collect();
        order.sort_by(|&a, &b| (a == SKIP - 1).cmp(&(b == SKIP - 1)).then(v[b].total_cmp(&v[a])).then(a.cmp(&b)));
        most += s.best();
        open += (s.best() > 0) as usize;
        if s.best() > 0 && order.first().is_some_and(|&i| s.gain[i] == s.best()) { m.right += 1.0 }
        let hit = order.iter().position(|&i| s.gain[i] > 0);
        m.checks += hit.map_or(order.len(), |h| h + 1);
        for (k, b) in BUDGETS.iter().enumerate() { if let Some(h) = hit.filter(|h| h < b) { m.saved[k] += s.gain[order[h]] as f64 } }
        rank.push((order.first().map_or(-LAST, |&i| v[i]) - v[SKIP], s.best() > 0));
    }
    for x in &mut m.saved { *x *= 100.0 / most.max(1) as f64 }
    m.right *= 100.0 / open.max(1) as f64;
    m.exist = area(rank);
    m
}
fn area(mut l: Vec<(f32, bool)>) -> f64 {
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    let yes = l.iter().filter(|x| x.1).count() as f64;
    let no = l.len() as f64 - yes;
    if yes * no == 0.0 { return 0.5 }
    let (mut sum, mut i) = (0.0, 0);
    while i < l.len() {
        let j = i + l[i..].iter().take_while(|x| x.0 == l[i].0).count();
        sum += l[i..j].iter().filter(|x| x.1).count() as f64 * (i + j + 1) as f64 / 2.0;
        i = j;
    }
    (sum - yes * (yes + 1.0) / 2.0) / (yes * no)
}
fn menu(l: &[State]) -> Vec<Vec<f32>> { vec![(0..SLOTS).map(|i| if i == SKIP { 0.0 } else { -(i as f32) }).collect(); l.len()] }
fn habit(train: &[State], l: &[State]) -> Vec<Vec<f32>> {
    let mut v: Vec<f32> = (0..MENU.len()).map(|i| train.iter().filter(|s| s.best() > 0 && s.gain[i] == s.best()).count() as f32 / train.iter().filter(|s| s.run[i]).count().max(1) as f32).collect();
    v.push(0.0);
    vec![v; l.len()]
}

struct Weights { l: Vec<Vec<f32>>, at: usize }
impl Weights {
    fn of(m: &Ranker) -> Self { let mut w = Weights { l: vec![], at: 0 }; m.visit(&mut w); w }
    fn mean(l: &[Weights]) -> Weights { Weights { l: (0..l[0].l.len()).map(|p| (0..l[0].l[p].len()).map(|i| l.iter().map(|w| w.l[p][i]).sum::<f32>() / l.len() as f32).collect()).collect(), at: 0 } }
}
impl ModuleVisitor for Weights { fn visit_float<const D: usize>(&mut self, p: &Param<Tensor<D>>) { self.l.push(p.val().into_data().convert::<f32>().try_to_vec().unwrap()) } }
impl ModuleMapper for Weights {
    fn map_float<const D: usize>(&mut self, p: Param<Tensor<D>>) -> Param<Tensor<D>> {
        let v = std::mem::take(&mut self.l[self.at]);
        self.at += 1;
        p.map(|t| Tensor::from_data(TensorData::new(v, t.dims()), &t.device()))
    }
}
pub fn train(sets: &Sets, shape: Shape, plan: &Plan) -> Result<Mark, String> {
    let plain = Device::default();
    let device = plain.clone().autodiff();
    device.seed(plan.seed);
    let mut m = shape.init(&device);
    println!("\n{:?} · {:?} · {} parameters", shape.reader, shape.goal, m.num_params());
    let mut optim = AdamWConfig::new().with_weight_decay(0.02).with_grad_clipping(Some(GradientClippingConfig::Norm(1.0))).init();
    let mut rng = StdRng::seed_from_u64(plan.seed);
    let (yes, none): (Vec<&State>, Vec<&State>) = sets.train.iter().partition(|s| s.best() > 0);
    let few = yes.len().max(1).min(none.len());
    let total = (plan.epochs * (yes.len() + few).div_ceil(plan.batch)).max(1);
    let (mut step, mut top, mut best, mut tail) = (0usize, f64::MIN, None, vec![]);
    let mut last = None;
    for epoch in 1..=plan.epochs {
        let mut none = none.clone();
        none.shuffle(&mut rng);
        let mut l: Vec<&State> = yes.iter().chain(&none[..few]).copied().collect();
        l.shuffle(&mut rng);
        let (start, mut sum, mut n) = (Instant::now(), 0.0, 0);
        for c in l.chunks(plan.batch) {
            let warm = (total / 20).max(1);
            let rate = plan.rate * if step < warm { (step + 1) as f64 / warm as f64 } else { 0.02 + 0.98 * 0.5 * (1.0 + (std::f64::consts::PI * (step - warm) as f64 / (total - warm).max(1) as f64).cos()) };
            let mixed: Vec<State> = c.iter().map(|s| varied(s, &mut rng)).collect();
            let ((w, p), (run, gain, want)) = (inputs(&mixed.iter().collect::<Vec<_>>(), &device), labels(c, &device));
            let e = loss(shape.goal, m.forward(w, p), run, gain, want);
            if n == 0 || step % 20 == 0 { sum += e.clone().into_scalar::<f32>() as f64; n += 1 }
            let g = GradientsParams::from_grads(e.backward(), &m);
            m = optim.step(rate, m, g);
            step += 1;
        }
        let v = m.valid();
        let k = measure(&sets.check, &scores(&v, &sets.check, plan.batch, &plain));
        println!("epoch {epoch}: loss {:.4}, validation {:.1}% with one check, {:.1}% with four, first is best {:.1}%, {:.0} s", sum / n.max(1) as f64, k.saved[0], k.saved[2], k.right, start.elapsed().as_secs_f64());
        if !sum.is_finite() { return Err("the loss is not a number; try a smaller --rate".into()) }
        if k.saved[0] + k.right > top { top = k.saved[0] + k.right; best = Some(v.clone()) }
        if epoch + TAIL > plan.epochs { tail.push(Weights::of(&v)) }
        if epoch == plan.epochs { last = Some(v) }
    }
    let (best, last) = (best.ok_or("nothing was learned")?, last.ok_or("nothing was learned")?);
    let mean = last.clone().map(&mut Weights::mean(&tail));
    std::fs::create_dir_all(&plan.out).map_err(|e| e.to_string())?;
    let mut rows = vec![];
    for (kind, m) in [("best", best), ("last", last), ("mean", mean)] {
        let file = plan.out.join(format!("{:?}-{:?}-{}-{}-{kind}", shape.reader, shape.goal, shape.width, plan.seed).to_lowercase());
        m.clone().save_file(&file).map_err(|e| e.to_string())?;
        std::fs::write(file.with_extension("json"), serde_json::to_string_pretty(&shape).unwrap()).map_err(|e| e.to_string())?;
        println!("saved {}", file.display());
        rows.push((format!("{:?} · {:?} · {kind}", shape.reader, shape.goal), judge(&m, sets, plan.batch, &plain)));
    }
    println!("{}", table(sets, &rows));
    Ok(rows.pop().unwrap().1)
}
fn judge(m: &Ranker, sets: &Sets, batch: usize, device: &Device) -> Mark {
    let all = sets.all();
    for (n, l) in sets.held.iter().chain(&sets.apart) { let k = measure(l, &scores(m, l, batch, device)); let h = measure(l, &habit(&sets.train, l)); println!("{n}: {:.1}% with one check, {:.1}% with four, first is best {:.1}%; habit {:.1}%, {:.1}%, {:.1}%", k.saved[0], k.saved[2], k.right, h.saved[0], h.saved[2], h.right) }
    let mut k = measure(&all, &scores(m, &all, batch, device));
    let some = &all[..all.len().min(50)];
    let start = Instant::now();
    scores(m, some, 1, device);
    k.delay = 1000.0 * start.elapsed().as_secs_f64() / some.len().max(1) as f64;
    k
}
pub fn table(sets: &Sets, rows: &[(String, Mark)]) -> String {
    let all = sets.all();
    let mut l = vec![("menu order".to_string(), measure(&all, &menu(&all))), ("habit of the training set".into(), measure(&all, &habit(&sets.train, &all)))];
    l.extend(rows.iter().cloned());
    let mut s = String::from("share of the possible savings, held-out states  |  1 check |  2     |  4     |  8     | checks | finds a use | first is best | ms per state\n");
    for (n, m) in &l { s += &format!("{n:<48} | {:6.1}% | {:5.1}% | {:5.1}% | {:5.1}% | {:6} | {:11.2} | {:12.1}% | {:.1}\n", m.saved[0], m.saved[1], m.saved[2], m.saved[3], m.checks, m.exist, m.right, m.delay) }
    s + "published with the same data and one check: menu order 7.7%, frozen 7B model 63.5%, trained 7B model 81.1%"
}
pub fn order(file: &Path, pool: &Path, unit: Unit) -> Result<(), String> {
    let s = std::fs::read_to_string(file.with_extension("json")).map_err(|e| e.to_string())?;
    let shape: Shape = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let device = Device::default();
    let m = shape.init(&device).try_load_file(file).map_err(|e| format!("{e:?}"))?;
    let l: Vec<State> = data::read(pool)?.iter().map(|s| s.state(Label::Acceptable, unit)).collect();
    for (s, v) in l.iter().zip(scores(&m, &l, 128, &device)) {
        let mut order: Vec<usize> = (0..MENU.len()).filter(|&i| s.run[i]).collect();
        order.sort_by(|&a, &b| (a == SKIP - 1).cmp(&(b == SKIP - 1)).then(v[b].total_cmp(&v[a])));
        println!("{}", serde_json::json!({ "order": order.iter().map(|&i| MENU[i]).collect::<Vec<_>>(), "gain": order.iter().map(|&i| s.gain[i]).collect::<Vec<_>>() }));
    }
    Ok(())
}
pub fn test(sets: &Sets, file: &Path) -> Result<(), String> {
    let s = std::fs::read_to_string(file.with_extension("json")).map_err(|e| e.to_string())?;
    let shape: Shape = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let device = Device::default();
    let m = shape.init(&device).try_load_file(file).map_err(|e| format!("{e:?}"))?;
    println!("{}", table(sets, &[(format!("{:?} · {:?}", shape.reader, shape.goal), judge(&m, sets, 128, &device))]));
    Ok(())
}

#[cfg(test)]
mod tests { use super::*; use crate::{data::{Candidate, Site}, model::{Goal, Reader}};
    fn site(i: usize) -> Site {
        let kind = i % 5;
        let goal = match kind { 0 => format!("x{i} y : ℝ\n⊢ x{i} * (y + {i}) = x{i} * y + {i} * x{i}"), 1 => format!("n m{i} : ℕ\nh : n < m{i}\n⊢ n + 1 ≤ m{i}"), 2 => format!("x{i} : ℝ\nh : 0 < x{i}\n⊢ 0 < x{i} ^ 2 + {i}"), 3 => format!("a{i} : ℤ\n⊢ (a{i} : ℝ) = ((a{i} : ℤ) : ℝ)"), _ => format!("p{i} q : Prop\n⊢ p{i} ∧ q") };
        let good: &[&str] = match kind { 0 => &["ring"], 1 => &["linarith", "omega"], 2 => &["positivity"], 3 => &["norm_cast"], _ => &[] };
        let candidates = MENU.iter().map(|m| { let ok = good.contains(m); Candidate { menu_name: m.to_string(), final_tac: m.to_string(), outcome: if ok { "chosen" } else { "failed" }.into(), valid: ok, skipped: *m == "simp?" } }).collect();
        Site { file: String::new(), goal_state: Some(goal), goal_pretty: None, original: "simp only [mul_add, add_comm]\n  exact foo bar".into(), candidates }
    }
    fn sets(n: usize) -> Sets { let l = |a: usize, b: usize| (a..b).map(|i| site(i).state(Label::Acceptable, Unit::Token)).collect::<Vec<_>>(); Sets { train: l(0, n), check: l(n, n + 40), held: vec![("made up".into(), l(n + 40, n + 100))], apart: vec![] } }
    #[test] fn drops_remarks_only() { assert_eq!(data::bare("by\n/- a /- b -/ c -/ ring -- d\nx - y -/ z").split_whitespace().collect::<Vec<_>>(), ["by", "ring", "x", "-", "y", "-/", "z"]) }
    #[test] fn wishes_for_the_shortest() {
        let mut s = site(1).state(Label::Acceptable, Unit::Token);
        s.gain = [0; MENU.len()];
        assert_eq!(s.wish()[SKIP], 1.0);
        (s.gain[0], s.gain[1], s.gain[2]) = (100, 100, 96);
        let w = s.wish();
        assert!(w[0] == w[1] && w[2] > 0.0 && w[2] < 0.2 * w[0] && w[3] == 0.0 && w[SKIP] == 0.0 && (w.iter().sum::<f32>() - 1.0).abs() < 1e-5, "{w:?}");
    }
    #[test] fn renames_every_use_alike() {
        let (words, _, names) = data::encode("n h₀ : ℕ\n⊢ n + 12 = Nat.succ_le n", "simp");
        assert_eq!(names.iter().filter(|x| **x).count(), 4);
        assert!(words.contains(&data::hash("_le")) && words.contains(&data::hash("2")));
        let mut s = site(0).state(Label::Acceptable, Unit::Token);
        (s.words, s.names) = (words.clone(), names);
        let mut rng = StdRng::seed_from_u64(3);
        let l: Vec<State> = (0..200).map(|_| varied(&s, &mut rng)).collect();
        let at: Vec<usize> = (0..LENGTH).filter(|&i| words[i] == data::hash("n")).collect();
        assert_eq!(at.len(), 3);
        assert!(l.iter().all(|v| { let u: Vec<i32> = at.iter().map(|&i| v.words[i]).filter(|w| *w != data::HIDDEN).collect(); u.windows(2).all(|w| w[0] == w[1]) }));
        assert!(l.iter().any(|v| !at.iter().any(|&i| v.words[i] == words[i])) && l.iter().all(|v| v.words.iter().zip(&words).all(|(a, b)| (*a == 0) == (*b == 0))));
    }
    #[test] fn averages_the_weights() {
        let device = Device::default();
        let shape = Shape { reader: Reader::Liquid, goal: Goal::Energy, width: 8 };
        let (a, b) = (shape.init(&device), shape.init(&device));
        let (x, y) = (Weights::of(&a), Weights::of(&b));
        let want: Vec<Vec<f32>> = x.l.iter().zip(&y.l).map(|(p, q)| p.iter().zip(q).map(|(p, q)| (p + q) / 2.0).collect()).collect();
        assert!(x.l != y.l && x.l.iter().map(Vec::len).sum::<usize>() == a.num_params());
        assert_eq!(Weights::of(&a.map(&mut Weights::mean(&[x, y]))).l, want);
    }
    #[test] fn measures_the_search() {
        let l = sets(20).train;
        let m = measure(&l, &menu(&l));
        assert!((m.saved[0], m.saved[1]) == (0.0, 25.0) && (m.saved[4] - 100.0).abs() < 1e-9 && (m.exist - 0.5).abs() < 1e-9, "{m:?}");
        let v: Vec<Vec<f32>> = l.iter().map(|s| (0..SLOTS).map(|i| if i == SKIP { 0.5 } else { (s.gain[i] > 0) as u8 as f32 }).collect()).collect();
        let m = measure(&l, &v);
        assert!((m.saved[0] - 100.0).abs() < 1e-9 && m.exist == 1.0 && m.checks == 16 + 4 * 14 && m.right == 100.0, "{m:?}");
    }
    fn learns_saves_and_loads(reader: Reader, goal: Goal) {
        let s = sets(400);
        let shape = Shape { reader, goal, width: 32 };
        let name = format!("{reader:?}-{goal:?}-32-1-mean").to_lowercase();
        let out = std::env::temp_dir().join(format!("ranker{}-{name}", std::process::id()));
        let m = train(&s, shape, &Plan { epochs: 6, batch: 32, rate: 0.004, seed: 1, out: out.clone() }).unwrap();
        assert!(m.saved[0] > 90.0, "{shape:?} {m:?}");
        test(&s, &out.join(name)).unwrap();
        std::fs::remove_dir_all(out).unwrap();
    }
    #[test] fn liquid_energy_learns() { learns_saves_and_loads(Reader::Liquid, Goal::Energy) }
    #[test] fn liquid_direct_learns() { learns_saves_and_loads(Reader::Liquid, Goal::Direct) }
    #[test] fn transformer_energy_learns() { learns_saves_and_loads(Reader::Transformer, Goal::Energy) }
    #[test] fn transformer_direct_learns() { learns_saves_and_loads(Reader::Transformer, Goal::Direct) }
}
