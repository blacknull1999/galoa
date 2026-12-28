use super::{super::paper, *};
use crate::engine::{graph::tests::{sample, SRC}, project::{Card, Text}};
use std::time::Duration;

fn print(f: &mut Fonts, l: &[crate::engine::paper::Block]) -> Option<Vec<u8>> { let (p, c) = crate::ui::tex::pages(f, &crate::engine::paper::tex(l, lang::now()))?; paper::file(f, l, &p, c) }
const ROOM: (f32, f32) = (1920.0, 1040.0);
fn app(dark: bool) -> App { let (tx, _) = std::sync::mpsc::channel(); let (_, rx) = std::sync::mpsc::channel(); App::new(crate::obj! {}, dark, tx, rx) }
fn shot(a: &mut App, s: f32) -> (Vec<u32>, i32, i32) { shot_in(a, s, ROOM) }
fn shot_in(a: &mut App, s: f32, room: (f32, f32)) -> (Vec<u32>, i32, i32) {
    let (w, h) = a.size(s, room);
    let (w, h) = ((w * s).round() as i32, (h * s).round() as i32);
    let mut px = vec![0; (w * h) as usize];
    for _ in 0..200 { if a.paint(&mut px, w, h).is_none() { return (px, w, h) } a.last = Some(Instant::now() - Duration::from_millis(50)) }
    panic!("vẽ mãi không dừng")
}
fn save(name: &str, (px, w, h): &(Vec<u32>, i32, i32)) {
    let mut o = b"BM".to_vec();
    for v in [54 + w * h * 4, 0, 54, 40, *w, -h, 0x20_0001, 0, 0, 0, 0, 0, 0] { o.extend(v.to_le_bytes()) }
    for p in px { o.extend(p.to_le_bytes()) }
    let d = concat!(env!("CARGO_MANIFEST_DIR"), "/target");
    std::fs::create_dir_all(d).unwrap();
    std::fs::write(format!("{d}/{name}.bmp"), o).unwrap();
}
fn card(name: &str, title: &str, text: &str) -> Card { Card { name: name.into(), title: title.into(), text: text.into() } }
fn done() -> Project {
    let mut p = Project::new("Chứng minh rằng tổng của hai số chẵn là một số chẵn.".into(), 3);
    (p.id, p.title, p.stage, p.before, p.after, p.model) = ("a1".into(), "Tổng hai số chẵn".into(), 6, 96, 61, "gpt-6.3-astra".into());
    (p.graph, p.claim, p.code, p.settled) = (sample(), SRC.into(), SRC.into(), true);
    p.tell("ai", "", "Tổng này lấy trên số tự nhiên hay số nguyên? Hai trường hợp đều đúng, nhưng phát biểu khác nhau."); p.tell("user", "", "Số tự nhiên nhé"); p.tell("ai", "go", "Cho *a* và *b* là hai số tự nhiên chẵn. Chứng minh a + b chẵn, tức là\n:: ∃ k ∈ ℕ, a + b = 2k"); p.tell("ai", "", "Đề đã rõ, tôi bắt đầu giải.");
    p.text = Text { title: "Tổng của hai số chẵn".into(), subtitle: "Các số chẵn khép kín dưới phép cộng".into(), intro: "Ta gọi một số tự nhiên là *chẵn* khi nó gấp đôi một số tự nhiên khác. Bài toán hỏi: cộng hai số như thế thì có còn được một số chẵn không? Đây là bước đầu tiên khi xét vành ℤ/2ℤ.".into(),
        cards: vec![card("Even'", "Số chẵn", "Số tự nhiên *n* là chẵn khi tồn tại số tự nhiên *k* sao cho\n:: n = 2k.\nTheo quy ước này số 0 cũng là số chẵn, ứng với *k* = 0."), card("goal", "", "Cho *a* và *b* là hai số tự nhiên, trong đó [[h:ha|*a* là số chẵn]] và [[h:hb|*b* là số chẵn]] theo nghĩa của [[Even'|số chẵn]]. Khi đó tổng\n:: a + b\ncũng là một [[Even'|số chẵn]]; tổng quát hơn, x^{2} + y_{n} ≤ ∑ a_{i}.")],
        proof: vec![card("a1", "Gấp đôi thì chẵn", "Số 2*n* là [[Even'|chẵn]]: chọn chính *n* làm nhân chứng."), card("goal", "Tổng hai số chẵn", "Viết *a* = 2*k* và *b* = 2*l*. Theo [[a1|bổ đề về số gấp đôi]] thì *a* + *b* = 2(*k* + *l*), nên *k* + *l* là số cần tìm.")] };
    for (w, k, t) in [("Statement", "say", "Trước hết tôi viết phát biểu cho cả hai giả thiết."), ("Grader", "pass", ""), ("Planner · goal · opus", "say", "Thử `omega` sau khi tách hai số.\n@lean\ntheorem goal …"), ("Lean", "lean", "line 3: error: unsolved goals\nk l : Nat\n⊢ 2 * k + 2 * l = 2 * (k + l)"), ("Prover · gpt-6.3-astra", "say", "Một bổ đề còn thiếu bước phân phối."), ("Grader", "grade", "Với mọi a, b chẵn thì a + b chẵn."), ("Splitter · a1", "pass", ""), ("Lean", "tidy", "96 → 61")] { p.say(w, k, t) }
    p
}
fn hinh() -> Project {
    let stop = crate::engine::ai::Stop::default();
    let mut p = Project::new("Cho tam giác *ABC* vuông tại *C*, *D* là chân đường cao kẻ từ *C*. Điểm *X* nằm trên đoạn *CD*. Lấy *K* trên *AX* sao cho *BK* = *BC* và *L* trên *BX* sao cho *AL* = *AC*. Gọi *M* là giao điểm của *AL* và *BK*. Chứng minh *MK* = *ML*.".into(), 3);
    p.geo = crate::engine::geo::read(&format!("<geo>{}\na b c = triangle a b c; o = circle o a b c; h = orthocenter h a b c; x = midpoint x b c; y = midpoint y a c; g = on_line g a x, on_line g b y ? coll o g h</geo><where>\norder c x d\norder a k x\norder b l x\ninside m a b x\nopposite a b c d\nangle a b c < 90</where>", crate::engine::geo::tests::IMO), &stop).unwrap();
    for g in &mut p.geo { assert!(crate::engine::geo::prove(g, crate::engine::geo::STEPS[0], &stop).unwrap()) }
    (p.id, p.title, p.stage, p.settled, p.geometry, p.model) = ("e5".into(), "IMO 2012, bài 5".into(), 6, true, Some(true), "opus".into());
    p.text = Text { title: "Hai tiếp tuyến bằng nhau".into(), subtitle: "Chứng minh qua phương tích và một điểm phụ".into(), intro: String::new(), cards: vec![card("goal", "", "Đoạn *MK* bằng đoạn *ML*.")], proof: vec![card("goal", "", "Vì ∡BCA = 90° và CD ⟂ AB nên BC² = BD · BA (5).\n\nDo đó hai tam giác *BKD* và *BAK* đồng dạng (9).")] };
    p.say("Geometry", "draw", "a b c = triangle a b c ? coll a b c\nThe goal is false on a diagram"); p.say("Geometry", "", "NO_PROOF|MK = LM (120 s)"); p.say("Geometry", "pass", "MK = LM");
    p
}
fn half() -> Project { let mut p = done(); p.id = "b2".into(); p.title = "Một bài đang giải có tên rất dài để thử chỗ cắt chữ".into(); p.stage = 1; p.running = true; p.text = Text::default(); p.issues = vec!["n = 0 chưa được nhắc tới".into()]; p.after = 0; p.tell("user", "", "Đang tới đâu rồi?"); p.tell("ai", "error", "NET|timeout"); p.talking = true; p }
fn third() -> Project { let mut p = half(); (p.id, p.title, p.running, p.stage, p.talking) = ("c3".into(), "√2 + √3 là số vô tỉ".into(), false, 4, false); p }
fn asking() -> Project { let mut p = Project::new("Tổng hai số chẵn là số chẵn".into(), 3); p.id = "d4".into(); p.tell("ai", "", "Đề còn một chỗ chưa rõ."); p.tell("ai", "ask", "Hai số lấy ở tập nào?\n- Số tự nhiên\n- Số nguyên\n- Số chẵn nghĩa là chia hết cho 2 trong một vành giao hoán bất kỳ"); p }
fn full(dark: bool) -> App { let mut a = app(dark); (a.agents, a.models) = (vec![Pick { cli: 1, model: "gpt-6.3-astra".into(), base: "https://1gw.gwai.cloud".into(), key: true }, Pick { model: "opus".into(), ..Pick::default() }], vec![(0..14).map(|i| if i == 1 { "gpt-6.3-astra".into() } else { format!("mo-hinh-thu-{i}") }).collect(), ["haiku", "sonnet", "opus", "fable"].map(String::from).into()]); for p in [half(), done()] { a.take(Arc::new(p)) } a.act(Act::Pick("a1".into())); a }
fn click(a: &mut App, want: impl Fn(&Act) -> bool) { shot(a, 1.0); let r = a.zones.iter().rev().find(|z| want(&z.1)).expect("không thấy nút").0; a.mouse = ((r.x + r.r) / 2.0, (r.y + r.b) / 2.0); let h = a.hit(); assert!(want(&h), "bị {h:?} che"); a.act(h); shot(a, 1.0); }

