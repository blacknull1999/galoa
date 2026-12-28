//! Vị trí của các điểm: điều kiện như "K nằm trong tam giác", "AB < AC" mà ngôn ngữ dựng hình không nói được. Đo từng điều kiện trên hình, và tìm hình thỏa mọi điều kiện của đề.
use super::ai::Stop;
use porism::{engine::{board::{complete, Board}, problem::Vec2}, language::{Fact, Problem}, show::prose};

type Corner = [String; 3];
#[derive(Clone, Debug, PartialEq)] enum Kind { Order, Inside, Outside, Same, Opposite, Less, Differ, Convex, /** Tổng các góc bên trái so với tổng bên phải hoặc một số đo, độ. */ Angle(Vec<Corner>, char, Vec<Corner>, f64) }
/// Một điều kiện. `claim` là phần vị trí của điều phải chứng minh: chỉ đo lại, không dùng để chọn hình.
#[derive(Clone, Debug, PartialEq)] pub struct Rule { pub text: String, pub claim: bool, kind: Kind, on: Vec<String> }

fn far(a: Vec2, b: Vec2) -> f64 { (a.x - b.x).hypot(a.y - b.y) }
fn cross(a: Vec2, b: Vec2, c: Vec2) -> f64 { (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) }
fn dot(a: Vec2, b: Vec2, c: Vec2) -> f64 { (b.x - a.x) * (c.x - a.x) + (b.y - a.y) * (c.y - a.y) }
/// Khoảng cách có dấu từ `p` tới đường thẳng `ab`.
fn side(p: Vec2, a: Vec2, b: Vec2) -> f64 { cross(a, b, p) / far(a, b).max(1e-300) }
fn degrees(a: Vec2, o: Vec2, b: Vec2) -> f64 { cross(o, a, b).abs().atan2(dot(o, a, b)).to_degrees() }

