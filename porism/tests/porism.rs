//! What the original's tests ask for: proofs, a checker that accepts nothing else, theorems found
//! without a question, hypotheses that are not needed, and drawings.

use porism::check::{check, holds};
use porism::engine::api::{Answer, solve};
use porism::engine::board::Board;
use porism::engine::discover::discover;
use porism::engine::problem::Vec2;
use porism::engine::search::Options;
use porism::generalize::generalize;
use porism::json::{self, Json};
use porism::language::{Problem, read_problems};
use porism::show::prose::{finding, hypothesis, render};
use porism::show::{Proof, draw};

const ALTITUDES: &str =
    "a b c = triangle a b c; h = on_tline h b a c, on_tline h c a b ? perp a h b c";
const EULER: &str = "a b c = triangle a b c; o = circle o a b c; h = orthocenter h a b c; \
    x = midpoint x b c; y = midpoint y a c; g = on_line g a x, on_line g b y ? coll o g h";
const SIMSON: &str = "a b c = triangle a b c; p = on_circum p a b c; x = foot x p b c; \
    y = foot y p c a; z = foot z p a b ? coll x y z";
const CEVA: &str = "a b c = triangle a b c; d = on_line d b c; e = on_line e c a; \
    p = on_line p a d, on_line p b e; f = on_line f c p, on_line f a b; \
    q = on_line q d e, on_line q a b ? eqratio a f b f a q b q";
const IMO_2000_P1: &str = "a b = segment a b; g1 = on_tline g1 a a b; g2 = on_tline g2 b b a; \
    m = on_circle m g1 a, on_circle m g2 b; n = on_circle n g1 a, on_circle n g2 b; \
    c = on_pline c m a b, on_circle c g1 a; d = on_pline d m a b, on_circle d g2 b; \
    e = on_line e a c, on_line e b d; p = on_line p a n, on_line p c d; \
    q = on_line q b n, on_line q c d ? cong e p e q";
const IMO_2012_P5: &str = "c a b = r_triangle c a b; d = foot d c a b; x = on_line x c d; \
    k = on_line k a x, on_circle k b c; l = on_line l b x, on_circle l a c; \
    m = on_line m a l, on_line m b k ? cong m k m l";
const PLACE: &str =
    "a b c = iso_triangle a b c; x = mirror x a b; y = foot y x b c ? eqratio a b a x b y b c";
const PROVED: [&str; 7] = [ALTITUDES, EULER, SIMSON, CEVA, IMO_2000_P1, IMO_2012_P5, PLACE];

fn options(attempts: u64) -> Options {
    Options {
        rules: 3,
        points: 4,
        contest: 64,
        forget: false,
        attempts,
        seconds: 0.0,
        threads: 4,
        seed: 1,
        ideas: vec![],
        stop: None,
        picture: None,
    }
}

fn run(text: &str, attempts: u64) -> Answer {
    solve("test", text, &options(attempts), 4).unwrap()
}

fn proof(text: &str) -> Json {
    json::parse(&run(text, 2000).proof.unwrap()).unwrap()
}

fn imo(name: &str) -> String {
    let all = read_problems("tests/imo_ag_30.txt").unwrap();
    all.into_iter().find(|p| p.0.ends_with(name)).unwrap().1
}

// ---------- the search ----------

#[test]
fn outcomes() {
    for text in [ALTITUDES, EULER, SIMSON, IMO_2000_P1] {
        let r = run(text, 0);
        assert!(r.status == "proved" && r.auxiliary.is_empty());
    }
    let status = |text: &str, attempts| run(text, attempts).status;
    assert_eq!(status("a b c = triangle a b c; m = midpoint m b c ? perp a m b c", 10), "false");
    let line = "a b = segment a b; c = midpoint c a b; d = circle d a b c ? cong d a d b";
    assert_eq!(status(line, 10), "no diagram");
    assert_eq!(status(IMO_2012_P5, 0), "open");
    assert!(solve("", "a b c triangle a b c ? perp a b a c", &options(0), 4).is_err());
}

#[test]
fn the_same_result_with_any_number_of_threads() {
    let with = |threads| solve("t", IMO_2012_P5, &Options { threads, ..options(2000) }, 4).unwrap();
    let (one, four) = (with(1), with(4));
    assert!(one.attempts > 0 && one.auxiliary.len() == 1);
    assert_eq!((one.attempts, one.auxiliary, one.proof), (four.attempts, four.auxiliary, four.proof));
}