/// Vẽ mọi màn hình ra `target/*.bmp`: sáng, tối, bốn thứ tiếng, hai tỉ lệ. Mở ra xem trước khi giao.
#[test] fn draws_every_screen() {
    let _one = lang::tests::hold();
    let hinh = hinh();
    for (i, code) in lang::CODES.iter().enumerate() { for dark in [false, true] {
        lang::set(i);
        let (mut a, s) = (full(dark), if i % 2 == 0 { 1.0 } else { 1.5 });
        let n = |p: &str| format!("{p}-{code}-{}", if dark { "dark" } else { "light" });
        let p = shot(&mut a, s);
        assert!(p.0[0] >> 24 < 20 && p.0[(p.1 * p.2 / 2 + p.1 / 2) as usize] >> 24 == 255); // góc trong, giữa đặc
        save(&n("doc"), &p);
        a.talk = true; a.voice = Some(3); a.reader = 4; a.act(Act::Gear); save(&n("live"), &shot(&mut a, s));
        a.act(Act::Open("voice")); a.roll = 1300.0; shot(&mut a, s); save(&n("tieng"), &shot(&mut a, s)); a.act(Act::Cancel); a.act(Act::Back);
        a.act(Act::Tab(0)); save(&n("song"), &shot(&mut a, s));
        a.live = Some(State { step: Step::Listen, level: 7, text: String::new() }); a.edit.set("chứng minh tổng hai số chẵn"); a.wrote = a.edit.text(); save(&n("goi"), &shot(&mut a, s)); a.act(Act::HangUp); assert!(a.edit.text().is_empty()); (a.talk, a.voice) = (false, None); a.act(Act::Tab(1));
        a.act(Act::Slim); save(&n("an"), &shot(&mut a, s)); a.act(Act::Slim);
        a.up.insert("read", 9999.0); shot(&mut a, s);
        save(&n("doc2"), &shot(&mut a, s));
        for (pdf, big, name) in [(true, false, "xempdf"), (false, true, "xemtex")] { a.act(Act::View(pdf)); if big { a.act(Act::Wide) } shot(&mut a, s); a.view.as_mut().unwrap().all(); save(&n(name), &shot(&mut a, s)); a.escape() }
        for (k, name) in [(0, "chat"), (2, "bando"), (3, "hoidong"), (4, "lean")] { a.act(Act::Tab(k)); save(&n(name), &shot(&mut a, s)) }
        a.act(Act::Tab(2)); a.act(Act::Decl(a.cur().unwrap().graph.find("a1").unwrap())); a.act(Act::Dead);
        save(&n("bando2"), &shot(&mut a, s));
        a.act(Act::Pick("b2".into())); a.act(Act::Tab(1)); save(&n("danggiai"), &shot(&mut a, s));
        a.take(Arc::new(third())); for id in ["a1", "c3"] { a.ended.insert(id.into(), Instant::now()); } a.act(Act::Tab(0)); save(&n("nhieubai"), &shot(&mut a, s));
        let mut q = asking(); a.take(Arc::new(q.clone())); a.act(Act::Pick("d4".into())); save(&n("hoi"), &shot(&mut a, s)); q.tell("user", "", "Số nguyên"); q.tell("ai", "form", "Cho *a* và *b* là hai số nguyên chẵn. Chứng minh\n:: a + b chẵn"); a.take(Arc::new(q)); save(&n("chot"), &shot(&mut a, s)); a.act(Act::Pick("b2".into())); a.act(Act::Tab(0));
        a.act(Act::Menu("b2".into())); shot(&mut a, s); save(&n("bagach"), &shot(&mut a, s)); a.act(Act::Cancel);
        a.act(Act::Tab(3)); save(&n("dangnoi"), &shot(&mut a, s));
        a.rows = [("Codex", "31.8 s · gpt-6.3-astra · medium · 8373 token · You translate mathematics"), ("a1 · Direct · gpt-6.3-astra", "lean line 3: error: unsolved goals / ⊢ a + b = b + a"), ("Claude Code", "0.9 s · opus · Not logged in · Please run /login")].iter().cycle().take(30).enumerate().map(|(i, r)| Row { at: 40_000 + 7 * i as u64, who: r.0.into(), text: r.1.into() }).collect();
        a.take(Arc::new(hinh.clone())); a.act(Act::Pick("e5".into())); save(&n("hinh"), &shot(&mut a, s));
        let row = hinh.geo[0].rows.iter().position(|r| r.marks.iter().any(|m| m.at.len() == 6)).unwrap(); a.act(Act::Jump(0)); a.act(Act::Jump(row)); shot(&mut a, s); save(&n("hinh2"), &shot(&mut a, s));
        a.act(Act::Jump(hinh.geo[0].rows.len() + 3)); shot(&mut a, s); save(&n("hinh3"), &shot(&mut a, s));
        a.act(Act::Clear); a.act(Act::View(true)); save(&n("hinhpdf"), &shot(&mut a, s)); a.escape(); a.act(Act::Tab(3)); save(&n("hinhhd"), &shot(&mut a, s)); a.act(Act::Tab(0)); save(&n("hinhchat"), &shot(&mut a, s));
        a.act(Act::Tab(5)); save(&n("nhatky"), &shot(&mut a, s)); a.act(Act::Tab(0));
        a.act(Act::Task(2)); save(&n("xoa"), &shot(&mut a, s)); a.act(Act::Cancel); a.act(Act::Tab(0));
        (a.pins, a.on_air) = (vec!["C:/x/đề thi học kỳ rất dài để thử cắt chữ.pdf".into(), "b.png".into()], true);
        save(&n("kem"), &shot(&mut a, s));
        (a.have, a.voice, a.on_air) = (false, None, false); let own = a.agents.clone(); a.agents = vec![Pick { key: false, ..own[0].clone() }];
        a.act(Act::New);
        (a.pins, a.said) = (vec!["đề.png".into(), "a.lean".into()], "BAD_ATTACH|c.zip".into());
        save(&n("dau"), &shot(&mut a, s));
        a.act(Act::Open("model")); shot(&mut a, s); save(&n("model"), &shot(&mut a, s)); a.act(Act::Cancel);
        (a.fresh, a.loading, a.fault) = (true, Some(37), "NO_GIT".into());
        a.agents = own; a.links[0] = Link::Out;
        a.settings = true; (a.field, a.who) = (Field::Steer, 9); save(&n("caidat"), &shot(&mut a, s));
        a.act(Act::Agent(0)); save(&n("agent"), &shot(&mut a, s)); a.act(Act::Agent(1)); save(&n("agent2"), &shot(&mut a, s)); a.act(Act::Open("cli")); shot(&mut a, s); save(&n("cli"), &shot(&mut a, s)); a.act(Act::Cancel);
        a.act(Act::Open("lang")); save(&n("danhsach"), &shot(&mut a, s));
        // Chữ dài nhất cũng không được chạm mép hay bị cắt.
        for z in [lang::DARK, lang::UNINSTALL, lang::UPDATE, lang::KEY, lang::BASE, lang::MODEL, lang::AGENT, lang::MORE, lang::AI, lang::VOICE, lang::LOGIN] { let l = a.fonts.lay(t(z), text(15), 9999.0, 1); assert!(l.w < 200.0, "{}", t(z)) }
        let bar: f32 = lang::STAGES.iter().map(|z| a.fonts.lay(t(*z), text(12), 999.0, 1).w + 36.0).sum();
        assert!(bar < W - SIDE - 60.0 - 84.0, "thanh các bước dài {bar}");
        for z in [lang::SHOW_DEAD, lang::ABOVE, lang::BELOW, lang::PATH] { let l = a.fonts.lay(t(z), text(15), 999.0, 1); assert!(l.w < 185.0, "{} {}", t(z), l.w) }
    } }
    lang::set(0);
}
#[test] fn clicks_and_keys() {
    let _one = lang::tests::hold();
    let mut a = full(false);
    let even = a.cur().unwrap().graph.find("Even'").unwrap();
    // Ba khung nhìn khớp nhau: bấm chữ trong bài thì đồ thị và mã cùng chọn; bấm đồ thị thì bài cuộn tới.
    click(&mut a, |h| *h == Act::Decl(even));
    assert!(a.pick == Some(even) && a.hot() == Act::Decl(even));
    a.act(Act::Decl(even));
    a.up.insert("read", 400.0);
    click(&mut a, |h| *h == Act::Jump(even));
    assert!(a.pick == Some(even) && a.up["read"] == a.marks.iter().find(|m| m.0 == even).unwrap().1.min(a.long["read"]));
    a.escape(); assert!(a.pick.is_none());
    for i in (0..5).rev() { a.act(Act::Tab(4 - i)); click(&mut a, |h| *h == Act::Tab(i)); assert_eq!(a.tab, i) }
    // Bản đồ: lăn thì phóng quanh con trỏ, kéo thì dời.
    a.act(Act::Tab(2)); shot(&mut a, 1.0);
    let was = a.at.unwrap();
    let v = a.areas.iter().find(|r| r.1 == "map").unwrap().0;
    a.mouse = (v.x + 100.0 + M, v.y + 100.0 + M);
    a.wheel(60.0); a.pan(5.0, 0.0);
    let now = a.at.unwrap();
    assert!(now.2 > was.2 && ((100.0 - (now.0 - 5.0)) / now.2 - (100.0 - was.0) / was.2).abs() < 0.01);
    // Cài đặt và ngôn ngữ.
    click(&mut a, |h| *h == Act::Gear);
    click(&mut a, |h| *h == Act::Open("lang"));
    click(&mut a, |h| *h == Act::Lang(0));
    assert!(a.open.is_none() && a.settings);
    click(&mut a, |h| *h == Act::Agent(0)); click(&mut a, |h| *h == Act::Type(Field::Base));
    assert!(a.field == Field::Base && a.edit.text().starts_with("https") && a.place.is_some());
    a.escape(); assert!(a.settings && a.edit.text().is_empty());
    click(&mut a, |h| *h == Act::Ask);
    a.tab(false);
    assert_eq!(a.press(), Act::Uninstall);
    a.escape(); a.escape();
    assert!(!a.settings);
    // Tab đi hết các nút rồi dừng.
    shot(&mut a, 1.0);
    assert!((0..300).any(|_| a.tab(false)) || a.place.is_none());
    // Chỉ bài đang chạy, hoặc vừa dừng trong 30 phút, mới có đường tiến độ; sắp xếp rồi xoá bằng nút ba chấm.
    a.act(Act::Tab(0)); let on = |a: &App| a.tasks().iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    assert_eq!(on(&a), ["b2"]);
    let mut run = done(); (run.running, run.stage) = (true, 5); a.take(Arc::new(run)); assert_eq!(on(&a), ["a1", "b2"]);
    a.take(Arc::new(done())); assert_eq!(on(&a), ["a1", "b2"]);
    if let Some(old) = Instant::now().checked_sub(Duration::from_secs(1801)) { a.ended.insert("a1".into(), old); assert_eq!(on(&a), ["b2"]) }
    a.ended.insert("a1".into(), Instant::now()); a.act(Act::Tab(0));
    let ids = |a: &App| a.list.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    assert_eq!((ids(&a), a.tasks().len()), (vec!["a1".to_string(), "b2".into()], 2));
    click(&mut a, |h| *h == Act::Menu("b2".into())); click(&mut a, |h| *h == Act::Task(0));
    assert!(ids(&a) == ["b2", "a1"] && a.config().get("order").list().len() == 2 && a.open.is_none());
    a.act(Act::Menu("b2".into())); a.act(Act::Task(0)); assert_eq!(ids(&a), ["b2", "a1"]); // đã ở trên cùng
    a.act(Act::Menu("b2".into())); a.act(Act::Task(1)); assert_eq!(ids(&a), ["a1", "b2"]);
    click(&mut a, |h| *h == Act::Step("a1".into(), 3)); assert_eq!(a.tab, 2);
    a.act(Act::Tab(0)); click(&mut a, |h| *h == Act::Menu("a1".into())); click(&mut a, |h| *h == Act::Task(2)); click(&mut a, |h| *h == Act::Delete);
    assert!(a.list.len() == 1 && a.cur().is_none());
    a.take(Arc::new(done())); assert!(a.list.len() == 1); // tin muộn của bài đã xoá
    a.act(Act::Dark); a.stay((5, 6));
    assert!(a.config().b("dark") && a.spot() == Some((5, 6)));
}
/// Bật trang web thì gửi đúng lệnh; liên kết chưa có thì chưa chép được, có rồi thì chỉ hiện tên máy.
#[test] fn turns_the_website_on() {
    let _one = lang::tests::hold(); lang::set(3);
    let ((tx, got), (say, rx)) = (std::sync::mpsc::channel(), std::sync::mpsc::channel());
    let mut a = App::new(crate::obj! {}, true, tx, rx);
    a.settings = true;
    click(&mut a, |z| *z == Act::Web);
    assert!(matches!(got.try_recv(), Ok(Cmd::Web(true))) && a.web && !a.zones.iter().any(|z| z.1 == Act::Link));
    say.send(Event::Web(true, "https://ten-may-thu.trycloudflare.com/ma-bi-mat/".into())).unwrap(); a.drain();
    shot(&mut a, 1.0); assert!(a.zones.iter().any(|z| z.1 == Act::Link));
    save("trangweb", &shot(&mut a, 1.5));
    click(&mut a, |z| *z == Act::Web); assert!(matches!(got.try_recv(), Ok(Cmd::Web(false))) && !a.web && a.link.is_empty());
}
/// Gửi đề, khoá và lời dặn đi đúng chỗ; đề viết dở không mất; khoá không ở lại trong ô.
#[test] fn sends_the_right_thing() {
    let _one = lang::tests::hold();
    lang::set(3);
    let ((tx, got), (_e, rx)) = (std::sync::mpsc::channel(), std::sync::mpsc::channel());
    let mut a = App::new(crate::obj! {}, false, tx, rx);
    a.have = true; a.agents = vec![Pick::default(), Pick { cli: 1, base: "https://a.b".into(), ..Pick::default() }]; a.agents.remove(0);
    a.edit.set("đề đang viết");
    a.act(Act::Send); // chưa có khoá thì mở cài đặt
    assert!(a.settings && a.field == Field::Key);
    a.edit.set("khoa-bi-mat"); a.act(Act::Send);
    assert!(a.edit.text().is_empty() && matches!(got.try_recv(), Ok(Cmd::Key(0, k)) if k.open() == "khoa-bi-mat"));
    a.agents[0].key = true;
    a.act(Act::Back); assert_eq!(a.edit.text(), "đề đang viết");
    // Chọn mô hình: mở danh sách, bấm một cái, danh sách đóng và đề đang viết còn nguyên.
    (a.agents, a.models) = (vec![Pick { cli: 1, model: "a".into(), ..Pick::default() }], vec![vec!["a".into(), "b".into()]]);
    click(&mut a, |z| *z == Act::Open("model")); click(&mut a, |z| *z == Act::Model(1));
    assert!(a.open.is_none() && a.agents[0].model == "b" && matches!(got.try_recv(), Ok(Cmd::Agent(0, Tweak::Model(m))) if m == "b") && a.edit.text() == "đề đang viết");
    a.act(Act::Send); assert!(matches!(got.try_recv(), Ok(Cmd::New(s, 3, l)) if s == "đề đang viết" && l.is_empty()));
    a.take(Arc::new(half())); assert!(a.cur().is_some() && a.tab == 0);
    click(&mut a, |z| *z == Act::Halt("b2".into())); assert!(matches!(got.try_recv(), Ok(Cmd::Halt(id)) if id == "b2"));
    a.act(Act::Tab(3));
    let mut end = done(); end.id = "b2".into();
    a.take(Arc::new(end)); assert_eq!(a.tab, 1);
    a.take(Arc::new(half())); a.act(Act::Tab(0));
    a.edit.set("thử quy nạp"); a.act(Act::Send);
    assert!(matches!(got.try_recv(), Ok(Cmd::Say(id, s, l)) if id == "b2" && s == "thử quy nạp" && l.is_empty()));
    // Hỏi đáp: bấm một gợi ý là gửi câu đó; bấm chốt đề thì bắt đầu giải; bài đã chốt thì không còn nút.
    let mut ask = asking(); a.take(Arc::new(ask.clone())); a.act(Act::Pick("d4".into())); a.act(Act::Tab(0));
    click(&mut a, |z| *z == Act::Reply("Số nguyên".into())); assert!(matches!(got.try_recv(), Ok(Cmd::Say(id, s, _)) if id == "d4" && s == "Số nguyên"));
    ask.tell("ai", "form", "Cho a, b ∈ ℤ chẵn. Chứng minh a + b chẵn."); a.take(Arc::new(ask.clone())); shot(&mut a, 1.0); assert!(!a.zones.iter().any(|z| matches!(z.1, Act::Reply(_))));
    click(&mut a, |z| *z == Act::Go("d4".into())); assert!(matches!(got.try_recv(), Ok(Cmd::Go(id)) if id == "d4"));
    a.act(Act::Pick("b2".into()));
    // Nói: chữ nghe được nối sau phần đã gõ; người dùng sửa tay thì thôi nghe.
    a.act(Act::Mic); assert!(a.settings && a.open == Some("voice")); a.act(Act::Voice(4)); assert!(matches!(got.try_recv(), Ok(Cmd::Voice(Some(3))))); a.act(Act::Back);
    a.edit.set("đã gõ"); a.act(Act::Mic); assert!(matches!(got.try_recv(), Ok(Cmd::Mic(true))));
    a.on_air = true;
    a.heard("Xin"); a.heard("Xin chào"); assert_eq!(a.edit.text(), "đã gõ Xin chào");
    a.edit.set("sửa tay"); a.heard("Xin chào bạn");
    assert!(a.edit.text() == "sửa tay" && !a.on_air && matches!(got.try_recv(), Ok(Cmd::Mic(false))));
    // Chỉ có tệp, không có chữ vẫn gửi được, và tệp không dính sang lần sau.
    a.edit.set(""); a.pins = vec!["a.png".into()]; a.act(Act::Send);
    assert!(a.pins.is_empty() && matches!(got.try_recv(), Ok(Cmd::Say(_, s, l)) if s.is_empty() && l == ["a.png"]));
    // Tin gõ dở ở bài nào nằm lại bài đó.
    a.take(Arc::new(third())); a.edit.set("dở dang"); a.act(Act::Pick("c3".into())); assert!(a.edit.text().is_empty());
    click(&mut a, |z| *z == Act::Go("c3".into())); assert!(matches!(got.try_recv(), Ok(Cmd::Go(id)) if id == "c3"));
    a.act(Act::Pick("b2".into())); assert_eq!(a.edit.text(), "dở dang"); a.edit.set("");
    // Đổi ngôn ngữ thì bài đã xong được kể lại đúng một lần.
    a.take(Arc::new(done())); a.act(Act::Pick("a1".into())); assert!(got.try_recv().is_err() && a.tab == 1);
    for pdf in [true, false] { click(&mut a, |z| *z == Act::View(pdf)); click(&mut a, |z| *z == Act::Export); assert!(matches!(got.try_recv(), Ok(Cmd::Export(n, b)) if n == if pdf { "Tổng hai số chẵn.pdf" } else { "Tổng hai số chẵn.tex" } && b.starts_with(b"%PDF") == pdf && b.len() > 900)); a.saving = false; a.act(Act::Wide); shot(&mut a, 1.0); a.view.as_mut().unwrap().all(); let s = a.view.as_ref().unwrap().text(); assert!(s.contains("Tổng của hai số chẵn") && s.contains('\n'), "{s}"); a.escape(); assert!(a.view.is_none()) }
    a.act(Act::Lang(2)); assert!(matches!(got.try_recv(), Ok(Cmd::Save(_)))); assert!(matches!(got.try_recv(), Ok(Cmd::Tell(id, 2)) if id == "a1"));
    a.act(Act::Pick("a1".into())); assert!(got.try_recv().is_err());
    click(&mut a, |z| *z == Act::Slim); assert!(a.slim && matches!(got.try_recv(), Ok(Cmd::Save(v)) if v.b("slim")));
    shot(&mut a, 1.0); assert!(!a.zones.iter().any(|z| matches!(z.1, Act::Pick(_))));
    click(&mut a, |z| *z == Act::Slim); assert!(!a.slim); let _ = got.try_recv();
    // Thêm, sửa, xoá đúng agent đang mở; ô khoá để trống là bỏ khoá.
    a.agents = vec![Pick { cli: 1, key: true, ..Pick::default() }, Pick::default()]; a.who = 9; a.act(Act::Gear); click(&mut a, |z| *z == Act::Agent(1));
    click(&mut a, |z| *z == Act::Open("cli")); click(&mut a, |z| *z == Act::Tool(2)); assert!(matches!(got.try_recv(), Ok(Cmd::Agent(1, Tweak::Cli(2)))));
    click(&mut a, |z| *z == Act::Type(Field::Base)); a.edit.set("https://c.d"); a.act(Act::Send); assert!(matches!(got.try_recv(), Ok(Cmd::Agent(1, Tweak::Base(b))) if b == "https://c.d"));
    click(&mut a, |z| *z == Act::Type(Field::Key)); a.act(Act::Send); assert!(got.try_recv().is_err());
    a.links[0] = Link::Out; click(&mut a, |z| *z == Act::Repair); assert!(matches!(got.try_recv(), Ok(Cmd::Repair(0)))); a.links[0] = Link::Ready;
    click(&mut a, |z| *z == Act::Less); assert!(matches!(got.try_recv(), Ok(Cmd::Agent(1, Tweak::Less))));
    click(&mut a, |z| *z == Act::Agent(0)); click(&mut a, |z| *z == Act::Type(Field::Key)); a.act(Act::Send); assert!(matches!(got.try_recv(), Ok(Cmd::Key(0, k)) if k.open().is_empty()));
    click(&mut a, |z| *z == Act::More); assert!(matches!(got.try_recv(), Ok(Cmd::Agent(_, Tweak::More))));
    lang::set(0);
}
/// Bản in của bốn thứ tiếng, để mở ra xem: `target/in-*.pdf` và `.tex`.
#[test] fn prints() {
    let _one = lang::tests::hold();
    for (i, code) in lang::CODES.iter().enumerate() {
        lang::set(i);
        let mut a = full(false);
        let mut p = done();
        p.issues = vec!["n = 0 chưa được nhắc tới".into()];
        p.text.cards[0].text += &["\nEvery even number.", "\n每个偶数都是两个相等的数之和。", "\nКаждое чётное число.", "\nMọi số chẵn đều thế."][i].repeat(30);
        for k in p.text.proof.iter_mut().filter(|k| !k.title.is_empty()) { k.text = format!("Với mọi *n*, số 2*n* là chẵn.\n\n{}", k.text) }
        let l = paper::blocks(&p);
        // Bản in chỉ có lời giải: không ghi chú của người chấm, không cảnh báo.
        let all = format!("{l:?}");
        assert!(paper::ready(&p) && !all.contains("chưa được nhắc") && !all.contains("gpt-6.3"));
        let b = print(&mut a.fonts, &l).unwrap();
        assert!(b.starts_with(b"%PDF") && b.len() < 900_000, "{}", b.len());
        let d = concat!(env!("CARGO_MANIFEST_DIR"), "/target");
        std::fs::write(format!("{d}/in-{code}.pdf"), b).unwrap();
        std::fs::write(format!("{d}/in-{code}.tex"), crate::engine::paper::tex(&l, i)).unwrap();
    }
    lang::set(0);
}
/// Mẫu LaTeX dịch được bằng `xelatex` thật của máy, đủ bốn thứ tiếng, không thiếu chữ nào: `cargo test real_tex -- --ignored`
#[test] #[ignore] fn real_tex() {
    let _one = lang::tests::hold();
    let l: Vec<String> = (0..4).map(|i| { lang::set(i); let mut p = done(); p.text.intro = ["Every even number.", "每个偶数都是两个相等的数之和。", "Каждое чётное число.", "Đề: ặ ữ ẫ."][i].repeat(9); if i == 1 { p.text.title = "两个偶数之和".into(); p.text.subtitle.clear(); for c in p.text.cards.iter_mut().chain(&mut p.text.proof) { (c.title, c.text) = ("偶数".into(), "设 *a* = 2*k*，则 x^{2} ≤ √2：\n:: ∃ k ∈ ℕ, a + b = 2(k + l)".into()) } p.issues.clear() } for x in crate::engine::paper::SIGNS.split('|') { p.text.proof[0].text += &format!("\n:: a = {} b", x.chars().next().unwrap()) } crate::engine::paper::tex(&paper::blocks(&p), i) }).collect();
    lang::set(0);
    let d = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/tex"));
    std::fs::create_dir_all(&d).unwrap();
    std::thread::scope(|s| for (x, code) in l.iter().zip(lang::CODES) { let d = &d; s.spawn(move || {
        std::fs::write(d.join(format!("{code}.tex")), x).unwrap();
        let o = std::process::Command::new("xelatex").current_dir(d).args(["-no-shell-escape", "-interaction=nonstopmode", "-halt-on-error", &format!("{code}.tex")]).output().unwrap();
        let log = String::from_utf8_lossy(&std::fs::read(d.join(format!("{code}.log"))).unwrap()).into_owned();
        assert!(o.status.success() && !log.contains("Missing character"), "{code}: {}", log.lines().filter(|l| l.starts_with('!') || l.contains("Missing")).take(5).collect::<Vec<_>>().join(" / "));
    }); });
}
/// Bấm loạn: hàng trăm thao tác ngẫu nhiên, lặp lại được nhờ hạt giống cố định. Phần xử lý không nối vào nên không có hành động thật nào xảy ra.
#[test] fn survives_random_use() {
    let _one = lang::tests::hold();
    let (mut a, mut n) = (full(false), 7u32);
    let mut any = |k: u32| { n ^= n << 13; n ^= n >> 17; n ^= n << 5; n % k };
    for step in 0..250 {
        shot_in(&mut a, [1.0, 1.25, 1.5][any(40) as usize / 19], [ROOM, (800.0, 500.0), (1300.0, 700.0)][any(3) as usize]);
        for z in &a.zones { assert!(z.0.r >= z.0.x && z.0.b >= z.0.y && !z.0.x.is_nan(), "bước {step}: vùng bấm hỏng {:?}", z.1) }
        if a.list.is_empty() { a.gone.clear(); a.take(Arc::new(done())); a.take(Arc::new(half())) }
        a.quit = false;
        match any(11) {
            0 => a.wheel(any(400) as f32 - 200.0),
            1 => { a.tab(any(2) == 0); }
            2 => a.escape(),
            3 => { let p = a.press(); a.act(p) }
            4 => { let t = ["", "a", "Xin chào", "a\nb\n\nc", "👨‍👩‍👧 مرحبا"][any(5) as usize]; a.edit.set(t); a.act(Act::Send) }
            5 => a.pan(any(300) as f32 - 150.0, any(300) as f32 - 150.0),
            _ => if !a.zones.is_empty() { let r = a.zones[any(a.zones.len() as u32) as usize].0; a.mouse = ((r.x + r.r) / 2.0, (r.y + r.b) / 2.0); let h = a.hit(); a.act(h) }
        }
    }
    lang::set(0);
}
/// Chữ lạ và rất dài: không sập, không tràn khung.
#[test] fn survives_odd_text() {
    let _one = lang::tests::hold();
    let mut a = full(true);
    let long = "không-có-dấu-cách".repeat(400);
    for s in ["", " ", "\n\n\n", "\0\u{1}\u{202e}\u{feff}", "e\u{301}\u{302}\u{303}", "👨‍👩‍👧‍👦🇻🇳", "\u{10ffff}", "العربية עברית ไทย", "[[", ":: \n^{", &long] {
        let l = a.fonts.lay(s, text(15), 200.0, 99);
        assert!(l.w <= 201.0 && l.h.is_finite(), "{:.20} rộng {}", s, l.w);
        let mut p = done();
        (p.title, p.input, p.error, p.code) = (s.into(), s.into(), s.into(), s.into());
        for c in p.text.cards.iter_mut().chain(&mut p.text.proof) { c.text = s.into(); c.title = s.into() }
        p.say("x", "say", s); p.say("x", "lean", s);
        a.take(Arc::new(p));
        for i in 0..5 { a.act(Act::Tab(i)); shot(&mut a, 1.0); }
        let l = paper::blocks(&a.cur().unwrap()); assert!(print(&mut a.fonts, &l).is_some(), "{:?}", crate::engine::paper::tex(&l, 0).split_once("begin{document}").map(|x| x.1.chars().take(400).collect::<String>()));
    }
}
/// Cấu hình sai kiểu vẫn mở được.
#[test] fn survives_bad_config() {
    for s in ["null", "[]", r#"{"at":["x"],"dark":7,"lang":{}}"#, r#"{"at":[1e300,-1e300]}"#] {
        let ((tx, _), (_, rx)) = (std::sync::mpsc::channel(), std::sync::mpsc::channel());
        let mut a = App::new(crate::engine::json::parse(s).unwrap(), false, tx, rx);
        shot(&mut a, 1.0); a.spot(); a.config();
    }
}
/// Chữ đủ rõ trên nền ở cả hai giao diện, theo cách tính tương phản WCAG.
#[test] fn readable_colours() {
    let lum = |c: u32| [(16, 0.2126), (8, 0.7152), (0, 0.0722)].iter().map(|(s, k)| { let v = (c >> s & 255) as f64 / 255.0; k * if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }).sum::<f64>();
    for th in [super::super::theme::LIGHT, super::super::theme::DARK] { for bg in [th.bg, th.card] {
        for (what, c, least) in [("ink", th.ink, 7.0), ("dim", th.dim, 4.0), ("accent", th.accent, 4.5), ("red", th.red, 4.5), ("green", th.green, 4.5), ("amber", th.amber, 4.5)] {
            let (a, b) = (lum(c), lum(bg));
            let k = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(k >= least, "{what}: {k:.1}, cần {least}");
        }
    } }
}
/// Tốc độ vẽ, chỉ tính ở bản release: `cargo test --release speed -- --nocapture`
#[test] fn speed() {
    if cfg!(debug_assertions) { return }
    for (k, name) in [(0, "chat"), (1, "bài đọc"), (2, "bản đồ"), (3, "hội đồng"), (4, "mã")] { for s in [1.0, 1.5, 2.0] {
        let mut a = full(true);
        a.act(Act::Tab(k));
        let (mut px, w, h) = shot(&mut a, s);
        let mut l: Vec<f64> = (0..60).map(|_| { let t = Instant::now(); a.paint(&mut px, w, h); t.elapsed().as_secs_f64() * 1000.0 }).collect();
        l.sort_by(f64::total_cmp);
        println!("{name}, tỉ lệ {s}: thường {:.2} ms, chậm {:.2} ms", l[30], l[56]);
        assert!(l[30] < 12.0, "vẽ quá chậm, chuyển động sẽ giật");
    } }
}