impl Rule {
    pub fn read(s: &str) -> Result<Rule, String> {
        let text = s.split_whitespace().collect::<Vec<_>>().join(" ");
        let (claim, body) = text.strip_prefix("claim ").map_or((false, &*text), |x| (true, x));
        let bad = |why: &str| format!("<where> `{text}`: {why}");
        let (word, rest) = body.split_once(' ').ok_or_else(|| bad("points are missing"))?;
        if word == "angle" {
            let at = rest.find(['<', '>', '=']).ok_or_else(|| bad("`<`, `>` or `=` is missing"))?;
            let sum = |s: &str| s.split('+').map(|c| <Corner>::try_from(c.split_whitespace().map(String::from).collect::<Vec<_>>()).map_err(|_| bad("every angle is written with three points, the vertex in the middle"))).collect::<Result<Vec<_>, _>>();
            let (l, r) = (sum(&rest[..at])?, rest[at + 1..].trim());
            let (r, n) = match r.parse::<f64>() { Ok(n) => (vec![], n), Err(_) => (sum(r)?, 0.0) };
            let on = l.iter().chain(&r).flatten().cloned().collect();
            let sign = rest.as_bytes()[at] as char;
            return Ok(Rule { claim, on, kind: Kind::Angle(l, sign, r, n), text });
        }
        let on: Vec<String> = rest.split_whitespace().map(String::from).collect();
        let (kind, fits, need) = match word {
            "order" => (Kind::Order, on.len() > 2, "three or more points"), "convex" => (Kind::Convex, on.len() > 3, "four or more points"),
            "inside" => (Kind::Inside, on.len() > 3, "a point and at least three corners"), "outside" => (Kind::Outside, on.len() > 3, "a point and at least three corners"),
            "same" => (Kind::Same, on.len() == 4, "four points"), "opposite" => (Kind::Opposite, on.len() == 4, "four points"),
            "less" => (Kind::Less, on.len() == 4, "four points"), "differ" => (Kind::Differ, on.len() == 4, "four points"),
            _ => return Err(bad("unknown condition")),
        };
        if !fits { return Err(bad(&format!("`{word}` needs {need}"))) }
        Ok(Rule { claim, on, kind, text })
    }
    /// Mọi điểm nó nhắc tới đều có trong đề này.
    pub fn fits(&self, p: &Problem) -> bool { self.on.iter().all(|n| p.points.contains(n)) }
    /// Dương là thỏa, càng lớn càng rõ; âm là sai. Không phụ thuộc cỡ hình.
    fn margin(&self, at: &dyn Fn(&str) -> Vec2, size: f64) -> f64 {
        let p: Vec<Vec2> = self.on.iter().map(|n| at(n)).collect();
        let least = |l: &mut dyn Iterator<Item = f64>| l.fold(f64::MAX, f64::min);
        // Đa giác lồi: mọi đỉnh nằm một phía của mỗi cạnh.
        let within = |x: Vec2, c: &[Vec2]| { let l: Vec<f64> = (0..c.len()).map(|i| side(x, c[i], c[(i + 1) % c.len()])).collect(); least(&mut l.iter().copied()).max(least(&mut l.iter().map(|x| -x))) / size };
        match &self.kind {
            Kind::Order => least(&mut p.windows(3).map(|w| { let d = far(w[0], w[2]).max(1e-300); if side(w[1], w[0], w[2]).abs() > 1e-6 * size { -1.0 } else { dot(w[0], w[1], w[2]).min(dot(w[2], w[1], w[0])) / d / size } })),
            Kind::Inside => within(p[0], &p[1..]), Kind::Outside => -within(p[0], &p[1..]),
            Kind::Same | Kind::Opposite => { let (a, b) = (side(p[0], p[2], p[3]), side(p[1], p[2], p[3])); let m = a.abs().min(b.abs()) / size; if (a * b > 0.0) == (self.kind == Kind::Same) { m } else { -m } }
            Kind::Less => (far(p[2], p[3]) - far(p[0], p[1])) / size,
            Kind::Differ => (far(p[2], p[3]) - far(p[0], p[1])).abs() / size,
            Kind::Convex => { let n = p.len(); let l: Vec<f64> = (0..n).flat_map(|i| (2..n).map(move |j| (i, j))).map(|(i, j)| side(p[(i + j) % n], p[i], p[(i + 1) % n])).collect(); least(&mut l.iter().copied()).max(least(&mut l.iter().map(|x| -x))) / size }
            Kind::Angle(l, sign, r, n) => {
                let sum = |l: &[Corner]| l.iter().map(|c| degrees(at(&c[0]), at(&c[1]), at(&c[2]))).sum::<f64>();
                let d = (sum(r) + n - sum(l)) / 180.0;
                match sign { '<' => d, '>' => -d, _ => if d.abs() < 1e-6 { 1.0 } else { -d.abs() } }
            }
        }
    }
    /// Viết cho người đọc.
    pub fn say(&self) -> String {
        let p: Vec<String> = self.on.iter().map(|x| prose::point(x)).collect();
        let sum = |l: &[Corner]| l.iter().map(|c| format!("∠{}", c.iter().map(|x| prose::point(x)).collect::<String>())).collect::<Vec<_>>().join(" + ");
        match &self.kind {
            Kind::Order => format!("{} in this order", p.join(", ")), Kind::Convex => format!("{} convex", p.concat()),
            Kind::Inside => format!("{} inside {}", p[0], p[1..].concat()), Kind::Outside => format!("{} outside {}", p[0], p[1..].concat()),
            Kind::Same => format!("{}, {} on the same side of {}{}", p[0], p[1], p[2], p[3]), Kind::Opposite => format!("{}, {} on opposite sides of {}{}", p[0], p[1], p[2], p[3]),
            Kind::Less => format!("{}{} < {}{}", p[0], p[1], p[2], p[3]), Kind::Differ => format!("{}{} ≠ {}{}", p[0], p[1], p[2], p[3]),
            Kind::Angle(l, sign, r, n) => format!("{} {sign} {}", sum(l), if r.is_empty() { format!("{n}°") } else { sum(r) }),
        }
    }
}