#[test]
fn ideas_come_first() {
    let found = run(IMO_2012_P5, 2000).auxiliary.join("; ");
    let ideas = vec!["x = nonsense x a".into(), "y = midpoint y a zz".into(), found];
    let o = Options { ideas, forget: true, ..options(3) };
    let r = solve("t", IMO_2012_P5, &o, 4).unwrap();
    assert!(r.status == "proved" && r.attempts == 3);
}

/// AD = BE for equilateral triangles BCD and CAE that both lie outside, not if one is inside.
#[test]
fn a_proof_for_one_picture() {
    let text = "a b c = triangle a b c; d = on_circle d b c, on_circle d c b; \
        e = on_circle e c a, on_circle e a c ? cong a d b e";
    let [a, b, c] = [(0.0, 1.5), (-1.0, 0.0), (1.2, 0.1)].map(|(x, y)| Vec2 { x, y });
    let apex = |p: Vec2, q: Vec2| Vec2 {
        x: (p.x + q.x - 3f64.sqrt() * (q.y - p.y)) / 2.0,
        y: (p.y + q.y + 3f64.sqrt() * (q.x - p.x)) / 2.0,
    };
    let on = |at: Vec<Vec2>| solve("t", text, &Options { picture: Some(at), ..options(10) }, 4);
    let nowhere = Vec2 { x: f64::NAN, y: f64::NAN };
    let r = on(vec![a, b, c, apex(c, b), apex(a, c)]).unwrap();
    check(&json::parse(&r.proof.unwrap()).unwrap(), Some(text), 0).unwrap();
    assert_eq!(on(vec![a, b, c, apex(c, b), apex(c, a)]).unwrap().status, "false");
    assert_eq!(on(vec![a, b, c, nowhere, nowhere]).unwrap().status, "proved");
}

#[test]
fn olympiad_problems() {
    let all = read_problems("tests/imo_ag_30.txt").unwrap();
    let mut alone = 0;
    for (name, text) in &all {
        let r = solve(name, text, &options(20_000), 4).unwrap();
        check(&json::parse(&r.proof.expect(name)).unwrap(), Some(text), 0).expect(name);
        alone += r.auxiliary.is_empty() as usize;
    }
    assert_eq!((all.len(), alone), (30, 22));
}

/// The figure as numbers stays inside its square and says something about every deduction.
#[test]
fn outlines() {
    let read = Proof::read(&proof(EULER)).unwrap();
    let o = draw::outline(&read, &["g".into()], 400.0).unwrap();
    assert!(o.dots.iter().all(|d| d.at.iter().all(|x| (20.0..380.0).contains(x))));
    assert!(o.dots.iter().any(|d| d.name == "G" && d.invented) && o.marks.iter().any(|m| m.look == 4));
    let ruled = read.steps.iter().zip(&o.steps).filter(|s| s.0.rule != "given");
    assert!(o.steps.len() == read.steps.len() && ruled.clone().count() > 0);
    assert!(ruled.into_iter().all(|s| !s.1.is_empty()));
}

/// Whatever a hand does to a figure, its points stay where their constructions want them.
#[test]
fn figures_move() {
    for (name, text) in read_problems("tests/imo_ag_30.txt").unwrap() {
        let p = Problem::parse(&text).unwrap();
        let mut board = Board::open(&text, &[]).unwrap();
        for i in 0..p.points.len() {
            let to = board.draw()[i];
            let to = Vec2 { x: to.x + 0.05, y: to.y - 0.03 };
            if board.freedom(i) > 0 {
                board.put(i, to);
            } else {
                board.pull(i, to);
            }
            let at = board.draw();
            let point = |(n, p): (&String, &Vec2)| (n.clone(), [p.x, p.y]);
            let points: Vec<_> = p.points.iter().zip(&at).map(point).collect();
            if at.iter().all(|p| p.x.is_finite()) {
                for fact in p.facts() {
                    assert!(holds(&fact, &points).unwrap(), "{name}: {fact} after moving {i}");
                }
            }
        }
    }
}

// ---------- the checker ----------

fn field<'a>(j: &'a mut Json, key: &str) -> &'a mut Json {
    match j {
        Json::Object(items) => &mut items.iter_mut().find(|i| i.0 == key).unwrap().1,
        _ => panic!("no object"),
    }
}

fn list(j: &mut Json) -> &mut Vec<Json> {
    match j {
        Json::List(items) => items,
        _ => panic!("no list"),
    }
}

