use super::{ai::{self, Ai}, flow::{fit, steps, stub, tags, view, Run, Slot}, graph::Raw, lean, log, prompts};
use std::{sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Mutex}, time::Instant};
type Res<T> = Result<T, String>;
const LONG: usize = 60;
const TURNS: usize = 12;
const TRIES: usize = 2;
const BEATS: usize = 200_000;
const HANDS: usize = 10;

struct Job { name: String, decl: String, code: String, near: String, size: usize }
#[derive(Clone, Default)] struct Sum { asked: usize, refused: usize, taken: usize, gain: usize }

fn each<T: Sync, U: Send>(l: &[T], hands: usize, go: &(dyn Fn(&T) -> U + Sync)) -> Vec<U> {
    let (next, out) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..hands.min(l.len()) { let (next, out) = (&next, &out); s.spawn(move || loop {
        let i = next.fetch_add(1, SeqCst);
        let Some(x) = l.get(i) else { return };
        let r = go(x);
        out.lock().unwrap_or_else(|e| e.into_inner()).push((i, r));
    }); });
    let mut out = out.into_inner().unwrap_or_default();
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}
fn body(s: &str, size: usize) -> Option<String> {
    let t = tags(s, "proof").first()?.1.trim_matches('\n').trim_end();
    let l: Vec<&str> = t.lines().filter(|x| !x.trim_start().starts_with("```")).collect();
    let t = l.join("\n");
    (!t.trim().is_empty() && lean::guard(&t).is_ok() && !lean::plain(&t).contains("sorry") && lean::tokens(&t) < size).then_some(t)
}

