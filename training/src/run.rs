use crate::{data::{self, Label, State, LENGTH, MENU, SKIP, SLOTS}, model::{loss, Goal, Ranker, Shape}};
use burn::{module::Module, optim::{AdamWConfig, GradientsParams}, grad_clipping::GradientClippingConfig, prelude::*};
use rand::{rngs::StdRng, seq::SliceRandom, SeedableRng};
use std::{path::{Path, PathBuf}, time::Instant};

const BUDGETS: [usize; 5] = [1, 2, 4, 8, MENU.len()];
const LAST: f32 = 1e6;

pub struct Plan { pub epochs: usize, pub batch: usize, pub rate: f64, pub seed: u64, pub out: PathBuf }
pub struct Sets { pub train: Vec<State>, pub check: Vec<State>, pub held: Vec<(String, Vec<State>)> }
#[derive(Clone, Debug, Default)] pub struct Mark { pub saved: [f64; BUDGETS.len()], pub checks: usize, pub exist: f64, pub delay: f64 }

impl Sets {
    pub fn load(dir: &Path, label: Label, limit: usize) -> Result<Sets, String> {
        let held: Vec<(String, Vec<data::Site>)> = ["cm_minif2f", "cm_putnam_verified", "cm_axiom"].iter().map(|n| Ok((n.to_string(), data::load(dir, n)?))).collect::<Result<_, String>>()?;
        let check = data::load(dir, "goedel_val")?;
        let mut seen: Vec<&[data::Site]> = held.iter().map(|h| &h.1[..]).collect();
        seen.push(&check);
        let train = data::apart(data::load(dir, "goedel_train")?, &seen);
        let turn = |l: &[data::Site]| l.iter().take(if limit == 0 { usize::MAX } else { limit }).map(|s| s.state(label)).filter(|s| s.run.contains(&true)).collect::<Vec<_>>();
        let s = Sets { train: turn(&train), check: turn(&check), held: held.iter().map(|(n, l)| (n.clone(), turn(l))).collect() };
        println!("train {}, validation {}, held out {}", s.train.len(), s.check.len(), s.held.iter().map(|h| h.1.len()).sum::<usize>());
        if s.train.is_empty() || s.check.is_empty() { return Err("the pools are empty".into()) }
        Ok(s)
    }
    fn all(&self) -> Vec<State> { self.held.iter().flat_map(|h| h.1.clone()).collect() }
}

fn inputs(l: &[&State], device: &Device) -> (Tensor<2, Int>, Tensor<2, Int>) {
    let t = |f: &dyn Fn(&State) -> &Vec<i32>| Tensor::<2, Int>::from_data(TensorData::new(l.iter().flat_map(|s| f(s).clone()).collect::<Vec<i32>>(), [l.len(), LENGTH]), device);
    (t(&|s| &s.words), t(&|s| &s.parts))
}
fn labels(l: &[&State], device: &Device) -> (Tensor<2>, Tensor<2>) {
    let (mut run, mut gain) = (vec![0f32; l.len() * SLOTS], vec![0f32; l.len() * SLOTS]);
    for (k, s) in l.iter().enumerate() {
        let best = s.best();
        for i in 0..MENU.len() { run[k * SLOTS + i] = s.run[i] as u8 as f32; if best > 0 { gain[k * SLOTS + i] = s.gain[i] as f32 / best as f32 } }
        run[k * SLOTS + SKIP] = 1.0;
        if best == 0 { gain[k * SLOTS + SKIP] = 1.0 }
    }
    let t = |v: Vec<f32>| Tensor::<2>::from_data(TensorData::new(v, [l.len(), SLOTS]), device);
    (t(run), t(gain))
}

