//! Luồng riêng của bài hình: nối app với bộ giải `porism`. AI chỉ dịch đề sang ngôn ngữ dựng hình; máy vẽ thử, tìm chứng minh, rồi một bộ kiểm độc lập soát lại từng suy luận. Không cần Lean.
use super::{ai::Stop, place::{self, Rule}, project::{Dot, Mark, Part, Row}};
use porism::{check, defs::DEFINITIONS, engine::{api::{self, Answer}, problem::Vec2, search::Options}, json, language::Problem, show::{draw, prose, Proof}};
use std::sync::Arc;

/// Cạnh của khung chứa hình; giao diện tự phóng theo chỗ có.
pub const SIDE: f32 = 400.0;
/// Máy tự quét từ dưới lên: số điểm phụ mỗi lần thử, và số giây; ra là dừng. Hết nấc cuối thì mới nhờ AI đoán điểm phụ.
#[cfg(not(test))] pub const STEPS: [(usize, f64); 9] = [(4, 5.0), (5, 5.0), (6, 5.0), (7, 5.0), (8, 5.0), (9, 8.0), (10, 10.0), (11, 15.0), (12, 40.0)];
#[cfg(test)] pub const STEPS: [(usize, f64); 3] = [(4, 4.0), (8, 2.0), (12, 2.0)];
/// Nấc dùng khi đã có điểm phụ của AI.
const NEAR: (usize, f64) = (4, 20.0);