impl Run {
    fn jobs(&self) -> Res<Vec<Job>> {
        let p = self.get();
        let r = self.raw(&p.code)?;
        let bare = stub(&p.code, &r);
        let mut l: Vec<Job> = p.graph.live().filter(|&i| p.graph.nodes[i].kind == "theorem").filter_map(|i| {
            let name = p.graph.nodes[i].name.clone();
            let decl = Slot::new(&p.code, &r, &name).ok()?.decl;
            let size = lean::tokens(&steps(&decl)?);
            if size < LONG { return None }
            let code = view(&bare, &r, &p.graph, i);
            let near: Vec<&str> = code.lines().take(r.find(&name)?.from.saturating_sub(1)).filter(|x| !x.trim().is_empty()).collect();
            let near = near.join("\n");
            Some(Job { name, decl, code, near, size })
        }).collect();
        l.sort_by_key(|j| std::cmp::Reverse(j.size));
        Ok(l)
    }
    fn shrink(&self, ai: &Ai, base: &Raw, j: &Job, gate: &Mutex<()>, sums: &Mutex<Vec<Sum>>) -> Option<String> {
        let (mut decl, mut size, mut dry, mut best) = (j.decl.clone(), j.size, 0, None);
        for turn in 0..TURNS {
            let (mut bad, mut won) = (String::new(), false);
            for _ in 0..TRIES {
                if self.halt() { return best }
                let ask = prompts::polish(&j.near, &j.name, &decl, prompts::WAYS[turn % prompts::WAYS.len()], &bad);
                let r = match ai.ask(prompts::POLISH, &[ai::user(ask)], "medium", &self.stop) { Ok(r) => r, Err(e) => { if !self.halt() { self.note(&ai.title(), "", &e) } return best } };
                let t = body(&r.text, size);
                let why = match &t { None => None, Some(t) => match { let _one = gate.lock().unwrap_or_else(|e| e.into_inner()); self.probe(&j.code, base, &[(j.name.clone(), vec![t.clone()])], BEATS, true, false) }.map(|mut r| r[0].remove(0)) { Ok(Ok(_)) => None, Ok(Err(e)) | Err(e) => Some(e) } };
                let gain = match (&t, &why) { (Some(t), None) => size - lean::tokens(t), _ => 0 };
                { let mut l = sums.lock().unwrap_or_else(|e| e.into_inner()); if l.len() <= turn { l.resize(turn + 1, Sum::default()) } let s = &mut l[turn]; s.asked += 1; s.refused += why.is_some() as usize; s.taken += (gain > 0) as usize; s.gain += gain; }
                match (t, why) {
                    (Some(t), None) => { size -= gain; if let Some(d) = fit(&decl, &t) { decl = d; best = Some(decl.clone()); won = true } break }
                    (Some(t), Some(e)) => bad = format!("{t}\n---\n{}", e.chars().take(600).collect::<String>()),
                    _ => break,
                }
            }
            dry = if won { 0 } else { dry + 1 };
            if dry > 1 || size < LONG { break }
        }
        best
    }
    pub(super) fn polish(&self) -> Res<()> {
        let ais = Ai::clerks(self.ais.clone());
        let Some(ai) = ais.iter().find(|a| a.small()) else { return Ok(()) };
        let (jobs, start) = (self.jobs()?, Instant::now());
        if jobs.is_empty() { return Ok(()) }
        let p = self.get();
        let (was, base, sums) = (lean::tokens(&p.code), self.raw(&p.code)?, Mutex::default());
        let (gates, next): (Vec<Mutex<()>>, _) = ((0..lean::hands()).map(|_| Mutex::default()).collect(), AtomicUsize::new(0));
        let put: Vec<(String, String)> = each(&jobs, HANDS.min(crate::os::memory() as usize / 1_000).max(2), &|j| self.shrink(ai, &base, j, &gates[next.fetch_add(1, SeqCst) % gates.len()], &sums).map(|d| (j.name.clone(), d))).into_iter().flatten().collect();
        let bill = ai.settled();
        self.edit(|p| p.spent.add(bill));
        for (i, s) in sums.into_inner().unwrap_or_default().iter().enumerate() { log::add("polish", &format!("turn {}: {} asked, {} refused by Lean, {} taken, {} tokens fewer", i + 1, s.asked, s.refused, s.taken, s.gain)) }
        if self.halt() { return Ok(()) }
        if !put.is_empty() { self.fill(put)?; self.sweep()? }
        let now = lean::tokens(&self.get().code);
        log::add("polish", &format!("{was} → {now} in {} s · {} · {}", start.elapsed().as_secs(), ai.title(), bill.say()));
        self.note("Lean", "tidy", &format!("{was} → {now}"));
        Ok(())
    }
}
#[cfg(test)]
mod tests { use super::*; use crate::engine::{chat::Room, project::Project, store};
    #[test] #[ignore] fn polishes_a_saved_proof() {
        let mut p = Project::all().into_iter().find(|p| p.id == std::env::var("GALOA_ID").unwrap()).unwrap();
        p.id = format!("{}{:x}", p.id, std::process::id());
        p.save().unwrap();
        let (out, _rx) = std::sync::mpsc::channel();
        let r = Run { ais: Ai::all(&store::load("ai.json")), down: Default::default(), room: std::sync::Arc::new(Room::new(p, out, || {})), stop: Default::default(), mail: Default::default(), next: Default::default() };
        r.polish().unwrap();
        println!("{} {}", r.get().id, lean::tokens(&r.get().code));
        lean::rest();
    }
    #[test] fn takes_only_shorter_safe_proofs() {
        assert_eq!(body("Here:\n<proof>\n```lean\n  intro x\n  simp\n```\n</proof>", 9).as_deref(), Some("  intro x\n  simp"));
        for s in ["<proof>\n  intro x\n  simp\n</proof>", "<proof>\nsorry\n</proof>", "<proof>\n</proof>", "simp", "<proof>\nrun_tac x\n</proof>"] { assert_eq!(body(s, 3), None, "{s}") }
    }
    #[test] fn keeps_the_order_of_the_answers() { assert_eq!(each(&(0..50).collect::<Vec<usize>>(), 7, &|x| x * 2), (0..50).map(|x| x * 2).collect::<Vec<_>>()) }
}