fn step(proof: &mut Json, k: usize) -> &mut Json {
    &mut list(field(proof, "steps"))[k]
}

fn increase(term: &mut Json, at: usize) {
    if let Json::Number(x) = &mut list(term)[at] {
        *x += 1.0;
    }
}

/// The proof after a change, and whether the checker rejects it.
fn rejected(proof: &Json, change: impl FnOnce(&mut Json)) -> bool {
    let mut broken = proof.clone();
    change(&mut broken);
    check(&broken, None, 0).is_err()
}

#[test]
fn rejects_what_is_no_proof() {
    let (mut tried, mut survived) = (0, 0);
    for text in PROVED {
        let proof = proof(text);
        let report = check(&proof, Some(text), 0).unwrap();
        let steps = proof.get("steps").unwrap().list();
        let rule = |s: &Json| s.get("rule").unwrap().str().unwrap().to_string();
        let deductions: Vec<usize> =
            (0..steps.len()).filter(|&k| rule(&steps[k]) != "given").collect();
        assert_eq!((report.deductions, report.diagrams), (deductions.len(), 2));
        for &k in deductions.iter().step_by(deductions.len().div_ceil(6)) {
            let wrong = |p: &mut Json| {
                increase(&mut list(field(field(step(p, k), "claim"), "terms"))[0], 0)
            };
            assert!(rejected(&proof, wrong), "a wrong coefficient in step {k}");
            // a premise can follow from the others, and then the step is still right
            for i in 0..steps[k].get("premises").unwrap().list().len() {
                tried += 1;
                let less = |p: &mut Json| {
                    list(field(step(p, k), "premises")).remove(i);
                };
                survived += !rejected(&proof, less) as usize;
            }
        }
        let premises = |k: usize| steps[k].get("premises").unwrap().list();
        let used = |k: &&usize| !premises(**k)[0].get("from").unwrap().list().is_empty();
        let k = *deductions.iter().find(used).unwrap();
        let combine = |p: &mut Json| {
            let premise = &mut list(field(step(p, k), "premises"))[0];
            increase(&mut list(field(premise, "from"))[0], 1);
        };
        assert!(rejected(&proof, combine), "a wrong combination");
        let last = *deductions.last().unwrap();
        let assume = |p: &mut Json| {
            *field(step(p, last), "rule") = Json::Text("given".into());
            *field(step(p, last), "premises") = Json::List(vec![]);
        };
        assert!(rejected(&proof, assume), "an assumption");
        let circle = |p: &mut Json| {
            let premise = &mut list(field(step(p, last), "premises"))[0];
            *field(premise, "from") = json::parse(&format!("[[{last},1,1]]")).unwrap();
        };
        assert!(rejected(&proof, circle), "a circular argument");
        let goal = |p: &mut Json| {
            let before = text.split(" ? ").next().unwrap();
            *field(p, "problem") = Json::Text(format!("{before} ? cong a b a c"));
        };
        assert!(rejected(&proof, goal), "another goal");
    }
    assert!(tried > 40 && survived < tried / 5, "{survived} of {tried}");
    let weaker = |p: &mut Json| {
        let text = ALTITUDES.replace("h = on_tline h b a c, on_tline", "h = on_tline");
        *field(p, "problem") = Json::Text(text);
    };
    assert!(rejected(&proof(ALTITUDES), weaker), "a weaker problem");
    let moved = |p: &mut Json| increase(field(field(p, "points"), "x"), 0);
    assert!(rejected(&proof(SIMSON), moved), "a diagram that is not one");
}

