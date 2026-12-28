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
    assert!(Slot::new(SRC, &r, "khong").is_err());
}

/// Cổng AI giả cho Codex thật trên máy: `answer` nhận lời dặn (`instructions`) và các lượt (`input`), trả lời văn. Trong đó có `@done`, `@lean` thì thành một lần gọi công cụ.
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
        // Cổng thật cũng bị hỏi danh sách mô hình; ở đây chỉ trả lời câu hỏi có thân.
        let Some(v) = parse(&body) else { let _ = write!(s, "HTTP/1.1 404 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"); return };
        let words = |i: &V| i.get("content").list().iter().map(|c| c.s("text")).collect::<String>();
        let input = v.get("input").list();
        let all = input.iter().filter(|i| i.s("role") == "user").map(words).last().unwrap_or_default();
        let (sys, ask) = all.split_once("\n\n---\n\n").unwrap_or(("", &all));
        // Kết quả công cụ là các lượt sau của người dùng.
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
fn gpt(cfg: &V) -> Arc<Ai> { Ai::all(cfg)[0].clone() }
/// Chạy một bài với AI giả, trả về bài lúc dừng.
fn drive(mut p: Project, answer: impl Fn(&V) -> String + Send + Sync + 'static) -> Project {
    let cfg = crate::obj! { "base" => fake(answer), "key" => crate::engine::store::Secret::new("khoa-thu".into()).lock().unwrap() };
    let (out, _rx) = channel();
    static N: AtomicUsize = AtomicUsize::new(1);
    p.id = format!("fee{:x}{:x}", std::process::id(), N.fetch_add(1, SeqCst));
    p.delete();
    let r = Run { ais: vec![gpt(&cfg), gpt(&cfg)], down: Default::default(), room: Arc::new(Room::new(p, out, || {})), stop: Stop::default(), mail: Mail::default() };
    let t = std::time::Instant::now();
    r.go();
    let p = r.get();
    println!("{:?}, bước {}, lỗi: {:?}", t.elapsed(), p.stage, p.error);
    for l in &p.log { println!("  [{} · {}] {}", l.who, l.kind, cut(&l.text.replace('\n', " / "), 170)) }
    println!("{}", p.code);
    p.delete();
    p
}
/// Lượt nói cuối của người dùng và số lượt mô hình đã nói.
pub fn last(v: &V) -> (String, usize) { let l = v.get("input").list(); (l.last().unwrap().s("content").into(), l.iter().filter(|t| t.s("role") == "assistant").count()) }
pub const EVEN: &str = "/-- Số chẵn. -/\ndef Chan (n : Nat) : Prop := ∃ k, n = 2 * k\n\ntheorem goal (a b : Nat) (ha : Chan a) (hb : Chan b) : Chan (a + b)";
pub const GOAL: &str = "theorem goal (a b : Nat) (ha : Chan a) (hb : Chan b) : Chan (a + b)";
pub const TOLD: &str = "<title>Tổng hai số chẵn</title><abstract>Là số chẵn.</abstract><problem>Cho a, b chẵn.</problem><theorem>Số a + b [[Chan|chẵn]].</theorem><def name=\"Chan\" title=\"Số chẵn\">Số n = 2k.</def><proof>Theo [[h2|bổ đề]] và [[khong|chỗ không có]].</proof>";

