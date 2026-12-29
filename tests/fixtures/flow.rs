use super::*;
use crate::engine::{ai::{user, Stop}, graph::tests::{sample, SRC}, json::parse};
use std::{io::{Read, Write}, net::TcpListener, sync::mpsc::channel};

#[test] fn tidies_the_file() {
    let s = tidy(SRC, &sample(), true);
    assert!(!s.contains("a2") && !s.contains("dead") && !s.contains("structure P") && !s.contains("hole") && s.contains("have := a1 0"), "{s}");
    assert!(tidy(SRC, &sample(), false).contains("theorem dead"));
    assert_eq!(rename("h1 h h' h.x x.h (h)", "h", "k"), "h1 k h' k.x x.h (k)");
}
#[test] fn swaps_one_declaration() {
    let r = Raw::read(crate::engine::graph::tests::OUT).unwrap();
    let s = Slot::new(SRC, &r, "hole").unwrap();
    assert!(s.decl.starts_with("theorem hole") && s.with("X").contains("Even' x\n\nX\n\ntheorem goal"));
    assert!(Slot::new(SRC, &r, "missing").is_err());
}

pub fn fake(answer: impl Fn(&V) -> String + Send + Sync + 'static) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    let f = Arc::new(answer);
    std::thread::spawn(move || for s in l.incoming() { let f = f.clone(); std::thread::spawn(move || {
        let (mut s, mut got, mut b) = (s.unwrap(), vec![], [0u8; 65536]);
        let body = loop {
            let n = s.read(&mut b).unwrap_or(0); if n == 0 { return } got.extend_from_slice(&b[..n]);
            let Some(h) = got.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
            let want: usize = String::from_utf8_lossy(&got[..h]).to_lowercase().split("content-length: ").nth(1).and_then(|x| x.lines().next()?.trim().parse().ok()).unwrap_or(0);
            if got.len() >= h + 4 + want { break String::from_utf8_lossy(&got[h + 4..]).into_owned() }
        };
        let Some(v) = parse(&body) else { let _ = write!(s, "HTTP/1.1 404 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"); return };
        let words = |i: &V| i.get("content").list().iter().map(|c| c.s("text")).collect::<String>();
        let input = v.get("input").list();
        let all = input.iter().filter(|i| i.s("role") == "user").map(words).last().unwrap_or_default();
        let (sys, ask) = all.split_once("\n\n---\n\n").unwrap_or(("", &all));
        let back: Vec<String> = input.iter().filter(|i| i.s("type").ends_with("_call_output")).map(|i| i.get("output").dump()).collect();
        let n = ask.matches("<you>\n").count() + back.len();
        let turn = |r: &str, t: &str| crate::obj! { "role" => r, "content" => t };
        let mut l = vec![turn("user", ask)];
        for k in 0..n { l.push(turn("assistant", "")); l.push(turn("user", (n - k <= back.len()).then(|| &*back[k + back.len() - n]).unwrap_or(ask))) }
        let t = f(&crate::obj! { "instructions" => sys, "input" => l });
        let item = match agent::moves(&t).into_iter().next().filter(|_| sys.contains("server `lean`")) {
            Some(agent::Move::Done(c)) => Some(("done", c)), Some(agent::Move::Lean(c)) => Some(("lean", c)), _ => None,
        }.map_or_else(|| crate::obj! { "type" => "message", "role" => "assistant", "id" => "m1", "content" => vec![crate::obj! { "type" => "output_text", "text" => &t }] }, |(k, c)| crate::obj! { "type" => "function_call", "id" => format!("f{n}"), "call_id" => format!("c{n}"), "namespace" => "mcp__lean", "name" => k, "arguments" => crate::obj! { "code" => c }.dump() });
        let o: String = [crate::obj! { "type" => "response.created", "response" => crate::obj! { "id" => "r1" } }, crate::obj! { "type" => "response.output_item.done", "item" => item }, crate::obj! { "type" => "response.completed", "response" => crate::obj! { "id" => "r1", "usage" => crate::obj! { "input_tokens" => 10, "output_tokens" => 5, "total_tokens" => 15 } } }].iter().map(|e| format!("event: {}
data: {}

", e.s("type"), e.dump())).collect();
        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{o}", o.len());
    }); });
    at
}
pub fn gpt(cfg: &V) -> Arc<Ai> { Ai::all(cfg)[0].clone() }
fn drive(mut p: Project, answer: impl Fn(&V) -> String + Send + Sync + 'static) -> Project {
    let cfg = crate::obj! { "base" => fake(answer), "key" => crate::engine::store::Secret::new("test-key".into()).lock().unwrap() };
    let (out, _rx) = channel();
    static N: AtomicUsize = AtomicUsize::new(1);
    p.id = format!("fee{:x}{:x}", std::process::id(), N.fetch_add(1, SeqCst));
    p.delete();
    let r = Run { ais: vec![gpt(&cfg), gpt(&cfg)], down: Default::default(), room: Arc::new(Room::new(p, out, || {})), stop: Stop::default(), mail: Mail::default(), next: Default::default() };
    let t = std::time::Instant::now();
    r.go();
    let p = r.get();
    println!("{:?}, step {}, error: {:?}", t.elapsed(), p.stage, p.error);
    for l in &p.log { println!("  [{} · {}] {}", l.who, l.kind, cut(&l.text.replace('\n', " / "), 170)) }
    println!("{}", p.code);
    p.delete();
    p
}
pub fn last(v: &V) -> (String, usize) { let l = v.get("input").list(); (l.last().unwrap().s("content").into(), l.iter().filter(|t| t.s("role") == "assistant").count()) }
pub const EVEN: &str = "/-- Even number. -/\ndef Evenly (n : Nat) : Prop := ∃ k, n = 2 * k\n\ntheorem goal (a b : Nat) (ha : Evenly a) (hb : Evenly b) : Evenly (a + b)";
pub const GOAL: &str = "theorem goal (a b : Nat) (ha : Evenly a) (hb : Evenly b) : Evenly (a + b)";
pub const TOLD: &str = "<title>Sum of two even numbers</title><abstract>It is even.</abstract><problem>Let a, b be even.</problem><theorem>The number a + b is [[Evenly|even]].</theorem><def name=\"Evenly\" title=\"Even number\">The number n = 2k.</def><proof>By [[h2|the lemma]] and [[missing|a missing place]].</proof>";

#[test] fn looks_things_up_before_planning() {
    assert_eq!(few(vec!["theorem A".into(), "theorem B".into()]), ["theorem A", "theorem B"]);
    assert!(few((0..999).map(|i| format!("{i} {}", "a".repeat(300))).collect()).iter().map(String::len).sum::<usize>() <= FACTS);
    let ask = |f: &str| prompts::outline("P", "theorem goal : True := by sorry", f, if f.is_empty() { "" } else { "- `A` leaves: `x`" }, if f.is_empty() { "" } else { "solved by A" }, "goal", None, "");
    assert!(ask("theorem A").contains("<mathlib>\ntheorem A\n</mathlib>") && !ask("").contains("<mathlib>"));
    assert!(ask("theorem A").contains("applied Mathlib theorems to `goal`") && !ask("").contains("<splits>"));
    assert!(ask("theorem A").contains("<web>\nsolved by A\n</web>") && !ask("").contains("<web>"));
    assert_eq!(cited("theorem A.b (x : N) : p [F]\nlemma c : q [F]\ndef d : r [F]\ntheorem Lean.x : p [F]"), ["A.b", "c"]);
    assert_eq!(starts("no chain after 9 moves\n- `apply A` leaves: `x`\nother"), "- `apply A` leaves: `x`");
}
#[test] fn reads_the_orders_of_the_lead() {
    let l = led("<order name=\"a\" do=\"prove\"> by induction </order>\n<order name=\"b\" do=\"split\">two parts</order><order name=\"x\" do=\"split\">unknown</order><order name=\"a_1\" do=\"dance\">no</order>", &["a".into(), "b".into(), "a_1".into()]);
    assert_eq!(l, [("a".to_string(), true, "by induction".to_string()), ("b".into(), false, "two parts".into())]);
    assert_eq!(born("/-- theorem of old -/\ntheorem a_1 : 1 = 1 := by sorry\nlemma a_2 (n : ℕ) : n = n := rfl\ntheorem a : True := trivial", "a"), ["a_1", "a_2"]);
}
#[test] fn tells_the_lead_only_what_is_new() {
    assert_eq!(unsaid("theorem a : p\n\ntheorem b : q := by sorry\n\ntheorem c : r", "\n\n", "theorem a : p := by sorry\n\ntheorem c : r"), "theorem b : q := by sorry");
    assert!(prompts::report("", "", "a, b").contains("Open lemmas: a, b") && !prompts::report("", "", "a").contains("```"));
}
#[test] fn notices_a_stall() {
    let mut s = Stall::default();
    assert_eq!(["line 3: unknown id `a`", "line 14:  unknown id `a`", "line 9: unknown id `a`", "type mismatch", "line 9: unknown id `a`"].map(|e| s.hit(e)), [1, 2, 3, 1, 1]);
}
#[test] fn explains_only_what_lean_used() {
    let g = crate::engine::graph::tests::sample();
    let told = |lemmas: &str, main: &str| follows(&read(&format!("{lemmas}<proof>{main}</proof>"), "goal"), &g, "goal");
    let a1 = "<lemma name=\"a1\" title=\"One\">S.\n---\nP.</lemma>";
    assert_eq!(told(a1, "By [[a1|the lemma]]."), Ok(()));
    assert!(told("", "Clear.").unwrap_err().contains("uses `a1`"));
    assert!(told("<lemma name=\"dead\" title=\"D\">S.\n---\nP.</lemma>", "By [[a1|the lemma]].").unwrap_err().contains("leave it out"));
    assert!(told("<lemma name=\"a1\" title=\"One\">By [[goal|the goal]].</lemma>", "By [[a1|the lemma]].").unwrap_err().contains("does not use"));
    assert!(route(&g).contains("- `goal` uses `a1`") && !route(&g).contains("dead"));
}
#[test] fn hides_the_proofs_while_it_tries() {
    let r = Raw::read(crate::engine::graph::tests::OUT).unwrap();
    let s = stub(SRC, &r);
    assert_eq!(s.split('\n').count(), SRC.lines().count());
    assert!(s.matches(":= by sorry").count() >= 4 && s.contains("def Even'"));
    let g = crate::engine::graph::tests::sample();
    let v = view(&s, &r, &g, g.goal.unwrap());
    assert!(v.contains("theorem goal") && v.contains("a1") && v.contains("def Even'") && !v.contains("dead"), "{v}");
    assert_eq!(steps("theorem a : 1 = 1 := by\n  simp\n  rfl").unwrap(), "  simp\n  rfl");
    assert!(steps("theorem a : 1 = 1 := rfl").is_none());
}
#[test] fn reads_replies() {
    let d = "/-- a := b -/\n@[simp] theorem x.y (f : Nat := 3) {n : ℝ} : n / 2 ≤ n := by\n  simp";
    let h = head(d).unwrap();
    assert!(h.says == " (f : Nat := 3) {n : ℝ} : n / 2 ≤ n" && fit(d, "by\n  intro x\n  · simp\n    omega").unwrap().ends_with("≤ n := by\n  intro x\n  · simp\n    omega"));
    assert_eq!(fit("open Real in\nlemma a : 1 = 1 := sorry", "exact rfl").unwrap(), "open Real in\nlemma a : 1 = 1 := by\n  exact rfl");
    assert!(head("open Real in\nlemma a : 1 = 1 := sorry").unwrap().pre == "open Real in\n" && head("def a := 1").is_none());
    assert_eq!(indent("simp\n    omega\n  ring"), "  simp\n      omega\n    ring");
    assert!(tactics(" (x y : ℝ) : x / y ≤ 1").iter().any(|t| t.contains("sq_nonneg (x - y)")) && tactics(" : 1 = 1").last().unwrap() == "plausible");
    let t = read(TOLD, "goal");
    assert!(t.title == "Sum of two even numbers" && t.cards.len() == 2 && t.cards[0].name == "Evenly" && t.cards[1].name == "goal" && t.proof[0].text.starts_with("By"));
    assert_eq!(read(&super::write(&t, "goal"), "goal"), t);
    assert!(read("Only a solution.", "goal").proof[0].text == "Only a solution." && tags("<proof name=\"a\">x</proof> <proof name=\"b\">y</proof> <proof", "proof").len() == 2);
    let s = brief(SRC, &Raw::read(crate::engine::graph::tests::OUT).unwrap(), "goal");
    assert!(s.contains("theorem goal") && s.len() < SRC.len(), "{s}");
}
#[test] #[ignore] fn whole_flow_solved() {
    let mut p = Project::new("Prove that the sum of two even numbers is even.".into(), 3);
    (p.settled, p.geometry) = (true, Some(false));
    let p = drive(p, |v| {
        let (sys, (q, n)) = (v.s("instructions"), last(v));
        if sys.contains("You translate mathematics") { return if n == 0 { "<lean>\ntheorem goal : 1 = 2 := by exact foo\n</lean>".into() } else { format!("<lean>\nimport Mathlib\n-- added: a, b are natural numbers\n{EVEN} := by sorry\n</lean>") } }
        if sys.contains("You solve mathematics") { return format!("{TOLD}<lean>\n{}\n</lean>", match n {
            0 => "theorem goal (a b : Nat) (ha : Evenly a) : Evenly (a + a) := ⟨a, by omega⟩".into(),
            1 => format!("theorem h9 (k : Nat) : k = k := by sorry\n{GOAL} := by sorry"),
            2 => format!("axiom cheat : False\n{GOAL} := cheat.elim"),
            _ => format!("theorem h1 (k l : Nat) : 2 * k + 2 * l = 2 * (k + l) := by sorry\ntheorem h2 (x y : Nat) : 2 * x + 2 * y = 2 * (x + y) := by sorry\ntheorem triple (n : Nat) (h : Evenly n) : Evenly (n + n + n) := by sorry\ntheorem extra : 1 = 1 := rfl\n{GOAL} := by\n  have _ := triple a ha\n  obtain ⟨k, rfl⟩ := ha\n  obtain ⟨l, rfl⟩ := hb\n  have h0 := h1 0 0\n  exact ⟨k + l, h2 k l⟩") }) }
        if sys.contains("You put verified Lean 4 mathematics into words") { assert!(!q.contains("theorem extra")); return if n == 0 { assert!(q.contains("<draft>") && !q.contains("theorem triple"), "{q}"); TOLD.replace("<proof>", "<lemma name=\"triple\" title=\"Three times\">3n is even.\n---\nClear.</lemma><proof>") } else { assert!(q.contains("`triple`")); TOLD.replace("By [[", "Finally, by [[") } }
        assert!(sys.contains("You lead the work"), "must not be asked: {sys}");
        assert!(q.contains("triple") && !q.contains("Open lemmas: h1"));
        if n == 0 { "<proof name=\"triple\">\nexact foo\n</proof>".into() } else { assert!(q.contains("foo")); "<proof name=\"triple\">\nobtain ⟨k, rfl⟩ := h\nexact ⟨3 * k, by omega⟩\n</proof>".into() }
    });
    assert!(p.stage == STAGES && p.error.is_empty() && p.graph.solved() && p.issues == ["a, b are natural numbers"] && p.checked, "{}", p.error);
    assert!(p.claim.contains("(hb : Evenly b)") && !p.code.contains("cheat") && !p.code.contains("extra") && p.after < p.before, "{} → {}", p.before, p.after);
    assert!(p.title == "Sum of two even numbers" && p.text.cards.len() == 2 && p.text.proof.len() == 1 && p.text.proof[0].text.starts_with("Finally") && p.text.proof[0].text.ends_with("and a missing place."), "{:?}", p.text);
}
#[test] #[ignore] fn whole_flow_split() {
    let mut p = Project::new("The sum of two even numbers is even, second time.".into(), 3);
    (p.settled, p.stage, p.goal, p.checked) = (true, 1, "goal".into(), true);
    (p.claim, p.code) = (format!("{EVEN} := by sorry"), format!("{EVEN} := by sorry"));
    let p = drive(p, |v| {
        let (sys, (q, _)) = (v.s("instructions"), last(v));
        let first = v.get("input").list()[0].s("content").to_string();
        if sys.contains("You lead the work") { assert!(q.contains("lemma_1") || q.contains("helper") || q.contains("lemma_wrong")); return "<order name=\"lemma_1\" do=\"split\">one identity</order><note>Almost done.</note>".into() }
        if sys.contains("You solve mathematics") {
            let sorry = |s: &str| format!("<lean>\n{s} := by sorry\n\n");
            let end = "  obtain ⟨k, rfl⟩ := ha\n  obtain ⟨l, rfl⟩ := hb\n";
            return if first.contains("takes the place of the declaration `lemma_1`") { format!("{}theorem lemma_1 (k l : Nat) : Evenly (2 * k + 2 * l) := ⟨k + l, helper k l⟩\n</lean>", sorry("theorem helper (k l : Nat) : 2 * k + 2 * l = 2 * (k + l)")) }
            else if first.contains("are false") { assert!(first.contains("lemma_wrong")); format!("{TOLD}{}{GOAL} := by\n{end}  exact lemma_1 k l\n</lean>", sorry("theorem lemma_1 (k l : Nat) : Evenly (2 * k + 2 * l)")) }
            else { format!("{TOLD}{}{GOAL} := by\n  have _ := lemma_wrong 1\n{end}  exact ⟨k + l, by omega⟩\n</lean>", sorry("theorem lemma_wrong (n : Nat) : n < 5")) }
        }
        if sys.contains("You put verified Lean 4 mathematics into words") { return TOLD.into() }
        assert!(sys.contains("You prove small"), "must not be asked: {sys}");
        assert!(!q.contains("lemma_wrong")); "Stuck.".into()
    });
    assert!(p.stage == STAGES && p.error.is_empty() && p.graph.solved() && !p.code.contains("lemma_wrong"), "{}", p.error);
    assert!(p.log.iter().any(|l| l.kind == "wrong") && p.text.proof.len() == 1);
}
#[test] #[ignore] fn whole_flow_fed() {
    let done = format!("{EVEN} := by\n  obtain ⟨k, rfl⟩ := ha\n  obtain ⟨l, rfl⟩ := hb\n  exact ⟨k + l, by omega⟩");
    let mut p = Project::new("The sum of two even numbers is even.".into(), 3);
    p.settled = true;
    assert!(feed(&mut p, 4, &format!("{EVEN} := by sorry"), "").unwrap_err().contains("goal") && feed(&mut p, 1, "theorem goal : foo := rfl", "").is_err() && p.claim.is_empty());
    feed(&mut p, 4, &done, "My own words.").unwrap();
    assert!(p.stage == 4 && p.claim.contains("sorry") && p.claim.contains("def Evenly") && !p.checked);
    assert!(feed(&mut p, 4, "theorem goal : 1 = 1 := rfl", "").is_err() && p.code == done);
    let mut q = p.clone(); q.until = 5;
    assert_eq!(drive(q, |_| panic!()).stage, 5);
    let p = drive(p, |v| { assert!(v.s("instructions").contains("strict, fast examiner")); "{\"says\": \"correct\", \"ok\": true, \"issues\": []}".into() });
    assert!(p.stage == STAGES && p.graph.solved() && p.checked && p.text.proof[0].text == "My own words.", "{}", p.error);
}
#[test] fn no_key_is_a_clear_error() { if crate::engine::proc::which("codex").is_none() { return } assert_eq!(gpt(&crate::obj! { "base" => "https://a.b" }).ask("", &[user("x")], "low", &Stop::default()).unwrap_err(), "NO_KEY") }
#[test] fn chat_settles_when_ready() {
    if crate::engine::proc::which("codex").is_none() { return }
    let at = fake(|v| { let (q, n) = last(v); assert!(q.contains("<state>")); if n == 0 { "Over which numbers?".into() } else { assert!(q.contains("The reals")); "Clear.\n@solve\nProve x = x for all real x.\n@end".into() } });
    let ais = [gpt(&crate::obj! { "base" => at, "key" => crate::engine::store::Secret::new("test-key".into()).lock().unwrap() })];
    let (out, _rx) = channel();
    let mut p = Project::with("Prove x = x", 3, &[]).unwrap();
    p.id = format!("c{:x}", std::process::id());
    let room = Room::new(p, out, || {});
    let ask = || crate::engine::chat::reply(&ais, &room, &Stop::default(), false).unwrap();
    let a = ask();
    assert!(a.solve.is_none() && a.text == "Over which numbers?");
    room.edit(|p| { p.tell("ai", "", &a.text); p.tell("user", "", "The reals") });
    let a = ask();
    room.edit(|p| p.settle(&a.solve.unwrap()));
    let p = room.get();
    room.delete();
    assert!(p.settled && p.input == "Prove x = x for all real x." && a.text == "Clear." && p.spent.tokens > 0);
}
#[test] #[ignore] fn real_problem() {
    let (out, _rx) = channel();
    let mut p = Project::new(std::env::var("MATH_PROBLEM").unwrap(), 3);
    p.settled = true;
    let ais = Ai::all(&crate::engine::store::load("ai.json"));
    println!("problem {}, {} agents", p.id, ais.len());
    let r = Run { ais, down: Default::default(), room: Arc::new(Room::new(p, out, || {})), stop: Stop::default(), mail: Mail::default(), next: Default::default() };
    let t = std::time::Instant::now();
    r.go();
    let p = r.get();
    p.save().unwrap();
    println!("{:?}, step {}, proved: {}, token {} → {}, error: {:?}", t.elapsed(), p.stage, p.graph.solved(), p.before, p.after, p.error);
}
#[test] #[ignore] fn real_geometry() {
    let all = [
        (3, "Let ABC be an acute triangle inscribed in circle (O) with orthocentre H. Let D be the reflection of H in BC. Prove that D lies on (O)."),
        (1, "Triangle ABC is isosceles at A with angle A equal to 36°, and the bisector of angle B meets AC at D. Find angle BDC."),
        (3, "From a point A outside circle (O) draw the tangents AB, AC (B, C are the points of tangency) and a secant ADE not through O. Let I be the midpoint of DE. a) Prove that A, B, O, I, C lie on one circle. b) Prove that AB² = AD·AE. c) Prove that IA bisects angle BIC."),
        (2, "Let ABC be an acute-angled triangle with AB ≠ AC. The circle with diameter BC intersects the sides AB and AC at M and N respectively. Denote by O the midpoint of the side BC. The bisectors of the angles BAC and MON intersect at R. Prove that the circumcircles of the triangles BMR and CNR have a common point lying on the side BC."),
        (0, "Let a, b, c be the sides of triangle ABC. Prove that a² + b² + c² < 2(ab + bc + ca)."),
    ];
    std::thread::scope(|s| for (n, (kind, text)) in all.into_iter().enumerate() { s.spawn(move || {
        let ai = Ai::all(&crate::obj! { "cli" => "claude", "model" => "opus" });
        let mut p = Project::new(text.into(), 3);
        (p.id, p.settled) = (format!("fe{:x}{n}", std::process::id()), true);
        let room = Arc::new(Room::new(p, channel().0, || {}));
        room.edit(|p| { p.settled = false; p.tell("user", "", text) });
        let a = crate::engine::chat::reply(&ai, &room, &Stop::default(), false);
        println!("#{n} chat: {:?}", a.as_ref().map(|a| (a.geometry, a.text.clone())));
        room.edit(|p| { p.settled = true; p.until = usize::from(kind == 0) });
        let t = std::time::Instant::now();
        let r = Run { ais: ai, down: Default::default(), room, stop: Stop::default(), mail: Mail::default(), next: Default::default() };
        r.go();
        let p = r.get();
        println!("#{n} {:?}, step {}, error {:?}, token {}\n{}", t.elapsed(), p.stage, p.error, p.spent.say(), p.log.iter().map(|l| format!("  [{} · {}] {}\n", l.who, l.kind, cut(&l.text.replace('\n', " / "), 900))).collect::<String>());
        println!("{}\n{:?}\n{:?}\n{:?}\n", p.geo.iter().map(|g| format!("{} ⊢ {} [{} steps]\n", g.state, g.goal, g.rows.len())).collect::<String>(), p.text.subtitle, p.text.cards, p.text.proof);
        p.delete();
        assert!(a.unwrap().geometry == Some(kind > 0) && p.error.is_empty() && p.geo.len() >= kind.min(1) && (kind == 0 || p.solved()), "#{n}");
    }); });
}
#[test] #[ignore] fn real_denial() {
    let test = |claim: &str, body: &str| {
        let code = format!("theorem goal {claim} := by\n  sorry");
        let c = lean::check(&denial(&code, "goal", body), true, &|| false).unwrap();
        match (c.ok, &c.raw) { (true, Some(r)) => denied(r), _ => Err(c.say(400)) }
    };
    let sums = "(x y : ℝ) (h : 0 < x) : x < x + y";
    assert_eq!(test(sums, "intro h\nhave := h 1 (-1) one_pos\nnorm_num at this"), Ok(()));
    assert!(test(sums, "sorry").is_err() && test("(x : ℝ) : 0 ≤ x ^ 2", "intro h\nhave := h 1\nnorm_num at this").is_err());
}
#[test] #[ignore] fn real_plan() {
    let input = "Let ABC be an equilateral triangle. Points A1, B1, C1 lie inside triangle ABC such that BA1 = A1C, CB1 = B1A, AC1 = C1B and ∠BA1C + ∠CB1A + ∠AC1B = 480°. Let A2 be the intersection of BC1 and CB1, B2 the intersection of CA1 and AC1, C2 the intersection of AB1 and BA1. Prove that if triangle A1B1C1 is scalene, then the circumcircles of triangles AA1A2, BB1B2, CC1C2 all pass through two common points.";
    let state = "a b c = ieq_triangle a b c; a1 = on_bline a1 b c; b1 = on_bline b1 c a; p = on_aline p a a1 c b a1; c1 = on_bline c1 a b, on_aline c1 a p a c b1; a2 = intersection_ll a2 b c1 c b1; b2 = intersection_ll b2 c a1 a c1; c2 = intersection_ll c2 a b1 b a1; x = on_circum x a a1 a2, on_circum x b b1 b2 ? cyclic c c1 c2 x";
    let stop = Stop::default();
    let g = geo::read(&format!("<geo>{state}</geo><where>\ninside a1 a b c\ninside b1 a b c\ninside c1 a b c\nangle b a1 c + c b1 a + a c1 b = 480\ndiffer a1 b1 b1 c1\ndiffer b1 c1 c1 a1\ndiffer c1 a1 a1 b1\n</where>"), &stop).unwrap().remove(0);
    let ai = Ai::all(&crate::obj! {});
    let room = Arc::new(Room::new(Project::new(input.into(), 3), channel().0, || {}));
    let r = Run { ais: ai, down: Default::default(), room, stop: stop.clone(), mail: Mail::default(), next: Default::default() };
    let t = std::time::Instant::now();
    let q = r.press(r.deep(), "Planner", prompts::STEPS, &prompts::steps(input, &g.state, &g.place.join("\n"), &geo::words()), "medium", 3, &|s| geo::plan(s, &g, &stop));
    println!("{:?} token {}", t.elapsed(), r.get().spent.say());
    for l in &r.get().log { println!("[{} · {}] {}\n", l.who, l.kind, l.text) }
    r.get().delete();
    println!("KẾT QUẢ {:?}", q.map(|q| q.map(|q| (q.checked, q.extra))));
}
fn stuck(ais: Vec<Arc<Ai>>, n: usize) -> Run {
    let mut p = Project::new("Let ABC be a triangle with incentre I and nine-point centre N. Prove that the nine-point circle is tangent to the incircle.".into(), 3);
    let state = "a b c = triangle a b c ? cong a b a c";
    p.geo = vec![crate::engine::project::Part { state: state.into(), goal: "AB = AC".into(), ..Default::default() }];
    (p.id, p.settled, p.geometry, p.stage) = (format!("fa{:x}{n}", std::process::id()), true, Some(true), 1);
    let r = Run { ais, down: Default::default(), room: Arc::new(Room::new(p, channel().0, || {})), stop: Stop::default(), mail: Mail::default(), next: Default::default() };
    r.prove().unwrap();
    let p = r.get();
    assert!(p.geo.is_empty() && p.geometry == Some(false) && p.stage == 0 && p.log.iter().any(|l| l.text.starts_with("NO_PROOF|")), "{:?}", p.log);
    r
}
#[test] fn stuck_geometry_goes_to_lean() { stuck(vec![gpt(&crate::obj! {})], 0).get().delete() }
#[test] #[ignore] fn real_geometry_falls_back() {
    let r = stuck(Ai::all(&crate::obj! { "cli" => "claude", "model" => "opus" }), 1);
    r.edit(|p| p.until = 1);
    r.go();
    let p = r.get();
    p.delete();
    assert!(p.stage == 1 && p.error.is_empty() && p.claim.contains("theorem goal"), "{} {}", p.error, p.claim);
}
#[test] #[ignore] fn real_chain() {
    let code = std::env::var("CHAIN").ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or("theorem goal {X Y : Type*} [TopologicalSpace X] [TopologicalSpace Y] (f : X → Y) (s t u : Set X) (hs : IsClosed s) (ht : IsClosed t) (hu : IsClosed u) (h1 : ContinuousOn f s) (h2 : ContinuousOn f t) (h3 : ContinuousOn f u) : ContinuousOn f (s ∪ t ∪ u) := by sorry".into());
    let mut p = Project::new("chain".into(), 3);
    (p.id, p.pasted, p.code) = (format!("fc{:x}", std::process::id()), true, code.trim().into());
    p.goal = code.split_whitespace().nth(1).unwrap().into();
    let r = Run { ais: vec![], down: Default::default(), room: Arc::new(Room::new(p, channel().0, || {})), stop: Stop::default(), mail: Mail::default(), next: Default::default() };
    let t = std::time::Instant::now();
    r.auto(true).unwrap();
    let p = r.get();
    println!("{:?}\n{}", t.elapsed(), p.code);
    for l in &p.log { println!("[{} · {}] {}", l.who, l.kind, cut(&l.text, 400)) }
    let left = r.holes().unwrap();
    for n in &left { println!("## {n}\n{}", std::fs::read_to_string(r.cuts(n)).unwrap_or_default()) }
    p.delete();
    assert!(std::env::var("CHAIN").is_ok() || left.is_empty(), "{left:?}");
}