/// Mọi phép dựng, để đưa vào lời dặn.
pub fn words() -> String { DEFINITIONS.iter().map(|d| format!("{} = {} {}{}{}\n", d.made, d.name, d.params, if d.facts.is_empty() { "" } else { " : " }, d.facts)).collect() }
/// `points` điểm phụ mỗi lần thử, tìm trong `seconds` giây; 0 giây là chỉ suy từ hình có sẵn. `at` là chỗ các điểm của đề, điểm thêm sau thì máy tự đặt.
fn run(text: &str, (points, seconds): (usize, f64), ideas: Vec<String>, at: &[[f64; 2]], draft: bool, stop: &Stop) -> Result<Answer, String> {
    let (s, cores) = (stop.clone(), std::thread::available_parallelism().map_or(4, |n| n.get()));
    let picture = if at.is_empty() { None } else { let n = Problem::parse(text)?.points.len(); Some((0..n).map(|i| at.get(i).map_or(Vec2 { x: f64::NAN, y: f64::NAN }, |a| Vec2 { x: a[0], y: a[1] })).collect()) };
    // Chừa hai nhân cho phần còn lại của máy.
    api::solve("", text, &Options { rules: 3, points, contest: 64, forget: false, attempts: if seconds > 0.0 { 1 << 40 } else { 0 }, seconds, stop: Some(Arc::new(move || s.on())), threads: cores.saturating_sub(2).max(1), seed: 1, ideas, picture }, if draft { 4 } else { 0 })
}
/// Đọc câu trả lời của AI: `<geo>` mỗi ý một dòng, `<where>` các điều kiện vị trí. `<no>` thì không có ý nào. Hình vẽ thử không ra, hoặc điều phải chứng minh sai trên hình, thì báo lại để AI sửa.
pub fn read(s: &str, stop: &Stop) -> Result<Vec<Part>, String> {
    let part = |k: &str| s.split_once(&format!("<{k}>")).and_then(|x| x.1.split_once(&format!("</{k}>"))).map(|x| x.0);
    let lines = |s: &str| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect::<Vec<_>>();
    let Some(geo) = part("geo") else { return if part("no").is_some() { Ok(vec![]) } else { Err("your answer has neither a <geo> nor a <no> part".into()) } };
    let (list, place) = (lines(geo), lines(part("where").unwrap_or("")));
    if list.is_empty() { return Err("the <geo> part is empty".into()) }
    let rules = place.iter().map(|l| Rule::read(l)).collect::<Result<Vec<_>, _>>()?;
    let all = list.iter().map(|s| Problem::parse(s).map_err(|e| format!("{s}\n{e}"))).collect::<Result<Vec<_>, _>>()?;
    if let Some(r) = rules.iter().find(|r| !all.iter().any(|p| r.fits(p))) { return Err(format!("<where> `{}`: no statement has all these points", r.text)) }
    // Các ý chung một đề thì dùng chung một hình.
    let mut seen: Vec<(String, Vec<[f64; 2]>)> = vec![];
    list.into_iter().map(|state| {
        let p = Problem::parse(&state).map_err(|e| format!("{state}\n{e}"))?;
        let Some(goal) = &p.goal else { return Err(format!("{state}\nthere is no goal after `?`")) };
        match run(&state, (4, 0.0), vec![], &[], false, stop).map_err(|e| format!("{state}\n{e}"))?.status {
            "false" => return Err(format!("{state}\nThe goal is false on a diagram of this figure. Look for a missing hypothesis, a wrong order of points in an angle, or a wrong value (for a directed angle also try 180 minus it). If the claim of the problem itself is false or needs a condition you cannot express, reply with <no>.")),
            "no diagram" => return Err(format!("{state}\nNo diagram of this figure was found. Some construction contradicts the others, or a point has more than two conditions.")),
            _ => {}
        }
        let own: Vec<Rule> = rules.iter().filter(|r| r.fits(&p)).cloned().collect();
        let head = state.split('?').next().unwrap_or("").trim().to_string();
        let at = match seen.iter().find(|x| x.0 == head) { Some(x) => x.1.clone(), None => place::fit(&state, &own, stop).map_err(|e| format!("{state}\n{e}\nEither a condition is wrong, or the construction does not say what the problem says."))? };
        let bad = place::wrong(&p, &own, &p.points.iter().cloned().zip(at.iter().copied()).collect::<Vec<_>>());
        if !bad.is_empty() { return Err(format!("{state}\nOn a diagram that satisfies the construction and <where>, this is false: {}", bad.join("; "))) }
        seen.push((head, at.clone()));
        let mut given: Vec<String> = vec![];
        for f in p.facts() { let s = prose::hypothesis(&f); if !given.contains(&s) { given.push(s) } }
        for r in own.iter().filter(|r| !r.claim) { given.push(r.say()) }
        Ok(Part { given, goal: if goal.predicate == "cyclic" { format!("{} on a circle", goal.args.iter().map(|x| prose::point(x)).collect::<Vec<_>>().join(", ")) } else { prose::hypothesis(goal) }, place: own.iter().map(|r| r.text.clone()).collect(), at, state, ..Default::default() })
    }).collect()
}
fn mark(m: &draw::Mark) -> Mark { Mark { look: m.look, at: m.at.iter().map(|x| *x as f32).collect() } }
/// Tìm chứng minh cho một ý. `Ok(false)` là chưa tìm ra. Chứng minh chỉ được nhận khi bộ kiểm độc lập đồng ý.
pub fn prove(p: &mut Part, step: (usize, f64), stop: &Stop) -> Result<bool, String> {
    let r = run(&p.state, step, p.hints.clone(), &p.at, true, stop)?;
    let Some(text) = r.proof else { return Ok(false) };
    let j = json::parse(&text)?;
    let ok = check::check(&j, Some(&p.state), 1)?;
    let mut proof = Proof::read(&j).ok_or("CRASH")?;
    let problem = Problem::parse(&proof.problem)?;
    // Chứng minh chỉ chắc chắn cho thế hình của nó, nên hình ấy phải đúng là hình của đề. Hình cho người đọc cũng là hình ấy.
    let rules = p.place.iter().map(|l| Rule::read(l)).collect::<Result<Vec<_>, _>>()?;
    let bad = place::wrong(&Problem::parse(&p.state)?, &rules, &proof.points);
    if !bad.is_empty() { return Err(format!("the proof is about another figure: {}", bad.join("; "))) }
    draw::upright(&mut proof.points, &problem);
    let new: Vec<String> = r.auxiliary.iter().flat_map(|c| c.split('=').next().unwrap_or("").split_whitespace()).map(String::from).collect();
    let o = draw::outline(&proof, &new, SIDE as f64)?;
    let two = |a: [f64; 2]| [a[0] as f32, a[1] as f32];
    p.dots = o.dots.iter().map(|d| Dot { name: d.name.clone(), at: two(d.at), tag: two(d.tag), new: d.invented }).collect();
    p.marks = o.marks.iter().map(mark).collect();
    p.extra = problem.clauses.iter().filter(|c| c.points.iter().any(|x| new.contains(x))).map(|c| (c.points.iter().map(|x| prose::point(x)).collect::<Vec<_>>().join(", "), c.facts().iter().map(prose::hypothesis).collect::<Vec<_>>().join("; "))).collect();
    p.rows = prose::lines(&proof).into_iter().map(|r| Row { marks: r.step.and_then(|i| o.steps.get(i)).map_or(vec![], |l| l.iter().map(mark).collect()), no: r.number, claim: r.claim, rule: r.rule, uses: r.uses }).collect();
    // Điều kiện của điểm phụ là do máy dựng, không phải đề cho.
    for r in &mut p.rows { if r.rule == "given" && p.extra.iter().any(|e| e.1.split("; ").any(|f| f == r.claim)) { r.rule = "made".into() } }
    (p.checked, p.hints) = (ok.hypotheses + ok.deductions, vec![]);
    Ok(true)
}
/// Thử các điểm phụ AI đoán: mỗi dòng trong `<steps>` là điểm thêm vào, và ở lượt sau có thể kèm `?` với một điều cần máy đo thử. Chứng minh là việc của máy. Chưa được thì trả lại kết quả từng dòng để AI đoán tiếp.
pub fn plan(s: &str, p: &Part, stop: &Stop) -> Result<Part, String> {
    let steps = s.split_once("<steps>").and_then(|x| x.1.split_once("</steps>")).ok_or("your answer has no <steps> part")?.0;
    let (head, goal) = p.state.split_once('?').ok_or("CRASH")?;
    let (mut all, mut told): (Vec<String>, String) = (vec![], String::new());
    let text = |all: &[String], goal: &str| format!("{} ? {}", std::iter::once(head.trim()).chain(all.iter().map(|s| &**s)).collect::<Vec<_>>().join("; "), goal.trim());
    for l in steps.lines().map(str::trim).filter(|l| !l.is_empty()).take(40) {
        if stop.on() { return Err("STOPPED".into()) }
        let (new, claim) = l.split_once('?').map_or((l, ""), |x| (x.0, x.1.trim()));
        let kept = all.len();
        all.extend(new.split(';').map(str::trim).filter(|c| !c.is_empty()).map(String::from));
        // Không có điều phải chứng minh thì chỉ xem có dựng được không.
        let t = if claim.is_empty() { text(&all, "").trim_end_matches([' ', '?']).to_string() } else { text(&all, claim) };
        let says = match Problem::parse(&t) {
            Err(e) => { all.truncate(kept); format!("not read, its points were dropped: {e}") }
            Ok(_) if claim.is_empty() => match place::fit(&t, &[], stop) { Ok(_) => "points added".into(), Err(e) => { all.truncate(kept); format!("its points were dropped: {e}") } },
            Ok(_) => { let r = run(&t, (4, 4.0), vec![], &p.at, false, stop)?; match r.status {
                "proved" => { let n = r.auxiliary.len(); all.extend(r.auxiliary); if n == 0 { "true, and the prover proves it".into() } else { format!("true, and the prover proves it with {n} more points of its own") } }
                "false" => "FALSE on the diagram".into(),
                "no diagram" => { all.truncate(kept); "its points cannot be constructed and were dropped".into() }
                _ => "true on the diagram, but the prover does not reach it".into(),
            } }
        };
        told += &format!("{l}\n    -> {says}\n");
    }
    if all.is_empty() { return Err(format!("{told}No point was added, and without new points the prover has already failed.")) }
    let r = run(&text(&all, goal), NEAR, vec![], &p.at, false, stop)?;
    if r.status == "proved" {
        all.extend(r.auxiliary);
        let mut q = Part { hints: vec![all.join("; ")], ..p.clone() };
        if prove(&mut q, NEAR, stop)? { return Ok(q) }
    }
    Err(format!("What the prover says about your points:\n{told}The goal itself: not reached from all these points together, even with a few more. Some points are still missing. Send the full list again with more points, or with others. To have a fact tested, write it after the points of a line, for example `d = midpoint d b c ? cyclic a b d e` (also coll, para, perp, cong a b c d; eqangle and eqratio with 8 points; simtri a b c d e f)."))
}
/// Các chứng minh viết ra chữ, để AI kể lại.
pub fn script(l: &[Part]) -> String {
    l.iter().enumerate().map(|(i, p)| {
        let mut o = format!("Part {}\nfigure: {}\ngiven: {}\n", i + 1, p.state, p.given.join("; "));
        for (n, s) in &p.extra { o += &format!("auxiliary point {n}: {s}\n") }
        for r in &p.rows { o += &format!("({}) {}   [{}{}{}]\n", r.no, r.claim, if r.rule == "made" { "by construction of the auxiliary point" } else { prose::rule(&r.rule) }, if r.uses.is_empty() { "" } else { ": " }, r.uses) }
        o
    }).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
pub mod tests { use super::*;
    pub const IMO: &str = "c a b = r_triangle c a b; d = foot d c a b; x = on_line x c d; k = on_line k a x, on_circle k b c; l = on_line l b x, on_circle l a c; m = on_line m a l, on_line m b k ? cong m k m l";
    #[test] fn proves_and_draws() {
        let stop = Stop::default();
        let mut l = read(&format!("Đây:\n<geo>\na b c = triangle a b c; h = on_tline h b a c, on_tline h c a b ? perp a h b c\n{IMO}\n</geo>\n<where>\norder c x d\norder a k x\norder b l x\n</where>"), &stop).unwrap();
        assert!(l.len() == 2 && l[0].given == ["BH ⟂ AC", "CH ⟂ AB"] && l[0].goal == "AH ⟂ BC" && l[0].checked == 0, "{:?} {}", l[0].given, l[0].goal);
        for p in &mut l {
            assert!(prove(p, STEPS[0], &stop).unwrap() && p.checked > 0 && p.hints.is_empty() && p.rows.last().unwrap().rule == "goal");
            for w in ["AXK", "CXD"] { let at = |c: char| p.dots.iter().find(|d| d.name == c.to_string()).map(|d| d.at); if p.state.contains("r_triangle") { let v: Vec<_> = w.chars().map(|c| at(c).unwrap()).collect(); let d = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]); let k = if w == "AXK" { [0, 2, 1] } else { [0, 1, 2] }; assert!(d(v[k[0]], v[k[1]]) + d(v[k[1]], v[k[2]]) < d(v[k[0]], v[k[2]]) + 0.5, "{w} sai thứ tự") } }
            assert!(p.dots.iter().all(|d| d.at.iter().all(|x| (0.0..SIDE).contains(x))) && p.marks.iter().all(|m| matches!(m.at.len(), 3 | 4 | 6)));
        }
        assert!(l[0].extra.is_empty() && !l[1].extra.is_empty() && l[1].dots.iter().any(|d| d.new));
        // Tìm song song nên mỗi lần có thể ra một chứng minh khác, số dòng dựng điểm không cố định.
        assert!(script(&l).contains("auxiliary point") && l[1].rows.iter().filter(|r| r.rule == "made").count() > 0);
    }
    #[test] fn sends_mistakes_back() {
        let stop = Stop::default();
        let bad = |s: &str| read(&format!("<geo>{s}</geo>"), &stop).unwrap_err();
        assert!(read("<no>bất đẳng thức</no>", &stop).unwrap().is_empty() && read("xin chào", &stop).is_err() && bad("").contains("empty"));
        assert!(bad("a b c = triangle a b c; m = midpoint m b c ? perp a m b c").contains("false on a diagram"));
        assert!(bad("a b = segment a b; c = midpoint c a b; d = circle d a b c ? cong d a d b").contains("No diagram"));
        assert!(bad("a b c = triangle a b c").contains("no goal") && bad("a b c = tamgiac a b c ? coll a b c").contains("unknown construction"));
    }
    /// Bước của AI được kiểm từng dòng; đủ điểm thì ra chứng minh của đúng đề gốc.
    #[test] fn follows_a_plan() {
        let stop = Stop::default();
        let p = read(&format!("<geo>{IMO}</geo><where>\norder c x d\n</where>"), &stop).unwrap().remove(0);
        let e = plan("<steps>\ne = nonsense e a\n? perp a x b x\n? perp c d a b\n</steps>", &p, &stop).unwrap_err();
        assert!(e.contains("not read") && e.contains("FALSE") && e.contains("proves it") && e.contains("No point"), "{e}");
        let q = plan("<steps>\ne = reflect e c a b ? cong a e a l\n</steps>", &p, &stop).unwrap();
        assert!(q.checked > 0 && q.state == p.state && !q.extra.is_empty() && plan("x", &p, &stop).is_err());
    }
    #[test] fn stops_at_once() {
        let stop = Stop::default(); stop.now();
        // Không thêm được điểm phụ nào thì bài này chưa giải được.
        let t = std::time::Instant::now();
        assert!(!prove(&mut Part { state: IMO.into(), ..Default::default() }, STEPS[0], &stop).unwrap() && t.elapsed().as_secs() < 10);
    }
}
