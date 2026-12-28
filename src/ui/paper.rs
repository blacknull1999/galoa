//! Bản in của lời giải: gom phần lời văn đã hoàn thiện thành một bài báo, rồi ghi các trang mà `tex` đã dàn thành tệp PDF.
use super::{font::Fonts, lang::{self, t}, tex::Chars};
use crate::engine::{graph::State, paper::{pdf, plain, Block, Figure, Kind, Page}, project::Project};

/// Mọi bước đã kết thúc và có lời văn để in, kể cả khi bài chưa chứng minh được.
pub fn ready(p: &Project) -> bool { p.stage >= crate::engine::project::STAGES && !p.running && !(p.text.title.is_empty() && p.text.cards.is_empty() && p.text.proof.is_empty()) }
/// Bố cục bài báo: tên, tóm tắt, bài toán, định nghĩa, định lý, bổ đề, chứng minh.
pub fn blocks(p: &Project) -> Vec<Block> {
    let (g, x) = (&p.graph, &p.text);
    let label = |k: lang::T, i: usize, title: &str| { let n = title.trim().trim_end_matches('.'); lang::with(k, &if n.is_empty() { i.to_string() } else { format!("{i} ({})", plain(n)) }) };
    let mut o = vec![Block::Title(plain(if x.title.is_empty() { &p.title } else { &x.title }))];
    if !x.subtitle.is_empty() { let s = plain(x.subtitle.trim()); o.push(Block::Item(Kind::Abstract, t(lang::ABSTRACT).into(), if s.ends_with(['.', '!', '?', '。']) { s } else { s + if lang::now() == 1 { "。" } else { "." } })) }
    if !p.pasted { o.push(Block::Head(t(lang::PROBLEM).into())); o.push(Block::Text(plain(if x.intro.is_empty() { &p.input } else { &x.intro }))) }
    if !p.geo.is_empty() {
        // Các ý chung một đề thì chỉ cần một hình.
        let l: Vec<_> = p.geo.iter().enumerate().filter(|(i, g)| !g.dots.is_empty() && !p.geo[..*i].iter().any(|h| h.given == g.given)).map(|g| Figure::plain(g.1)).collect();
        for l in l.chunks(3) { o.push(Block::Figures(l.to_vec())) }
        for k in &x.cards { o.push(Block::Head(t(lang::RESULT).into())); o.push(Block::Item(Kind::Theorem, t(lang::THEOREM).into(), plain(&k.text))) }
        for k in &x.proof { o.push(Block::Head(t(lang::PROOF).into())); let mut l = told(p, &plain(&k.text)); while matches!(l.first(), Some(Block::Figures(_))) { o.push(l.remove(0)) } o.push(Block::Proof(t(lang::QED).into(), l)) }
        for (i, g) in p.geo.iter().enumerate() {
            o.push(Block::Head(if p.geo.len() > 1 { format!("{} {}", t(lang::STEPS), i + 1) } else { t(lang::STEPS).into() }));
            let mut l = vec![];
            for e in &g.extra { l.push(format!("{}: {}.", e.0, lang::claim(&e.1))) }
            for r in &g.rows { l.push(format!("({}) {}, {}{}.", r.no, lang::claim(&r.claim), lang::rule(&r.rule), if r.uses.is_empty() { String::new() } else { format!(": {}", lang::claim(&r.uses)) })) }
            if g.dots.is_empty() { o.extend(l.into_iter().map(Block::Text)) } else { o.push(Block::Side(Figure::part(g, lang::claim(&g.goal)), l)) }
        }
        return o;
    }
    let defs: Vec<_> = x.cards.iter().filter(|k| k.name != p.goal).collect();
    if !defs.is_empty() { o.push(Block::Head(t(lang::DEFS).into())) }
    for (i, k) in defs.iter().enumerate() { o.push(Block::Item(Kind::Definition, label(lang::DEFINITION, i + 1, &k.title), plain(&k.text))) }
    if let Some(k) = x.cards.iter().find(|k| k.name == p.goal) { o.push(Block::Head(t(if g.solved() { lang::RESULT } else { lang::OPEN }).into())); o.push(Block::Item(Kind::Theorem, t(lang::THEOREM).into(), plain(&k.text))) }
    let mut live: Vec<usize> = g.live().filter(|&i| g.nodes[i].kind == "theorem").collect();
    live.sort_by_key(|&i| (g.nodes[i].depth, g.nodes[i].from));
    // Phần chưa chứng minh được đứng riêng và không mang dấu hết chứng minh.
    let gap: Vec<_> = live.iter().filter(|&&i| Some(i) != g.goal && g.nodes[i].state == State::Open).filter_map(|&i| x.proof.iter().find(|k| k.name == g.nodes[i].name)).collect();
    for (i, k) in gap.iter().enumerate() { if i == 0 { o.push(Block::Head(t(lang::WAITING).into())) } o.push(Block::Item(Kind::Definition, label(lang::LEMMA, i + 1, &k.title), plain(&k.text))) }
    let of = |main: bool| live.iter().filter(|&&i| (Some(i) == g.goal) == main && g.nodes[i].state != State::Open).filter_map(|&i| x.proof.iter().find(|k| k.name == g.nodes[i].name)).collect::<Vec<_>>();
    let (lemmas, main) = (of(false), of(true));
    if !lemmas.is_empty() { o.push(Block::Head(t(lang::LEMMAS).into())) }
    // Đoạn đầu của bổ đề là phát biểu, phần sau dòng trống là chứng minh. Bài lưu từ bản cũ không tách được thì để nguyên một khối.
    for (i, k) in lemmas.iter().enumerate() {
        let (l, s) = (label(lang::LEMMA, gap.len() + i + 1, &k.title), plain(&k.text));
        match s.split_once("\n\n").filter(|_| !k.title.is_empty()) { Some((a, b)) => { o.push(Block::Item(Kind::Theorem, l, a.into())); o.push(Block::Item(Kind::Proof, t(lang::QED).into(), b.trim().into())) } None => o.push(Block::Item(Kind::Proof, l, s)) }
    }
    if !main.is_empty() { o.push(Block::Head(t(lang::PROOF).into())) }
    for k in main { o.push(Block::Item(if g.solved() { Kind::Proof } else { Kind::Definition }, t(lang::QED).into(), plain(&k.text))) }
    o
}
/// Lời chứng minh của bài hình, đầu mỗi ý có hình của ý đó. Bài một ý, hoặc không nhận ra chỗ bắt đầu của từng ý, thì các hình đứng ngay đầu.
fn told(p: &Project, s: &str) -> Vec<Block> {
    let l: Vec<&str> = s.split("\n\n").filter(|s| !s.trim().is_empty()).collect();
    let show = |g: &crate::engine::project::Part| Figure::part(g, lang::claim(&g.goal));
    let short = |s: &str| s.chars().count() <= 40 && !s.contains(['\n', '=', ':']);
    // Tìm "a)", "b)"… theo thứ tự; không có thì tìm các dòng ngắn đứng riêng, đúng bằng số ý.
    let mut from = 0;
    let mut at: Vec<usize> = p.geo.iter().enumerate().map_while(|(i, _)| { let k = format!("{})", (b'a' + i.min(25) as u8) as char); from += l.get(from..)?.iter().position(|s| s.chars().take(12).collect::<String>().to_lowercase().contains(&k))? + 1; Some(from - 1) }).collect();
    if at.len() < p.geo.len() { at = (0..l.len()).filter(|&i| short(l[i])).collect() }
    let figures = |l: Vec<Figure>| Some(l).filter(|l| l.iter().all(|f| !f.dots.is_empty())).map(Block::Figures);
    let mut o = vec![];
    if p.geo.len() < 2 || at.len() != p.geo.len() {
        for g in p.geo.chunks(3) { o.extend(figures(g.iter().map(show).collect())) }
        o.push(Block::Text(l.join("\n\n")));
        return o;
    }
    let mut from = 0;
    for (i, g) in at.into_iter().zip(&p.geo) {
        // Dòng đầu chỉ là tên ý thì hình đứng dưới nó.
        let i = i + short(l[i]) as usize;
        if i > from { o.push(Block::Text(l[from..i].join("\n\n"))) }
        o.extend(figures(vec![show(g)]));
        from = i;
    }
    o.push(Block::Text(l[from..].join("\n\n")));
    o
}
/// Ghi các trang đã dàn thành tệp PDF.
pub fn file(f: &mut Fonts, l: &[Block], pages: &[Page], chars: Chars) -> Option<Vec<u8>> {
    let fonts = chars.into_iter().filter_map(|(k, c)| Some((k, f.source(k, c)?))).collect();
    let title = l.iter().find_map(|b| if let Block::Title(s) = b { Some(s.as_str()) } else { None }).unwrap_or("");
    pdf(title, pages, &fonts)
}
/// Tên tệp gợi ý: bỏ những ký tự hệ điều hành không nhận.
pub fn name(p: &Project, ext: &str) -> String { let s: String = crate::engine::paper::flat(&p.title).chars().map(|c| if c.is_control() || "\\/:*?\"<>|{}^".contains(c) { ' ' } else { c }).take(60).collect(); let s = s.split_whitespace().collect::<Vec<_>>().join(" "); let s = s.trim_matches('.'); format!("{}.{ext}", if s.is_empty() { "galoa-math" } else { s }) }