#[test] fn reads_replies() {
    let d = "/-- a := b -/\n@[simp] theorem x.y (f : Nat := 3) {n : ℝ} : n / 2 ≤ n := by\n  simp";
    let h = head(d).unwrap();
    assert!(h.says == " (f : Nat := 3) {n : ℝ} : n / 2 ≤ n" && fit(d, "by\n  intro x\n  · simp\n    omega").unwrap().ends_with("≤ n := by\n  intro x\n  · simp\n    omega"));
    assert_eq!(fit("open Real in\nlemma a : 1 = 1 := sorry", "exact rfl").unwrap(), "open Real in\nlemma a : 1 = 1 := by\n  exact rfl");
    assert!(head("open Real in\nlemma a : 1 = 1 := sorry").unwrap().pre == "open Real in\n" && head("def a := 1").is_none());
    assert_eq!(indent("simp\n    omega\n  ring"), "  simp\n      omega\n    ring");
    assert!(tactics(" (x y : ℝ) : x / y ≤ 1").iter().any(|t| t.contains("sq_nonneg (x - y)")) && tactics(" : 1 = 1").last().unwrap() == "plausible");
    let t = read(TOLD, "goal");
    assert!(t.title == "Tổng hai số chẵn" && t.cards.len() == 2 && t.cards[0].name == "Chan" && t.cards[1].name == "goal" && t.proof[0].text.starts_with("Theo"));
    assert_eq!(read(&super::write(&t, "goal"), "goal"), t);
    assert!(read("Chỉ có lời giải.", "goal").proof[0].text == "Chỉ có lời giải." && tags("<proof name=\"a\">x</proof> <proof name=\"b\">y</proof> <proof", "proof").len() == 2);
    let s = brief(SRC, &Raw::read(crate::engine::graph::tests::OUT).unwrap(), "goal");
    assert!(s.contains("theorem goal") && s.len() < SRC.len(), "{s}");
}
/// Cả dây chuyền với Lean thật và AI giả. AI giả cố tình sai vài lần: phát biểu không biên dịch được, đổi phát biểu, bỏ trống, thêm tiên đề. `cargo test whole_flow -- --ignored --nocapture`
#[test] #[ignore] fn whole_flow_solved() {
    let mut p = Project::new("Chứng minh tổng hai số chẵn là số chẵn.".into(), 3);
    p.settled = true;
    let p = drive(p, |v| {
        let (sys, (q, n)) = (v.s("instructions"), last(v));
        if sys.contains("You translate mathematics") { return if n == 0 { "<lean>\ntheorem goal : 1 = 2 := by exact foo\n</lean>".into() } else { format!("<lean>\nimport Mathlib\n-- added: a, b là số tự nhiên\n{EVEN} := by sorry\n</lean>") } }
        if sys.contains("You solve mathematics") { return format!("{TOLD}<lean>\n{}\n</lean>", match n {
            0 => "theorem goal (a b : Nat) (ha : Chan a) : Chan (a + a) := ⟨a, by omega⟩".into(),
            1 => format!("theorem h9 (k : Nat) : k = k := by sorry\n{GOAL} := by sorry"),
            2 => format!("axiom cheat : False\n{GOAL} := cheat.elim"),
            _ => format!("theorem h1 (k l : Nat) : 2 * k + 2 * l = 2 * (k + l) := by sorry\ntheorem h2 (x y : Nat) : 2 * x + 2 * y = 2 * (x + y) := by sorry\ntheorem ba (n : Nat) (h : Chan n) : Chan (n + n + n) := by sorry\ntheorem thua : 1 = 1 := rfl\n{GOAL} := by\n  have _ := ba a ha\n  obtain ⟨k, rfl⟩ := ha\n  obtain ⟨l, rfl⟩ := hb\n  have h0 := h1 0 0\n  exact ⟨k + l, h2 k l⟩") }) }
        assert!(sys.contains("You prove small"), "không được hỏi: {sys}");
        assert!(q.contains("ba") && !q.contains("Prove these: h1"));
        if n == 0 { "<proof name=\"ba\">\nexact foo\n</proof>".into() } else { assert!(q.contains("foo")); "<proof name=\"ba\">\nobtain ⟨k, rfl⟩ := h\nexact ⟨3 * k, by omega⟩\n</proof>".into() }
    });
    assert!(p.stage == STAGES && p.error.is_empty() && p.graph.solved() && p.issues == ["a, b là số tự nhiên"] && p.checked, "{}", p.error);
    assert!(p.claim.contains("(hb : Chan b)") && !p.code.contains("cheat") && !p.code.contains("thua") && p.after < p.before, "{} → {}", p.before, p.after);
    assert!(p.title == "Tổng hai số chẵn" && p.text.cards.len() == 2 && p.text.proof[0].text.ends_with("và chỗ không có."), "{:?}", p.text);
}
/// Bổ đề sai bị Lean bắt bằng phản ví dụ thì khung được lập lại; bổ đề kẹt thì tách nhỏ tiếp rồi quay lên.
#[test] #[ignore] fn whole_flow_split() {
    let mut p = Project::new("Tổng hai số chẵn là số chẵn, lần hai.".into(), 3);
    (p.settled, p.stage, p.goal, p.checked) = (true, 1, "goal".into(), true);
    (p.claim, p.code) = (format!("{EVEN} := by sorry"), format!("{EVEN} := by sorry"));
    let p = drive(p, |v| {
        let (sys, (q, _)) = (v.s("instructions"), last(v));
        let first = v.get("input").list()[0].s("content").to_string();
        if sys.contains("You solve mathematics") {
            let sorry = |s: &str| format!("<lean>\n{s} := by sorry\n\n");
            let end = "  obtain ⟨k, rfl⟩ := ha\n  obtain ⟨l, rfl⟩ := hb\n";
            return if first.contains("First prove `de_1`") { format!("{}theorem de_1 (k l : Nat) : Chan (2 * k + 2 * l) := ⟨k + l, phu k l⟩\n</lean>", sorry("theorem phu (k l : Nat) : 2 * k + 2 * l = 2 * (k + l)")) }
            else if first.contains("are false") { assert!(first.contains("de_sai")); format!("{TOLD}{}{GOAL} := by\n{end}  exact de_1 k l\n</lean>", sorry("theorem de_1 (k l : Nat) : Chan (2 * k + 2 * l)")) }
            else { format!("{TOLD}{}{GOAL} := by\n  have _ := de_sai 1\n{end}  exact ⟨k + l, by omega⟩\n</lean>", sorry("theorem de_sai (n : Nat) : n < 5")) }
        }
        assert!(sys.contains("You prove small"), "không được hỏi: {sys}");
        assert!(!q.contains("de_sai")); "Bí.".into()
    });
    assert!(p.stage == STAGES && p.error.is_empty() && p.graph.solved() && !p.code.contains("de_sai"), "{}", p.error);
    assert!(p.log.iter().any(|l| l.kind == "wrong") && p.text.proof.len() == 1);
}
/// Đưa thẳng một chứng minh có sẵn vào bước rút gọn: không gọi AI viết Lean lần nào, chỉ nhờ đối chiếu phát biểu với đề.
#[test] #[ignore] fn whole_flow_fed() {
    let done = format!("{EVEN} := by\n  obtain ⟨k, rfl⟩ := ha\n  obtain ⟨l, rfl⟩ := hb\n  exact ⟨k + l, by omega⟩");
    let mut p = Project::new("Tổng hai số chẵn là số chẵn.".into(), 3);
    p.settled = true;
    // Bước cuối không nhận bài còn bỏ trống; phát biểu đã chốt thì không đổi được.
    assert!(feed(&mut p, 4, &format!("{EVEN} := by sorry"), "").unwrap_err().contains("goal") && feed(&mut p, 1, "theorem goal : foo := rfl", "").is_err() && p.claim.is_empty());
    feed(&mut p, 4, &done, "Lời của tôi.").unwrap();
    assert!(p.stage == 4 && p.claim.contains("sorry") && p.claim.contains("def Chan") && !p.checked);
    assert!(feed(&mut p, 4, "theorem goal : 1 = 1 := rfl", "").is_err() && p.code == done);
    let mut q = p.clone(); q.until = 5;
    assert_eq!(drive(q, |_| panic!()).stage, 5);
    let p = drive(p, |v| { assert!(v.s("instructions").contains("strict, fast examiner")); "{\"says\": \"đúng\", \"ok\": true, \"issues\": []}".into() });
    assert!(p.stage == STAGES && p.graph.solved() && p.checked && p.text.proof[0].text == "Lời của tôi.", "{}", p.error);
}
/// Cần Codex thật; máy chưa cài (như máy build của GitHub) thì bỏ qua.
#[test] fn no_key_is_a_clear_error() { if crate::engine::proc::which("codex").is_none() { return } assert_eq!(gpt(&crate::obj! { "base" => "https://a.b" }).ask("", &[user("x")], "low", &Stop::default()).unwrap_err(), "NO_KEY") }
/// Chat với AI giả, qua Codex thật (máy chưa cài thì bỏ qua): thiếu dữ kiện thì hỏi lại, đủ rồi thì tự chốt đề; lần sau AI thấy cả cuộc nói chuyện.
#[test] fn chat_settles_when_ready() {
    if crate::engine::proc::which("codex").is_none() { return }
    let at = fake(|v| { let (q, n) = last(v); assert!(q.contains("<state>")); if n == 0 { "Trên tập số nào?".into() } else { assert!(q.contains("Số thực")); "Rõ rồi.\n@solve\nChứng minh x = x với mọi số thực x.\n@end".into() } });
    let ais = [gpt(&crate::obj! { "base" => at, "key" => crate::engine::store::Secret::new("khoa-thu".into()).lock().unwrap() })];
    let (out, _rx) = channel();
    let mut p = Project::with("Chứng minh x = x", 3, &[]).unwrap();
    p.id = format!("c{:x}", std::process::id());
    let room = Room::new(p, out, || {});
    let ask = || crate::engine::chat::reply(&ais, &room, &Stop::default(), false).unwrap();
    let a = ask();
    assert!(a.solve.is_none() && a.text == "Trên tập số nào?");
    room.edit(|p| { p.tell("ai", "", &a.text); p.tell("user", "", "Số thực") });
    let a = ask();
    room.edit(|p| p.settle(&a.solve.unwrap()));
    let p = room.get();
    room.delete();
    assert!(p.settled && p.input == "Chứng minh x = x với mọi số thực x." && a.text == "Rõ rồi." && p.spent > 0);
}
/// Một bài thật với agent và khoá đã đặt trong app, lời giải lưu vào danh sách của app: `MATH_PROBLEM="…" cargo test real_problem -- --ignored --nocapture`
#[test] #[ignore] fn real_problem() {
    let (out, _rx) = channel();
    let mut p = Project::new(std::env::var("MATH_PROBLEM").unwrap(), 3);
    p.settled = true;
    let ais = Ai::all(&crate::engine::store::load("ai.json"));
    println!("bài {}, {} agent", p.id, ais.len());
    let r = Run { ais, down: Default::default(), room: Arc::new(Room::new(p, out, || {})), stop: Stop::default(), mail: Mail::default() };
    let t = std::time::Instant::now();
    r.go();
    let p = r.get();
    p.save().unwrap();
    println!("{:?}, bước {}, đã chứng minh: {}, token {} → {}, lỗi: {:?}", t.elapsed(), p.stage, p.graph.solved(), p.before, p.after, p.error);
}
/// Bài thật với Claude trên máy: bài hình đi luồng hình, bài đại số quay về Lean. Mỗi đề một luồng. `cargo test real_geometry -- --ignored --nocapture`
#[test] #[ignore] fn real_geometry() {
    let all = [
        (3, "Cho tam giác ABC nhọn nội tiếp đường tròn (O), trực tâm H. Gọi D là điểm đối xứng của H qua BC. Chứng minh D nằm trên (O)."),
        (1, "Tam giác ABC cân tại A có góc A bằng 36°, đường phân giác góc B cắt AC tại D. Tính góc BDC."),
        (3, "Từ điểm A nằm ngoài đường tròn (O) kẻ hai tiếp tuyến AB, AC (B, C là tiếp điểm) và cát tuyến ADE không qua O. Gọi I là trung điểm DE. a) Chứng minh A, B, O, I, C cùng thuộc một đường tròn. b) Chứng minh AB² = AD·AE. c) Chứng minh IA là phân giác của góc BIC."),
        (2, "Let ABC be an acute-angled triangle with AB ≠ AC. The circle with diameter BC intersects the sides AB and AC at M and N respectively. Denote by O the midpoint of the side BC. The bisectors of the angles BAC and MON intersect at R. Prove that the circumcircles of the triangles BMR and CNR have a common point lying on the side BC."),
        (0, "Cho tam giác ABC có ba cạnh a, b, c. Chứng minh a² + b² + c² < 2(ab + bc + ca)."),
    ];
    std::thread::scope(|s| for (n, (kind, text)) in all.into_iter().enumerate() { s.spawn(move || {
        let ai = Ai::all(&crate::obj! { "cli" => "claude", "model" => "opus" });
        let mut p = Project::new(text.into(), 3);
        (p.id, p.settled) = (format!("fe{:x}{n}", std::process::id()), true);
        let room = Arc::new(Room::new(p, channel().0, || {}));
        // Hỏi như trong chat: AI phải tự nhận ra loại bài.
        room.edit(|p| { p.settled = false; p.tell("user", "", text) });
        let a = crate::engine::chat::reply(&ai, &room, &Stop::default(), false);
        println!("#{n} chat: {:?}", a.as_ref().map(|a| (a.geometry, a.text.clone())));
        room.edit(|p| { p.settled = true; p.until = usize::from(kind == 0) });
        let t = std::time::Instant::now();
        let r = Run { ais: ai, down: Default::default(), room, stop: Stop::default(), mail: Mail::default() };
        r.go();
        let p = r.get();
        println!("#{n} {:?}, bước {}, lỗi {:?}, token {}\n{}", t.elapsed(), p.stage, p.error, p.spent, p.log.iter().map(|l| format!("  [{} · {}] {}\n", l.who, l.kind, cut(&l.text.replace('\n', " / "), 900))).collect::<String>());
        println!("{}\n{:?}\n{:?}\n{:?}\n", p.geo.iter().map(|g| format!("{} ⊢ {} [{} bước]\n", g.state, g.goal, g.rows.len())).collect::<String>(), p.text.subtitle, p.text.cards, p.text.proof);
        p.delete();
        assert!(a.unwrap().geometry == Some(kind > 0) && p.error.is_empty() && p.geo.len() >= kind.min(1) && (kind == 0 || p.solved()), "#{n}");
    }); });
}
/// Lời "đề sai" chỉ được nhận khi Lean chứng minh được phủ định. Cần Lean, không cần AI.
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
/// AI suy luận điểm phụ cho một bài khó, bỏ qua phần tự tìm. AI chỉ thấy đề và bản dịch. `cargo test real_plan -- --ignored --nocapture`
#[test] #[ignore] fn real_plan() {
    let input = "Cho tam giác đều ABC. Các điểm A1, B1, C1 nằm bên trong tam giác ABC sao cho BA1 = A1C, CB1 = B1A, AC1 = C1B và ∠BA1C + ∠CB1A + ∠AC1B = 480°. Gọi A2 là giao điểm của BC1 và CB1, B2 là giao điểm của CA1 và AC1, C2 là giao điểm của AB1 và BA1. Chứng minh rằng nếu tam giác A1B1C1 không có hai cạnh nào bằng nhau thì các đường tròn ngoại tiếp của các tam giác AA1A2, BB1B2, CC1C2 cùng đi qua hai điểm chung.";
    let state = "a b c = ieq_triangle a b c; a1 = on_bline a1 b c; b1 = on_bline b1 c a; p = on_aline p a a1 c b a1; c1 = on_bline c1 a b, on_aline c1 a p a c b1; a2 = intersection_ll a2 b c1 c b1; b2 = intersection_ll b2 c a1 a c1; c2 = intersection_ll c2 a b1 b a1; x = on_circum x a a1 a2, on_circum x b b1 b2 ? cyclic c c1 c2 x";
    let stop = Stop::default();
    let g = geo::read(&format!("<geo>{state}</geo><where>\ninside a1 a b c\ninside b1 a b c\ninside c1 a b c\nangle b a1 c + c b1 a + a c1 b = 480\ndiffer a1 b1 b1 c1\ndiffer b1 c1 c1 a1\ndiffer c1 a1 a1 b1\n</where>"), &stop).unwrap().remove(0);
    let ai = Ai::all(&crate::obj! {});
    let room = Arc::new(Room::new(Project::new(input.into(), 3), channel().0, || {}));
    let r = Run { ais: ai, down: Default::default(), room, stop: stop.clone(), mail: Mail::default() };
    let t = std::time::Instant::now();
    let q = r.press(r.deep(), "Planner", prompts::STEPS, &prompts::steps(input, &g.state, &g.place.join("\n"), &geo::words()), "medium", 3, &|s| geo::plan(s, &g, &stop));
    println!("{:?} token {}", t.elapsed(), r.get().spent);
    for l in &r.get().log { println!("[{} · {}] {}\n", l.who, l.kind, l.text) }
    // Phòng của bài tự lưu, nên phải xoá để không lẫn vào danh sách của người dùng.
    r.get().delete();
    println!("KẾT QUẢ {:?}", q.map(|q| q.map(|q| (q.checked, q.extra))));
}
/// Bộ giải hình bó tay (ở đây là một điều sai) thì bài về bước đầu, đi luồng Lean.
fn stuck(ais: Vec<Arc<Ai>>, n: usize) -> Run {
    let mut p = Project::new("Cho tam giác ABC có tâm nội tiếp I, tâm đường tròn chín điểm N. Chứng minh đường tròn chín điểm tiếp xúc với đường tròn nội tiếp.".into(), 3);
    let state = "a b c = triangle a b c ? cong a b a c";
    p.geo = vec![crate::engine::project::Part { state: state.into(), goal: "AB = AC".into(), ..Default::default() }];
    (p.id, p.settled, p.geometry, p.stage) = (format!("fa{:x}{n}", std::process::id()), true, Some(true), 1);
    let r = Run { ais, down: Default::default(), room: Arc::new(Room::new(p, channel().0, || {})), stop: Stop::default(), mail: Mail::default() };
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