pub fn scores(m: &Ranker, l: &[State], batch: usize, device: &Device) -> Vec<Vec<f32>> {
    let mut out = vec![];
    for c in l.chunks(batch) {
        let (w, p) = inputs(&c.iter().collect::<Vec<_>>(), device);
        let v: Vec<f32> = m.forward(w, p).into_data().convert::<f32>().to_vec().unwrap();
        out.extend(v.chunks(SLOTS).map(<[f32]>::to_vec));
    }
    out
}
pub fn measure(l: &[State], score: &[Vec<f32>]) -> Mark {
    let (mut m, mut most) = (Mark::default(), 0);
    let mut rank = vec![];
    for (s, v) in l.iter().zip(score) {
        let mut order: Vec<usize> = (0..MENU.len()).filter(|&i| s.run[i]).collect();
        order.sort_by(|&a, &b| (a == SKIP - 1).cmp(&(b == SKIP - 1)).then(v[b].total_cmp(&v[a])).then(a.cmp(&b)));
        most += s.best();
        let hit = order.iter().position(|&i| s.gain[i] > 0);
        m.checks += hit.map_or(order.len(), |h| h + 1);
        for (k, b) in BUDGETS.iter().enumerate() { if let Some(h) = hit.filter(|h| h < b) { m.saved[k] += s.gain[order[h]] as f64 } }
        rank.push((order.first().map_or(-LAST, |&i| v[i]) - v[SKIP], s.best() > 0));
    }
    for x in &mut m.saved { *x *= 100.0 / most.max(1) as f64 }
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
    let (mut step, mut top, mut best) = (0usize, f64::MIN, None);
    for epoch in 1..=plan.epochs {
        let mut none = none.clone();
        none.shuffle(&mut rng);
        let mut l: Vec<&State> = yes.iter().chain(&none[..few]).copied().collect();
        l.shuffle(&mut rng);
        let (start, mut sum, mut n) = (Instant::now(), 0.0, 0);
        for c in l.chunks(plan.batch) {
            let warm = (total / 20).max(1);
            let rate = plan.rate * if step < warm { (step + 1) as f64 / warm as f64 } else { 0.02 + 0.98 * 0.5 * (1.0 + (std::f64::consts::PI * (step - warm) as f64 / (total - warm).max(1) as f64).cos()) };
            let ((w, p), (run, gain)) = (inputs(c, &device), labels(c, &device));
            let e = loss(shape.goal, m.forward(w, p), run, gain);
            if step % 20 == 0 { sum += e.clone().into_scalar::<f32>() as f64; n += 1 }
            let g = GradientsParams::from_grads(e.backward(), &m);
            m = optim.step(rate, m, g);
            step += 1;
        }
        let v = m.valid();
        let k = measure(&sets.check, &scores(&v, &sets.check, plan.batch, &plain));
        println!("epoch {epoch}: loss {:.4}, validation {:.1}% with one check, {:.1}% with four, {:.0} s", sum / n.max(1) as f64, k.saved[0], k.saved[2], start.elapsed().as_secs_f64());
        if !sum.is_finite() { return Err("the loss is not a number; try a smaller --rate".into()) }
        if k.saved[0] > top { top = k.saved[0]; best = Some(v) }
    }
    let m = best.ok_or("nothing was learned")?;
    std::fs::create_dir_all(&plan.out).map_err(|e| e.to_string())?;
    let file = plan.out.join(format!("{:?}-{:?}-{}-{}", shape.reader, shape.goal, shape.width, plan.seed).to_lowercase());
    m.clone().save_file(&file).map_err(|e| e.to_string())?;
    std::fs::write(file.with_extension("json"), serde_json::to_string_pretty(&shape).unwrap()).map_err(|e| e.to_string())?;
    println!("saved {}", file.display());
    let mark = judge(&m, sets, plan.batch, &plain);
    println!("{}", table(sets, &[(format!("{:?} · {:?}", shape.reader, shape.goal), mark.clone())]));
    Ok(mark)
}
fn judge(m: &Ranker, sets: &Sets, batch: usize, device: &Device) -> Mark {
    let all = sets.all();
    for (n, l) in &sets.held { let k = measure(l, &scores(m, l, batch, device)); println!("{n}: {:.1}% with one check, {:.1}% with four", k.saved[0], k.saved[2]) }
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
    let mut s = String::from("share of the possible savings, held-out states  |  1 check |  2     |  4     |  8     | checks | finds a use | ms per state\n");
    for (n, m) in &l { s += &format!("{n:<48} | {:6.1}% | {:5.1}% | {:5.1}% | {:5.1}% | {:6} | {:11.2} | {:.1}\n", m.saved[0], m.saved[1], m.saved[2], m.saved[3], m.checks, m.exist, m.delay) }
    s + "published with the same data and one check: menu order 7.7%, frozen 7B model 63.5%, trained 7B model 81.1%"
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
mod tests { use super::*; use crate::{data::{Candidate, Site}, model::Reader};
    fn site(i: usize) -> Site {
        let kind = i % 5;
        let goal = match kind { 0 => format!("x{i} y : ℝ\n⊢ x{i} * (y + {i}) = x{i} * y + {i} * x{i}"), 1 => format!("n m{i} : ℕ\nh : n < m{i}\n⊢ n + 1 ≤ m{i}"), 2 => format!("x{i} : ℝ\nh : 0 < x{i}\n⊢ 0 < x{i} ^ 2 + {i}"), 3 => format!("a{i} : ℤ\n⊢ (a{i} : ℝ) = ((a{i} : ℤ) : ℝ)"), _ => format!("p{i} q : Prop\n⊢ p{i} ∧ q") };
        let good: &[&str] = match kind { 0 => &["ring"], 1 => &["linarith", "omega"], 2 => &["positivity"], 3 => &["norm_cast"], _ => &[] };
        let candidates = MENU.iter().map(|m| { let ok = good.contains(m); Candidate { menu_name: m.to_string(), final_tac: m.to_string(), outcome: if ok { "chosen" } else { "failed" }.into(), valid: ok, skipped: *m == "simp?" } }).collect();
        Site { goal_state: Some(goal), goal_pretty: None, original: "simp only [mul_add, add_comm]\n  exact foo bar".into(), candidates }
    }
    fn sets(n: usize) -> Sets { let l = |a: usize, b: usize| (a..b).map(|i| site(i).state(Label::Acceptable)).collect::<Vec<_>>(); Sets { train: l(0, n), check: l(n, n + 40), held: vec![("made up".into(), l(n + 40, n + 100))] } }
    #[test] fn measures_the_search() {
        let l = sets(20).train;
        let m = measure(&l, &menu(&l));
        assert!((m.saved[0], m.saved[1]) == (0.0, 25.0) && (m.saved[4] - 100.0).abs() < 1e-9 && (m.exist - 0.5).abs() < 1e-9, "{m:?}");
        let v: Vec<Vec<f32>> = l.iter().map(|s| (0..SLOTS).map(|i| if i == SKIP { 0.5 } else { (s.gain[i] > 0) as u8 as f32 }).collect()).collect();
        let m = measure(&l, &v);
        assert!((m.saved[0] - 100.0).abs() < 1e-9 && m.exist == 1.0 && m.checks == 16 + 4 * 14, "{m:?}");
    }
    #[test] fn every_model_learns_saves_and_loads() {
        let s = sets(400);
        let out = std::env::temp_dir().join(format!("ranker{}", std::process::id()));
        for reader in [Reader::Liquid, Reader::Transformer] { for goal in [Goal::Direct, Goal::Energy] {
            let shape = Shape { reader, goal, width: 32 };
            let m = train(&s, shape, &Plan { epochs: 6, batch: 32, rate: 0.004, seed: 1, out: out.clone() }).unwrap();
            assert!(m.saved[0] > 90.0, "{shape:?} {m:?}");
            test(&s, &out.join(format!("{reader:?}-{goal:?}-32-1").to_lowercase())).unwrap();
        } }
        std::fs::remove_dir_all(out).unwrap();
    }
}