/// Điều `f` có đúng trên hình không. Loại điều kiện không biết đo thì coi là sai.
fn holds(f: &Fact, at: &dyn Fn(&str) -> Vec2) -> bool {
    let p: Vec<Vec2> = f.args.iter().map(|a| at(a)).collect();
    let num = |i: usize| f.numbers.get(i).map_or(f64::NAN, |x| *x as f64);
    let d = |i: usize, j: usize| far(p[i], p[j]);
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
        ("simtri" | "contri", 6) => same(d(0, 1) * d(4, 5), d(1, 2) * d(3, 4)) && same(d(1, 2) * d(3, 5), d(0, 2) * d(4, 5)) && (f.predicate == "simtri" || same(d(0, 1), d(3, 4))),
        ("aconst", 3) => none(turn(1, 2) - turn(1, 0) - num(0).to_radians()),
        ("rconst", 4) => same(d(0, 1) * num(1), d(2, 3) * num(0)),
        _ => false,
    }
}

/// Một hình của đề đang được thử: chê bao nhiêu, và thoáng tới đâu.
struct Judge<'a> { p: &'a Problem, facts: Vec<Fact>, rules: Vec<&'a Rule> }
/// Điều kiện phải thỏa rõ chừng này thì mắt mới thấy.
const CLEAR: f64 = 0.02;
impl Judge<'_> {
    fn at<'b>(&'b self, v: &'b [Vec2]) -> impl Fn(&str) -> Vec2 + 'b { move |n| self.p.points.iter().position(|x| x == n).map_or(Vec2 { x: f64::NAN, y: f64::NAN }, |i| v[i]) }
    fn margins(&self, v: &[Vec2]) -> Vec<f64> {
        let size = v.iter().flat_map(|a| v.iter().map(|b| far(*a, *b))).fold(1e-300, f64::max);
        self.rules.iter().map(|r| r.margin(&self.at(v), size)).map(|x| if x.is_nan() { -1.0 } else { x }).collect()
    }
    /// (tổng phần sai, độ thoáng). Hình hỏng thì không có.
    fn rate(&self, v: &[Vec2]) -> Option<(f64, f64)> {
        if !v.iter().all(|a| a.x.is_finite() && a.y.is_finite()) { return None }
        let l = || (0..v.len()).flat_map(|i| (0..i).map(move |j| far(v[i], v[j])));
        let (near, wide) = (l().fold(f64::MAX, f64::min), l().fold(1e-300, f64::max));
        if near < 1e-4 * wide || !self.facts.iter().all(|f| holds(f, &self.at(v))) { return None }
        let m = self.margins(v);
        Some((m.iter().map(|x| (CLEAR - x).max(0.0)).sum(), m.iter().copied().fold(near / wide, f64::min)))
    }
}
/// Tìm hình của `text` thỏa mọi giả thiết, kể cả điều kiện vị trí; trong các hình ấy lấy hình thoáng nhất. Không có thì nói điều kiện nào không thỏa được.
pub fn fit(text: &str, rules: &[Rule], stop: &Stop) -> Result<Vec<[f64; 2]>, String> {
    let text = text.split('?').next().unwrap_or("").trim();
    let p = Problem::parse(text)?;
    let j = Judge { facts: p.facts(), rules: rules.iter().filter(|r| !r.claim && r.fits(&p)).collect(), p: &p };
    let first = Board::open(text, &[])?.draw();
    let start = std::time::Instant::now();
    let hunt = |seed: u64| {
        let mut n = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(seed + 1) | 1;
        let mut any = || { n ^= n << 13; n ^= n >> 7; n ^= n << 17; (n >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0 };
        let mut top: Option<((f64, f64), Vec<Vec2>)> = j.rate(&first).map(|r| (r, first.clone()));
        let (mut now, mut idle, mut found) = (top.clone(), 0, None);
        loop {
            let t = start.elapsed().as_secs_f32();
            if stop.on() || t > 8.0 || found.is_some_and(|f| t > f + 0.7) { break }
            // Bí thì gieo lại từ đầu, nếu không thì nhích từ hình đang tốt nhất.
            if idle > 250 && found.is_none() { now = None; idle = 0 }
            let from = now.as_ref().map_or(&first, |x| &x.1);
            let size = from.iter().map(|a| far(*a, from[0])).fold(0.0, f64::max);
            let Ok(mut b) = Board::open(text, from) else { break };
            let step = size * [1.0, 0.3, 0.1, 0.02][(any().abs() * 4.0) as usize % 4];
            let mut jump = |a: Vec2, s: f64| Vec2 { x: a.x + any() * s, y: a.y + any() * s };
            let free: Vec<usize> = (0..from.len()).filter(|&i| b.freedom(i) > 0).collect();
            let pick = |x: f64, n: usize| ((x.abs() * n as f64) as usize).min(n.max(1) - 1);
            let r = jump(Vec2 { x: 0.0, y: 0.0 }, 1.0);
            let v = if now.is_none() { for &i in &free { b.put(i, jump(from[0], size)) } b.draw() }
                // Chỗ dựng có hai nghiệm thì lấy nghiệm gần điểm được kéo tới.
                else if r.x > 0.4 || free.is_empty() { let mut v = from.clone(); let i = pick(r.y, v.len()); v[i] = jump(v[i], size); match complete(text, v) { Some(v) => v, None => { idle += 1; continue } } }
                else { let i = free[pick(r.y, free.len())]; b.put(i, jump(from[i], step)); b.draw() };
            idle += 1;
            let Some(r) = j.rate(&v) else { continue };
            let better = |a: (f64, f64), b: (f64, f64)| a.0 < b.0 - 1e-12 || a.0 <= b.0 && a.1 > b.1;
            if now.as_ref().is_none_or(|x| better(r, x.0)) { now = Some((r, v.clone())); idle = 0 }
            if top.as_ref().is_none_or(|x| better(r, x.0)) { if r.0 == 0.0 && found.is_none() { found = Some(start.elapsed().as_secs_f32()) } top = Some((r, v)) }
        }
        top
    };
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(2).clamp(1, 8) as u64;
    let l: Vec<_> = std::thread::scope(|s| (0..n).map(|i| { let hunt = &hunt; s.spawn(move || hunt(i)) }).collect::<Vec<_>>().into_iter().filter_map(|h| h.join().ok().flatten()).collect());
    if stop.on() { return Err("STOPPED".into()) }
    let (_, v) = l.into_iter().min_by(|a, b| a.0.0.total_cmp(&b.0.0).then(b.0.1.total_cmp(&a.0.1))).ok_or("no diagram of this figure has all its points apart")?;
    let bad: Vec<&str> = j.margins(&v).iter().zip(&j.rules).filter(|(m, _)| **m < 1e-3).map(|(_, r)| &*r.text).collect();
    if !bad.is_empty() { return Err(format!("No diagram of this figure satisfies all of <where>. On the closest one these fail: {}", bad.join("; "))) }
    Ok(v.iter().map(|a| [a.x, a.y]).collect())
}
/// Những điều kiện sai trên một hình có sẵn, kể cả phần `claim`; `goal` là điều phải chứng minh.
pub fn wrong(p: &Problem, rules: &[Rule], points: &[(String, [f64; 2])]) -> Vec<String> {
    let v: Vec<Vec2> = p.points.iter().map(|n| points.iter().find(|x| x.0 == *n).map_or(Vec2 { x: f64::NAN, y: f64::NAN }, |x| Vec2 { x: x.1[0], y: x.1[1] })).collect();
    let j = Judge { p, facts: vec![], rules: rules.iter().filter(|r| r.fits(p)).collect() };
    let mut o: Vec<String> = j.margins(&v).iter().zip(&j.rules).filter(|(m, _)| **m <= 0.0).map(|(_, r)| r.text.clone()).collect();
    if p.goal.as_ref().is_some_and(|g| !holds(g, &j.at(&v))) { o.push("the goal".into()) }
    o
}

#[cfg(test)]
mod tests { use super::*;
    fn rules(s: &str) -> Vec<Rule> { s.split(';').map(|x| Rule::read(x).unwrap()).collect() }
    #[test] fn reads_and_says() {
        let say = |s: &str| Rule::read(s).unwrap().say();
        assert!(say("inside k b m c") == "K inside BMC" && say("less a b a c") == "AB < AC" && say("angle a b c + b c a < 120") == "∠ABC + ∠BCA < 120°" && say("claim  angle k i l = y p x") == "∠KIL = ∠YPX");
        assert!(Rule::read("claim order a b c").unwrap().claim && !Rule::read("order a b c").unwrap().claim);
        for s in ["", "inside", "inside k a b", "near a b", "angle a b c", "angle a b < 90", "less a b c", "angle a b c < x"] { assert!(Rule::read(s).is_err(), "{s}") }
    }
    #[test] fn measures() {
        let p = Problem::parse("a b c d = quadrangle a b c d; m = free m").unwrap();
        let at: Vec<(String, [f64; 2])> = [("a", [0.0, 0.0]), ("b", [4.0, 0.0]), ("c", [4.0, 3.0]), ("d", [0.0, 3.0]), ("m", [2.0, 0.0])].map(|(n, x)| (n.to_string(), x)).to_vec();
        let ok = |s: &str| wrong(&p, &rules(s), &at).is_empty();
        for s in ["order a m b", "convex a b c d", "inside m a b c d; same c d a b; opposite a c b d", "outside c a b d", "less b c a b", "differ a b b c", "angle a b c = 90", "angle a b c + b c d = 180", "angle b a c < a c b", "angle a c b > 45"] { assert!(ok(s) == !s.starts_with("inside m"), "{s}") }
        for s in ["order m a b", "order a c b", "convex a c b d", "outside m a b d; inside c a b d", "same a c b d", "less a b b c", "differ a b c d", "angle a b c < 90", "angle b a c = a c b"] { assert!(!ok(s), "{s}") }
    }
    /// IMO 2024 bài 4 và 2026 bài 2: trước đây được giải trên hình trái với đề.
    #[test] fn finds_the_figure_of_the_problem() {
        let s = Stop::default();
        for (t, w) in [
            ("a b c = triangle a b c; i = incenter i a b c; e = foot e i a c; f = foot f i a b; e1 = mirror e1 e i; f1 = mirror f1 f i; x = on_line x b c, on_pline x e1 a c; y = on_line y b c, on_pline y f1 a b; o = circle o a b c; p = on_line p a i, on_circle p o a; k = midpoint k a c; l = midpoint l a b ? eqangle i k i l p x p y", "less a b a c; less a c b c; claim angle k i l + y p x = 180"),
            ("a b c = triangle a b c; m = midpoint m a b; n = midpoint n a c; p = on_line p a c; l = on_aline l c a a b p, on_aline2 l n b c p b; q = intersection_ll q c l a b; k = on_line k b p, on_aline2 k c m c q b; o = circle o a k l ? cong o m o n", "inside k b m c; inside l b n c; inside k l b a; inside l a c k; angle k b a = a c l; angle l b k = l n c; angle l c k = b m k"),
        ] {
            let (p, w) = (Problem::parse(t).unwrap(), rules(w));
            let v = fit(t, &w, &s).unwrap();
            let v: Vec<_> = p.points.iter().cloned().zip(v).collect();
            assert!(wrong(&p, &w, &v).is_empty(), "{:?}", wrong(&p, &w, &v));
        }
        let e = fit("a b c = triangle a b c; m = midpoint m b c", &rules("order b c m"), &s).unwrap_err();
        assert!(e.contains("`") || e.contains("order b c m"), "{e}");
    }
}
