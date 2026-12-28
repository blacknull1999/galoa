//! Luồng riêng của bài hình: nối app với bộ giải `porism`. AI chỉ dịch đề sang ngôn ngữ dựng hình; máy vẽ thử, tìm chứng minh, rồi một bộ kiểm độc lập soát lại từng suy luận. Không cần Lean.
use super::{ai::Stop, project::{Dot, Mark, Part, Row}};
use porism::{check, defs::DEFINITIONS, engine::{api::{self, Answer}, board::{complete, Board}, problem::Vec2, search::Options}, json, language::{Fact, Problem}, show::{draw, prose, Proof}};
use std::sync::Arc;

/// Cạnh của khung chứa hình; giao diện tự phóng theo chỗ có.
pub const SIDE: f32 = 400.0;
/// Tìm tối đa chừng này giây cho mỗi ý của bài.
const LIMIT: f64 = 120.0;

/// Mọi phép dựng, để đưa vào lời dặn.
pub fn words() -> String { DEFINITIONS.iter().map(|d| format!("{} = {} {}{}{}\n", d.made, d.name, d.params, if d.facts.is_empty() { "" } else { " : " }, d.facts)).collect() }
fn run(text: &str, attempts: u64, ideas: Vec<String>, stop: &Stop) -> Result<Answer, String> {
    let (s, cores) = (stop.clone(), std::thread::available_parallelism().map_or(4, |n| n.get()));
    // Chừa hai nhân cho phần còn lại của máy.
    api::solve("", text, &Options { rules: 3, points: 4, contest: 64, forget: false, attempts, seconds: LIMIT, stop: Some(Arc::new(move || s.on())), threads: cores.saturating_sub(2).max(1), seed: 1, ideas, picture: None }, if attempts > 0 { 4 } else { 0 })
}
/// Đọc câu trả lời của AI: `<geo>` mỗi ý một dòng, `<ideas>` điểm phụ gợi ý. `<no>` thì không có ý nào. Hình vẽ thử không ra, hoặc điều phải chứng minh sai trên hình, thì báo lại để AI sửa.
pub fn read(s: &str, stop: &Stop) -> Result<Vec<Part>, String> {
    let part = |k: &str| s.split_once(&format!("<{k}>")).and_then(|x| x.1.split_once(&format!("</{k}>"))).map(|x| x.0);
    let lines = |s: &str| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect::<Vec<_>>();
    let Some(geo) = part("geo") else { return if part("no").is_some() { Ok(vec![]) } else { Err("your answer has neither a <geo> nor a <no> part".into()) } };
    let (list, hints, order) = (lines(geo), lines(part("ideas").unwrap_or("")), lines(part("order").unwrap_or("")));
    if list.is_empty() { return Err("the <geo> part is empty".into()) }
    list.into_iter().map(|state| {
        let p = Problem::parse(&state).map_err(|e| format!("{state}\n{e}"))?;
        let Some(goal) = &p.goal else { return Err(format!("{state}\nthere is no goal after `?`")) };
        match run(&state, 0, vec![], stop).map_err(|e| format!("{state}\n{e}"))?.status {
            "false" => return Err(format!("{state}\nThe goal is false on a diagram of this figure. Look for a missing hypothesis, a wrong order of points in an angle, or a wrong value (for a directed angle also try 180 minus it). If the claim of the problem itself is false or needs a condition you cannot express, reply with <no>.")),
            "no diagram" => return Err(format!("{state}\nNo diagram of this figure was found. Some construction contradicts the others, or a point has more than two conditions.")),
            _ => {}
        }
        let mut given: Vec<String> = vec![];
        for f in p.facts() { let s = prose::hypothesis(&f); if !given.contains(&s) { given.push(s) } }
        Ok(Part { given, goal: if goal.predicate == "cyclic" { format!("{} on a circle", goal.args.iter().map(|x| prose::point(x)).collect::<Vec<_>>().join(", ")) } else { prose::hypothesis(goal) }, hints: hints.clone(), order: order.clone(), state, ..Default::default() })
    }).collect()
}
fn mark(m: &draw::Mark) -> Mark { Mark { look: m.look, at: m.at.iter().map(|x| *x as f32).collect() } }
/// Điều `f` có đúng trên hình không. Loại điều kiện không biết đo thì coi là sai.
fn holds(f: &Fact, at: &dyn Fn(&str) -> Option<Vec2>) -> bool {
    let p: Vec<Vec2> = f.args.iter().map_while(|a| at(a)).collect();
    let num = |i: usize| f.numbers.get(i).map_or(f64::NAN, |x| *x as f64);
    let d = |i: usize, j: usize| (p[i].x - p[j].x).hypot(p[i].y - p[j].y);
    let turn = |i: usize, j: usize| (p[j].y - p[i].y).atan2(p[j].x - p[i].x);
    let (none, right) = (|x: f64| x.sin().abs() < 1e-6, std::f64::consts::FRAC_PI_2);
    let same = |a: f64, b: f64| (a - b).abs() < 1e-6 * (a.abs() + b.abs());
    match (f.predicate.as_str(), p.len()) {
        ("coll", 3..) => (2..p.len()).all(|i| none(turn(0, i) - turn(0, 1))),
        ("cyclic", 4..) => (3..p.len()).all(|i| none(turn(i, 0) - turn(i, 1) - turn(2, 0) + turn(2, 1))),
        ("para", 4) => none(turn(0, 1) - turn(2, 3)),
        ("perp", 4) => none(turn(0, 1) - turn(2, 3) - right),
        ("cong", 4) => same(d(0, 1), d(2, 3)),
        ("midp", 3) => same(d(0, 1), d(0, 2)) && none(turn(0, 1) - turn(0, 2)),
        ("eqangle", 8) => none(turn(2, 3) - turn(0, 1) - turn(6, 7) + turn(4, 5)),
        ("eqratio", 8) => same(d(0, 1) * d(6, 7), d(2, 3) * d(4, 5)),
        ("aconst", 3) => none(turn(1, 2) - turn(1, 0) - num(0).to_radians()),
        ("rconst", 4) => same(d(0, 1) * num(1), d(2, 3) * num(0)),
        _ => false,
    }
}
/// Chọn hình cho người đọc: kéo các điểm tự do trên bảng vẽ của bộ giải, lấy hình ít sai thứ tự `order` nhất, rồi tới hình thoáng nhất. Chỉ nhận hình mà đo lại thấy mọi giả thiết và kết luận đều đúng; không có hình nào hơn thì giữ hình cũ.
/// `text`, `p` là đề; `all`, `whole` là đề kèm điểm phụ: chọn hình theo đề trước, rồi bộ giải đặt điểm phụ lên đó.
fn arrange(points: &mut [(String, [f64; 2])], text: &str, p: &Problem, all: &str, whole: &Problem, order: &[Vec<String>]) {
    let spot = |n: &str| p.points.iter().position(|x| x == n);
    let order: Vec<Vec<usize>> = order.iter().map(|l| l.iter().filter_map(|n| spot(n)).collect()).filter(|l: &Vec<_>| l.len() > 2).collect();
    let facts: Vec<Fact> = p.facts().into_iter().chain(p.goal.clone()).collect();
    let far = |a: Vec2, b: Vec2| (a.x - b.x).hypot(a.y - b.y);
    // Số thứ tự sai, và khoảng cách nhỏ nhất so với lớn nhất.
    let rank = |v: &[Vec2]| {
        let bad = order.iter().flat_map(|l| l.windows(3)).filter(|w| far(v[w[0]], v[w[1]]) + far(v[w[1]], v[w[2]]) > far(v[w[0]], v[w[2]]) * (1.0 + 1e-6)).count();
        let l: Vec<f64> = (0..v.len()).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| far(v[i], v[j])).collect();
        (bad, l.iter().copied().fold(f64::MAX, f64::min) / l.iter().copied().fold(1e-9, f64::max))
    };
    // Các ý chung một đề thì xuất phát từ cùng một hình, nên ra cùng một hình.
    let text = text.split('?').next().unwrap_or("").trim();
    let good = |p: &Problem, facts: &[Fact], v: &[Vec2]| v.iter().all(|a| a.x.is_finite() && a.y.is_finite()) && facts.iter().all(|f| holds(f, &|n| p.points.iter().position(|x| x == n).map(|i| v[i])));
    let more: Vec<Fact> = whole.facts().into_iter().chain(whole.goal.clone()).collect();
    let fill = |v: &[Vec2]| {
        let v = whole.points.iter().map(|n| spot(n).map_or(Vec2 { x: f64::NAN, y: f64::NAN }, |i| v[i])).collect();
        complete(all, v).filter(|v| good(whole, &more, v) && (0..v.len()).all(|i| (0..i).all(|j| far(v[i], v[j]) > 1e-6)))
    };
    let Some(old) = p.points.iter().map(|n| points.iter().find(|x| x.0 == *n).map(|x| Vec2 { x: x.1[0], y: x.1[1] })).collect::<Option<Vec<_>>>() else { return };
    let first = Board::open(text, &[]).ok().map(|mut b| b.draw()).filter(|v| good(p, &facts, v)).unwrap_or(old);
    let (mut best, mut top) = (fill(&first), rank(&first));
    if best.is_none() { top.0 = usize::MAX }
    let mut n = 7u64;
    let mut any = || { n ^= n << 13; n ^= n >> 7; n ^= n << 17; (n >> 11) as f64 / (1u64 << 53) as f64 };
    let size = first.iter().map(|a| far(*a, first[0])).fold(0.0, f64::max);
    let start = std::time::Instant::now();
    for _ in 0..600 {
        if start.elapsed().as_secs_f32() > 1.0 { break }
        let Ok(mut b) = Board::open(text, &first) else { return };
        for i in 0..first.len() { if b.freedom(i) > 0 { b.put(i, Vec2 { x: first[0].x + (any() * 2.0 - 1.0) * size, y: first[0].y + (any() * 2.0 - 1.0) * size }) } }
        let mut v = b.draw();
        // Điểm phải nằm giữa thì kéo vào giữa; chỗ dựng có hai nghiệm sẽ lấy nghiệm gần hơn.
        for l in &order { for w in l.windows(3) {
            if v.iter().any(|a| !a.x.is_finite() || !a.y.is_finite()) { break }
            let (a, c, t) = (v[w[0]], v[w[2]], 0.25 + any() * 0.5);
            if far(a, v[w[1]]) + far(v[w[1]], c) <= far(a, c) * (1.0 + 1e-6) { continue }
            let mut to = v.clone();
            to[w[1]] = Vec2 { x: a.x + (c.x - a.x) * t, y: a.y + (c.y - a.y) * t };
            if let Some(q) = complete(text, to) { v = q }
        } }
        let r = rank(&v);
        if (r.0 < top.0 || r.0 == top.0 && r.1 > top.1) && good(p, &facts, &v) { if let Some(v) = fill(&v) { (best, top) = (Some(v), r) } }
    }
    let Some(best) = best else { return };
    for x in points { if let Some(i) = whole.points.iter().position(|n| *n == x.0) { x.1 = [best[i].x, best[i].y] } }
}
/// Tìm chứng minh cho một ý. `Ok(false)` là chưa tìm ra. Chứng minh chỉ được nhận khi bộ kiểm độc lập đồng ý.
pub fn prove(p: &mut Part, stop: &Stop) -> Result<bool, String> {
    let r = run(&p.state, 1 << 40, p.hints.clone(), stop)?;
    let Some(text) = r.proof else { return Ok(false) };
    let j = json::parse(&text)?;
    let ok = check::check(&j, Some(&p.state), 1)?;
    let mut proof = Proof::read(&j).ok_or("CRASH")?;
    let problem = Problem::parse(&proof.problem)?;
    // Chứng minh đúng với mọi hình của đề, nên vẽ lại một hình có thứ tự điểm như đề nói. AI không nói thì điểm lấy trên đường thẳng nằm giữa hai điểm kia.
    let base = Problem::parse(&p.state)?;
    let mut order: Vec<Vec<String>> = p.order.iter().map(|l| l.split_whitespace().map(String::from).collect()).collect();
    if order.is_empty() { order = base.clauses.iter().flat_map(|c| &c.calls).filter(|c| c.name == "on_line" && c.args.len() == 3).map(|c| vec![c.args[1].clone(), c.args[0].clone(), c.args[2].clone()]).collect() }
    arrange(&mut proof.points, &p.state, &base, &proof.problem, &problem, &order);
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
        let mut l = read(&format!("Đây:\n<geo>\na b c = triangle a b c; h = on_tline h b a c, on_tline h c a b ? perp a h b c\n{IMO}\n</geo>\n<ideas>\nz = nonsense z a\n</ideas>"), &stop).unwrap();
        assert!(l.len() == 2 && l[0].given == ["BH ⟂ AC", "CH ⟂ AB"] && l[0].goal == "AH ⟂ BC" && l[1].hints.len() == 1 && l[0].checked == 0, "{:?} {}", l[0].given, l[0].goal);
        for p in &mut l {
            assert!(prove(p, &stop).unwrap() && p.checked > 0 && p.hints.is_empty() && p.rows.last().unwrap().rule == "goal");
            for w in ["AXK", "CXD"] { let at = |c: char| p.dots.iter().find(|d| d.name == c.to_string()).map(|d| d.at); if p.state.contains("r_triangle") { let v: Vec<_> = w.chars().map(|c| at(c).unwrap()).collect(); let d = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]); let k = if w == "AXK" { [0, 2, 1] } else { [0, 1, 2] }; assert!(d(v[k[0]], v[k[1]]) + d(v[k[1]], v[k[2]]) < d(v[k[0]], v[k[2]]) + 0.5, "{w} sai thứ tự") } }
            assert!(p.dots.iter().all(|d| d.at.iter().all(|x| (0.0..SIDE).contains(x))) && p.marks.iter().all(|m| matches!(m.at.len(), 3 | 4 | 6)));
        }
        assert!(l[0].extra.is_empty() && !l[1].extra.is_empty() && l[1].dots.iter().any(|d| d.new));
        assert!(script(&l).contains("auxiliary point") && l[1].rows.iter().filter(|r| r.rule == "made").count() == 2);
    }
    #[test] fn sends_mistakes_back() {
        let stop = Stop::default();
        let bad = |s: &str| read(&format!("<geo>{s}</geo>"), &stop).unwrap_err();
        assert!(read("<no>bất đẳng thức</no>", &stop).unwrap().is_empty() && read("xin chào", &stop).is_err() && bad("").contains("empty"));
        assert!(bad("a b c = triangle a b c; m = midpoint m b c ? perp a m b c").contains("false on a diagram"));
        assert!(bad("a b = segment a b; c = midpoint c a b; d = circle d a b c ? cong d a d b").contains("No diagram"));
        assert!(bad("a b c = triangle a b c").contains("no goal") && bad("a b c = tamgiac a b c ? coll a b c").contains("unknown construction"));
    }
    #[test] fn stops_at_once() {
        let stop = Stop::default(); stop.now();
        // Không thêm được điểm phụ nào thì bài này chưa giải được.
        let t = std::time::Instant::now();
        assert!(!prove(&mut Part { state: IMO.into(), ..Default::default() }, &stop).unwrap() && t.elapsed().as_secs() < 10);
    }
}