/// Two angles with equal sines are equal or supplementary; at 90 degrees nobody can see which.
#[test]
fn rejects_equal_sines_at_a_right_angle() {
    let equal = r#"{"sys":"log","terms":[[1,"p","x"],[-1,"q","x"]]}"#;
    let line = r#"{"sys":"dir","terms":[[1,"d","p"],[-1,"d","q"]]}"#;
    let write = |step: &str, goal: &str| {
        json::parse(&format!(
            r#"{{"name":"a right angle",
            "problem":"p q = segment p q; d = midpoint d p q; x = on_bline x p q ? coll d p q",
            "points":{{"p":[-1,0],"q":[1,0],"d":[0,0],"x":[0,3]}},
            "steps":[{{"rule":"given","premises":[],"claim":{equal}}},
            {{"rule":"given","premises":[],"claim":{{"sys":"dir","terms":[[1,"d","p"],[-1,"p","q"]]}}}},
            {{"rule":"given","premises":[],"claim":{{"sys":"dir","terms":[[1,"d","q"],[-1,"p","q"]]}}}},
            {{"rule":"any","claim":{{"sys":"dir","terms":[[2,"p","q"],[-1,"p","x"],[-1,"q","x"]]}},
            "premises":[{{"claim":{equal},"from":[[0,1,1]]}}]}}{step}],
            "goal":[{{"claim":{line},"from":{goal}}}]}}"#
        ))
        .unwrap()
    };
    check(&write("", "[[1,1,1],[2,-1,1]]"), None, 0).unwrap();
    let step = format!(
        r#",{{"rule":"any","claim":{line},"premises":[{{"claim":{{"sys":"dir","terms":
        [[1,"d","p"],[1,"d","q"],[-1,"p","x"],[-1,"q","x"]]}},"from":[[1,1,1],[2,1,1],[3,1,1]]}},
        {{"claim":{equal},"from":[[0,1,1]]}}]}}"#
    );
    let wrong = write(&step, "[[4,1,1]]");
    for seed in 0..5 {
        let error = check(&wrong, None, seed).err().unwrap();
        assert!(error.contains("step 4 does not follow"), "{error}");
    }
}

// ---------- theorems without a question, and hypotheses that are not needed ----------

fn said(figure: &str) -> (Vec<String>, i64) {
    let found = json::parse(&discover(figure, None, None, 3, 20).unwrap()).unwrap();
    let asked = found.get("asked").and_then(Json::int).unwrap_or(-1);
    (found.get("facts").unwrap().list().iter().map(finding).collect(), asked)
}

#[test]
fn classical_theorems_come_first() {
    let triangle = "a b c = triangle a b c; ";
    let figures = [
        (EULER.split('?').next().unwrap().to_string(), "O, H, G on a line"),
        (SIMSON.split('?').next().unwrap().to_string(), "X, Y, Z on a line"),
        (
            triangle.to_string()
                + "d = midpoint d b c; e = midpoint e c a; f = midpoint f a b; \
                   p = foot p a b c; q = foot q b c a; r = foot r c a b",
            "D, E, F, P, Q, R on a circle",
        ),
        (
            triangle.to_string()
                + "d = s_angle c b d -60, s_angle b c d 60; e = s_angle a c e -60, \
                   s_angle c a e 60; f = s_angle b a f -60, s_angle a b f 60; \
                   x = circle x b c d; y = circle y c a e; z = circle z a b f",
            "XYZ is equilateral",
        ),
        (
            triangle.to_string() + "d = foot d a b c; e = foot e b c a; f = foot f c a b",
            "AD, BE and CF meet in one point",
        ),
        (
            triangle.to_string()
                + "p = on_bline p a b, on_bline p b c; q = on_bline q b c, on_bline q c a",
            "P and Q are the same point",
        ),
    ];
    for (figure, theorem) in figures {
        let (said, asked) = said(&figure);
        assert!(asked == -1 && said[..3.min(said.len())].iter().any(|s| s == theorem), "{said:?}");
    }
    let (facts, asked) = said(IMO_2000_P1);
    assert_eq!((&facts[..2], asked), (&["M is the midpoint of PQ".into(), "EP = EQ".into()][..], 2));
}

#[test]
fn hypotheses_that_are_not_needed() {
    let dropped = |text: &str| {
        let found = generalize(text, &options(1000), false).unwrap();
        (found.dropped.iter().map(hypothesis).collect::<Vec<_>>(), found.unused, found.open)
    };
    assert_eq!(dropped(&imo("2004_p1")).0, ["B, C, O on a line", "BO = CO"]);
    let (facts, unused, _) = dropped(&imo("2008_p1a"));
    assert_eq!((facts, unused), (vec!["BH ⟂ AC".into()], ["d", "a1", "a2"].map(String::from).into()));
    assert_eq!(dropped(ALTITUDES), (vec![], vec![], 0));
}

// ---------- words, drawings, ideas ----------

#[test]
fn words_and_drawings() {
    let mut read = Proof::read(&proof(ALTITUDES)).unwrap();
    let text = render(&read);
    assert!(text.ends_with("∴  AH ⟂ BC                5"), "{text}");
    draw::upright(&mut read.points, &Problem::parse(ALTITUDES).unwrap());
    let svg = draw::svg(&read, false, "A & B", &[]).unwrap();
    assert!(svg.starts_with("<svg") && svg.contains("A &amp; B") && !svg.contains("NaN"));
}
