//! Đọc bản TeX theo mẫu `assets/mau.tex` rồi dàn ra trang A4. Bản TeX là bản gốc duy nhất, trang in và PDF đều từ đây mà ra.
//! Hai phần lõi viết theo TeX (đọc trong mã Tectonic, giấy phép MIT): đặt công thức theo bảng MATH của phông, và chọn chỗ ngắt dòng cho cả đoạn cùng lúc.
use super::font::{Fonts, Glyph};
use crate::engine::{paper::{sign_at, Mark, Page, A4, PENS, WIDE, WORDS}, project::Mark as Stroke};
use std::collections::HashMap;

/// Hình nào của phông nào là chữ gì, để chép được chữ từ trang.
pub type Chars = HashMap<u8, HashMap<u16, char>>;
const UP: usize = 5; // kiểu chữ in: đứng, đậm, nghiêng, toán
const BOLD: usize = 6;
const LEAN: usize = 7;
const MATH: usize = 8;
const SIZE: f32 = 13.0;
const SIDE: f32 = 56.7; // 2 cm
const END: f32 = A4.1 - SIDE;

// ---- Đọc TeX ----
#[derive(Clone, Copy, PartialEq, Debug)] enum Class { Ord, Op, Bin, Rel, Open, Close, Punct, Inner }
use Class::*;
#[derive(Clone, Debug)] enum Kind { Sign(char, Class), Name(String), Text(String), Root(Vec<Node>), Over(Vec<Node>, Vec<Node>), Group(Vec<Node>) }
#[derive(Clone, Debug)] struct Node { k: Kind, up: Vec<Node>, down: Vec<Node> }
#[derive(Clone, Debug)] enum Bit { Char(char, bool), Math(Vec<Node>) }
#[derive(Clone, Debug)] enum Part { Title(Vec<Bit>), Head(Vec<Bit>), /** Nhãn, lời, kiểu môi trường, thụt đầu dòng, có ô hết chứng minh. */ Para(Vec<Bit>, Vec<Bit>, Env, bool, bool), /** Công thức đứng riêng, có đánh số hay không. */ Show(Vec<Node>, bool), Figures(Vec<Figure>), /** Các đoạn ngắn bên trái, hình bên phải. */ Side(f32, Vec<Vec<Bit>>, Figure) }
/// Hình đứng cạnh nhau: phần bề rộng trang, câu ghi, nét, và tên điểm kèm chỗ đặt. Toạ độ như trong TeX, `y` đi lên.
#[derive(Clone, Debug)] struct Figure { share: f32, say: Vec<Bit>, lines: Vec<Stroke>, names: Vec<(f32, f32, Vec<Node>)> }
#[derive(Clone, Copy, PartialEq, Debug)] enum Env { Body, Abstract, Definition, Theorem, Proof }

fn class(c: char) -> Class {
    match c {
        '=' | '<' | '>' | ':' | '≤' | '≥' | '≠' | '≡' | '≢' | '≈' | '∼' | '≅' | '∈' | '∉' | '∋' | '⊂' | '⊆' | '⊃' | '⊇' | '→' | '←' | '↔' | '⇒' | '⇐' | '⇔' | '↦' | '⟹' | '⟺' | '∣' | '∤' | '∥' | '⊥' | '∴' | '∵' => Rel,
        '+' | '−' | '·' | '⋅' | '×' | '÷' | '±' | '∓' | '∘' | '⊕' | '⊗' | '∪' | '∩' | '∖' | '∧' | '∨' => Bin,
        '∑' | '∏' | '∫' => Op, '(' | '[' | '{' | '⌊' | '⌈' | '⟨' => Open, ')' | ']' | '}' | '⌋' | '⌉' | '⟩' => Close, ',' | ';' => Punct, '⋯' | '…' => Inner, _ => Ord,
    }
}
struct Read<'a> { c: &'a [char], i: usize }
impl Read<'_> {
    fn eat(&mut self, s: &str) -> bool { let ok = self.c[self.i..].iter().copied().take(s.chars().count()).eq(s.chars()); if ok { self.i += s.chars().count() } ok }
    /// Phần trong cặp ngoặc nhọn đứng ngay đây.
    fn group(&mut self) -> Option<Vec<char>> {
        if !self.eat("{") { return None }
        let (from, mut n) = (self.i, 1);
        while n > 0 { match self.c.get(self.i)? { '\\' => self.i += 1, '{' => n += 1, '}' => n -= 1, _ => {} } self.i += 1 }
        Some(self.c.get(from..self.i - 1)?.to_vec())
    }
    fn name(&mut self) -> String { let s: String = self.c[self.i..].iter().take_while(|c| c.is_ascii_alphabetic()).collect(); self.i += s.len(); s }
    fn space(&mut self) { while self.c.get(self.i) == Some(&' ') { self.i += 1 } }
}
fn math(c: &[char]) -> Option<Vec<Node>> {
    let (mut r, mut o) = (Read { c, i: 0 }, Vec::<Node>::new());
    let node = |k| Node { k, up: vec![], down: vec![] };
    while let Some(&x) = c.get(r.i) {
        if x == ' ' || x == '\n' { r.i += 1; continue }
        if matches!(x, '^' | '_') {
            r.i += 1;
            let g = if c.get(r.i) == Some(&'{') { r.group()? } else { r.i += 1; vec![*c.get(r.i - 1)?] };
            // Chỉ số không có gì đứng trước thì bám vào một chỗ trống.
            if o.is_empty() { o.push(node(Kind::Group(vec![]))) }
            let (l, n) = (math(&g)?, o.last_mut()?);
            if x == '^' { n.up.extend(l) } else { n.down.extend(l) }
            continue;
        }
        if x == '\'' { r.i += 1; if o.is_empty() { o.push(node(Kind::Group(vec![]))) } o.last_mut()?.up.push(node(Kind::Sign('′', Ord))); continue }
        if x == '{' { let g = r.group()?; o.push(node(Kind::Group(math(&g)?))); continue }
        if x != '\\' { r.i += 1; let y = if x == '-' { '−' } else { x }; o.push(node(Kind::Sign(y, class(y)))); continue }
        if let Some((y, n)) = sign_at(&c[r.i..]) { r.i += n; o.push(node(Kind::Sign(y, class(y)))); continue }
        r.i += 1;
        let w = r.name();
        o.push(node(match w.as_str() {
            "" => { r.i += 1; let y = *c.get(r.i - 1)?; Kind::Sign(y, class(y)) }
            "text" => Kind::Text(plain(&r.group()?)?),
            "sqrt" => Kind::Root(math(&r.group()?)?),
            "frac" => { let a = math(&r.group()?)?; r.space(); Kind::Over(a, math(&r.group()?)?) }
            w if WORDS.contains(&w) => Kind::Name(w.into()),
            _ => return None,
        }));
    }
    Some(o)
}
/// Chữ thường, không có công thức bên trong.
fn plain(c: &[char]) -> Option<String> { text(c, false)?.into_iter().map(|b| if let Bit::Char(c, _) = b { Some(c) } else { None }).collect() }
fn text(c: &[char], lean: bool) -> Option<Vec<Bit>> {
    let (mut r, mut o) = (Read { c, i: 0 }, vec![]);
    while let Some(&x) = c.get(r.i) {
        r.i += 1;
        match x {
            '$' => { let n = (r.i..c.len()).find(|&k| c[k] == '$' && c[k - 1] != '\\')?; o.push(Bit::Math(math(&c[r.i..n])?)); r.i = n + 1 }
            '\\' => {
                let w = r.name();
                let y = match w.as_str() {
                    "" => { r.i += 1; let y = *c.get(r.i - 1)?; if matches!(y, '^' | '~') { r.eat("{}"); } y }
                    "emph" => { o.extend(text(&r.group()?, !lean)?); continue }
                    "textbackslash" => '\\', "textless" => '<', "textgreater" => '>', "textbar" => '|', _ => return None,
                };
                if !w.is_empty() { r.eat("{}"); }
                o.push(Bit::Char(y, lean));
            }
            '{' | '}' => {}
            _ => o.push(Bit::Char(if x == '\n' { ' ' } else { x }, lean)),
        }
    }
    Some(o)
}
fn figure(head: &str, lines: &mut dyn Iterator<Item = &str>) -> Option<Figure> {
    let c: Vec<char> = head.chars().collect();
    let mut r = Read { c: &c, i: 0 };
    let mut o = Figure { share: r.group()?.iter().collect::<String>().parse().ok()?, say: text(&r.group()?, false)?, lines: vec![], names: vec![] };
    loop {
        let l = lines.next()?;
        if l == "\\end{gmfigure}" { return Some(o) }
        let (pen, x) = l.split_once('[')?.1.split_once(']')?;
        let (x, name) = x.split_once('{').unwrap_or((x, ""));
        let at: Vec<f32> = x.split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').filter_map(|n| n.parse().ok()).collect();
        if pen == "gmname" { o.names.push((*at.first()?, *at.get(1)?, math(&name.split('$').nth(1)?.chars().collect::<Vec<_>>())?)); continue }
        let look = PENS.iter().position(|p| p.0 == pen)?;
        let at = if pen == "gmdot" { vec![*at.first()?, *at.get(1)?, 1.8] } else { at };
        if !matches!(at.len(), 3 | 4 | 6) { return None }
        o.lines.push(Stroke { look: look as u8, at });
    }
}
/// Thân bài của mẫu. Gặp lệnh ngoài mẫu thì None, để không in sai mà không báo.
fn body(s: &str) -> Option<Vec<Part>> {
    let s = s.split_once("\\begin{document}")?.1.split_once("\\end{document}")?.0;
    let group = |l: &str| -> Option<Vec<char>> { let c: Vec<char> = l.chars().collect(); Read { c: &c, i: 0 }.group() };
    let (mut o, mut para, mut env, mut label, mut fresh) = (vec![], String::new(), Env::Body, vec![], true);
    let mut lines = s.lines().map(str::trim);
    fn end(o: &mut Vec<Part>, para: &mut String, env: Env, label: &mut Vec<Bit>, fresh: bool, last: bool) -> Option<()> {
        let c: Vec<char> = std::mem::take(para).trim().chars().collect();
        if !c.is_empty() || !label.is_empty() || last { let first = !label.is_empty(); o.push(Part::Para(std::mem::take(label), text(&c, env == Env::Theorem)?, env, fresh && !first && env != Env::Abstract, last)) }
        Some(())
    }
    while let Some(l) = lines.next() {
        if l.is_empty() { end(&mut o, &mut para, env, &mut label, fresh, false)?; fresh = true; }
        else if let Some(x) = l.strip_prefix("\\gmtitle") { o.push(Part::Title(text(&group(x)?, false)?)) }
        else if let Some(x) = l.strip_prefix("\\section") { o.push(Part::Head(text(&group(x)?, false)?)) }
        else if l == "\\begin{gmfigures}" {
            end(&mut o, &mut para, env, &mut label, fresh, false)?;
            let mut v = vec![];
            loop { let l = lines.next()?; if l == "\\end{gmfigures}" { break } v.push(figure(l.strip_prefix("\\begin{gmfigure}")?, &mut lines)?) }
            o.push(Part::Figures(v));
            fresh = true;
        }
        else if l == "\\begin{gmside}" {
            end(&mut o, &mut para, env, &mut label, fresh, false)?;
            let mut v = vec![String::new()];
            let left = lines.next()?.strip_prefix("\\begin{gmleft}{")?.strip_suffix('}')?.parse().ok()?;
            loop { let l = lines.next()?; if l == "\\end{gmleft}" { break } if l.is_empty() { v.push(String::new()) } else { let s = v.last_mut()?; *s += l; s.push(' ') } }
            let v = v.iter().filter(|s| !s.is_empty()).map(|s| text(&s.trim().chars().collect::<Vec<_>>(), false)).collect::<Option<_>>()?;
            let g = figure(lines.next()?.strip_prefix("\\begin{gmfigure}")?, &mut lines)?;
            if lines.next()? != "\\end{gmside}" { return None }
            o.push(Part::Side(left, v, g));
            fresh = true;
        }
        else if let Some(star) = l.strip_prefix("\\begin{equation").and_then(|x| x.strip_suffix('}')) {
            end(&mut o, &mut para, env, &mut label, fresh, false)?;
            let mut m = String::new();
            loop { let l = lines.next()?; if l.starts_with("\\end{equation") { break } m += l; m.push(' '); }
            o.push(Part::Show(math(&m.chars().collect::<Vec<_>>())?, star.is_empty()));
            fresh = false;
        }
        else if let Some(x) = l.strip_prefix("\\begin{gm") {
            let (n, x) = x.split_once('}')?;
            env = match n { "abstract" => Env::Abstract, "definition" => Env::Definition, "theorem" => Env::Theorem, "proof" => Env::Proof, _ => return None };
            label = text(&group(x)?, false)?;
        }
        else if l.starts_with("\\end{gm") { end(&mut o, &mut para, env, &mut label, fresh, env == Env::Proof)?; env = Env::Body; fresh = true }
        else { para += l; para.push(' ') }
    }
    end(&mut o, &mut para, env, &mut label, fresh, false)?;
    Some(o)
}

// ---- Đặt công thức ----
/// Một ô đã dàn; gốc toạ độ là đầu đường chân, `y` đi xuống. `lean` là phần chữ nghiêng nhô quá bề rộng.
#[derive(Clone, Debug, Default)] struct Tile { w: f32, h: f32, d: f32, lean: f32, marks: Vec<Mark>, bars: Vec<[f32; 4]>, lines: Vec<Stroke> }
impl Tile {
    fn put(&mut self, t: &Tile, x: f32, y: f32) {
        self.h = self.h.max(t.h - y); self.d = self.d.max(t.d + y); self.w = self.w.max(x + t.w);
        self.marks.extend(t.marks.iter().map(|m| Mark { x: m.x + x, y: m.y + y, ..*m }));
        self.bars.extend(t.bars.iter().map(|b| [b[0] + x, b[1] + y, b[2], b[3]]));
        self.lines.extend(t.lines.iter().map(|l| Stroke { look: l.look, at: l.at.iter().enumerate().map(|(i, v)| if l.at.len() == 3 && i == 2 { *v } else if i % 2 == 0 { v + x } else { v + y }).collect() }));
    }
    /// Đặt cả khối lên trên đường chân, để khi sang trang nó đi trọn vẹn.
    fn seated(&self) -> Tile { let mut o = Tile::default(); o.put(self, 0.0, -self.d); o.d = 4.0; o }
    fn add(&mut self, t: &Tile, gap: f32) { let x = self.w + gap; self.put(t, x, 0.0); self.w = x + t.w; }
}
/// Bậc của công thức: riêng dòng, trong dòng, chỉ số, chỉ số của chỉ số.
#[derive(Clone, Copy, PartialEq, PartialOrd)] enum Level { Show, Line, Small, Tiny }
impl Level { fn down(self) -> Level { if self < Level::Small { Level::Small } else { Level::Tiny } } fn part(self) -> Level { match self { Level::Show => Level::Line, l => l.down() } } }
struct Set<'a> { f: &'a mut Fonts, chars: Chars, /** Hằng số của bảng MATH, theo cỡ chữ 1. */ k: Vec<f32> }
// Vị trí các hằng số cần dùng trong bảng MATH.
const AXIS: usize = 1; const SUB_DOWN: usize = 4; const SUB_TOP: usize = 5; const SUB_DROP: usize = 6; const SUP_UP: usize = 7; const SUP_LOW: usize = 9; const SUP_DROP: usize = 10; const BOTH_GAP: usize = 11; const BOTH_TOP: usize = 12; const AFTER: usize = 13;
const TOP_GAP: usize = 14; const TOP_RISE: usize = 15; const LOW_GAP: usize = 16; const LOW_DROP: usize = 17; const NUM: usize = 28; const DEN: usize = 30; const NUM_GAP: usize = 32; const BAR: usize = 34; const DEN_GAP: usize = 35; const ROOT_GAP: usize = 45; const ROOT_BAR: usize = 47;
/// Phông không có bảng MATH thì dùng số của Cambria Math.
const USUAL: [f32; 49] = [0.15, 0.25, 0.47, 0.64, 0.22, 0.38, 0.05, 0.36, 0.3, 0.12, 0.23, 0.17, 0.38, 0.03, 0.12, 0.11, 0.17, 0.6, 0.45, 0.68, 0.35, 0.69, 0.2, 0.47, 0.11, 0.6, 0.2, 0.17, 0.45, 0.62, 0.45, 0.62, 0.065, 0.13, 0.065, 0.065, 0.13, 0.4, 0.05, 0.12, 0.065, 0.065, 0.12, 0.065, 0.065, 0.08, 0.17, 0.065, 0.065];

impl Set<'_> {
    fn size(&self, s: f32, l: Level) -> f32 { s * match l { Level::Small => 0.72, Level::Tiny => 0.55, _ => 1.0 } }
    fn glyph(&mut self, g: Glyph, c: char, size: f32) -> Tile {
        self.chars.entry(g.face).or_default().entry(g.id).or_insert(c);
        let b = self.f.ink(g.face, g.id);
        let w = g.wide * size;
        Tile { w, h: b[3].max(0.0) * size, d: (-b[1]).max(0.0) * size, lean: (b[2] * size - w).max(0.0), marks: vec![Mark { face: g.face, id: g.id, size, x: 0.0, y: 0.0, grey: false, bold: false }], ..Default::default() }
    }
    /// Một hình; đường chân là chân hình, câu ghi nằm dưới đường chân.
    fn figure(&mut self, g: &Figure) -> Tile {
        let (mut a, mut b) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        let mut see = |x: f32, y: f32, r: f32| { a = (a.0.min(x - r), a.1.min(y - r)); b = (b.0.max(x + r), b.1.max(y + r)) };
        for m in &g.lines { if let [x, y, r] = m.at[..] { see(x, y, r) } else { for p in m.at.chunks(2) { see(p[0], p[1], 0.0) } } }
        for (x, y, _) in &g.names { see(*x, *y, 6.0) }
        let mut t = Tile { w: b.0 - a.0, h: b.1 - a.1, ..Default::default() };
        t.lines = g.lines.iter().map(|m| Stroke { look: m.look, at: m.at.iter().enumerate().map(|(i, v)| if m.at.len() == 3 && i == 2 { *v } else if i % 2 == 0 { v - a.0 } else { a.1 - v }).collect() }).collect();
        for (x, y, n) in &g.names { let n = self.row(n, 11.0, Level::Line); t.put(&n, x - a.0 - n.w / 2.0, a.1 - y + 11.0 * 0.33) }
        let mut it = vec![];
        self.items(&g.say, UP, 11.0, &mut it);
        if it.is_empty() { return t }
        // Câu ghi có thể rộng hơn hình: hai bên chừa đều nhau để hình vẫn ở giữa.
        let (l, mut o) = (self.lines(it, WIDE * g.share - 8.0, 11.0), Tile::default());
        let w = l.iter().map(|u| u.w).fold(t.w, f32::max);
        o.put(&t, (w - t.w) / 2.0, 0.0);
        for (k, u) in l.iter().enumerate() { o.put(u, (w - u.w) / 2.0, 17.0 + k as f32 * 13.5) }
        o.w = w;
        o
    }
    fn char(&mut self, c: char, style: usize, size: f32) -> Tile { let g = self.f.pick(c, style); self.glyph(g, c, size) }
    fn sign(&mut self, c: char, size: f32) -> Tile {
        // Chữ cái và số lấy theo phông của lời văn, ký hiệu lấy ở phông toán.
        let style = if c.is_ascii_alphabetic() || ('α'..='ω').contains(&c) || c == 'ϕ' || c == 'ϵ' { LEAN } else if c.is_ascii_digit() || matches!(c, '(' | ')' | '[' | ']' | ',' | ';' | '.' | ':' | '/' | '%' | '&' | '#' | '!') || !sign_like(c) { UP } else { MATH };
        let c = match c { '∣' => '|', '⋅' => '·', _ => c };
        let mut t = self.char(c, style, size);
        // Chữ nghiêng thò ra bên trái, như `f`, thì đẩy vào cho khỏi chạm chữ trước.
        if style == LEAN { let m = t.marks[0]; let x = (-self.f.ink(m.face, m.id)[0] * size).max(0.0); t.marks[0].x = x; t.w += x }
        t
    }
    /// Hình của `c` cao ít nhất `tall`: chọn cỡ lớn hơn có trong phông, hết cỡ thì phóng to.
    fn tall(&mut self, c: char, size: f32, tall: f32) -> Tile {
        let g = self.f.pick(c, MATH);
        let mut best = self.glyph(g, c, size);
        for id in self.f.bigger(g.face, g.id) { if best.h + best.d >= tall { return best } let wide = self.f.advance(g.face, id); best = self.glyph(Glyph { id, wide, ..g }, c, size); }
        let have = best.h + best.d;
        if have < tall && have > 0.0 { let m = best.marks[0]; let wide = self.f.advance(m.face, m.id); best = self.glyph(Glyph { face: m.face, id: m.id, x: 0.0, wide }, c, size * tall / have) }
        best
    }
    /// Một chữ cái kèm lớp của nó, đã gắn mũ và chỉ số.
    fn node(&mut self, n: &Node, size: f32, l: Level) -> (Tile, Class) {
        let s = self.size(size, l);
        let mut single = false;
        let (mut t, c) = match &n.k {
            Kind::Sign(c, Op) => { let mut t = if l == Level::Show { self.tall(*c, s, s * 1.35) } else { self.sign(*c, s) }; let y = (t.h - t.d) / 2.0 - self.k[AXIS] * s; let mut o = Tile::default(); o.put(&t, 0.0, y); o.lean = std::mem::take(&mut t.lean); (o, Op) }
            Kind::Sign(c, k) => { single = true; (self.sign(*c, s), *k) }
            Kind::Name(w) => { let mut t = Tile::default(); for c in w.chars() { let g = self.char(c, UP, s); t.add(&g, 0.0) } (t, Op) }
            Kind::Text(w) => { let mut t = Tile::default(); for c in w.chars() { let g = self.char(c, UP, s); t.add(&g, 0.0) } (t, Ord) }
            Kind::Group(v) => { single = v.len() == 1; (self.row(v, size, l), Ord) }
            Kind::Over(a, b) => {
                let (a, b) = (self.row(a, size, l.part()), self.row(b, size, l.part()));
                let far = if l == Level::Show { 1 } else { 0 };
                let (bar, axis) = (self.k[BAR] * s, self.k[AXIS] * s);
                let up = (self.k[NUM + far] * s).max(axis + bar / 2.0 + self.k[NUM_GAP + far] * s + a.d);
                let down = (self.k[DEN + far] * s).max(b.h + self.k[DEN_GAP + far] * s + bar / 2.0 - axis);
                let (w, pad) = (a.w.max(b.w), s * 0.1);
                let mut o = Tile::default();
                o.put(&a, pad + (w - a.w) / 2.0, -up); o.put(&b, pad + (w - b.w) / 2.0, down);
                o.bars.push([pad, -axis - bar / 2.0, w, bar]);
                o.w = w + pad * 2.0;
                (o, Inner)
            }
            Kind::Root(v) => {
                let x = self.row(v, size, l);
                let (bar, mut gap) = (self.k[ROOT_BAR] * s, self.k[ROOT_GAP + (l == Level::Show) as usize] * s);
                let g = self.tall('√', s, x.h + x.d + gap + bar);
                gap += ((g.h + g.d - bar - x.h - x.d - gap) / 2.0).max(0.0);
                let top = x.h + gap + bar;
                let mut o = Tile::default();
                o.put(&g, 0.0, g.h - top); o.put(&x, g.w, 0.0);
                o.bars.push([g.w - 0.2, -top, x.w + x.lean + 0.2, bar]);
                (o.w, o.h) = (g.w + x.w + x.lean, top + bar);
                (o, Ord)
            }
        };
        if n.up.is_empty() && n.down.is_empty() { return (t, c) }
        let k = |i: usize| self.k[i] * s;
        let (after, sub_down, sub_top, both, top, low, axis) = (k(AFTER), k(SUB_DOWN), k(SUB_TOP), k(BOTH_GAP), k(BOTH_TOP), k(SUP_LOW), [k(TOP_GAP), k(TOP_RISE), k(LOW_GAP), k(LOW_DROP)]);
        let (mut up, mut down) = if single { (k(SUP_UP), sub_down) } else { ((t.h - k(SUP_DROP)).max(k(SUP_UP)), (t.d + k(SUB_DROP)).max(sub_down)) };
        let (a, b) = (self.row(&n.up, size, l.down()), self.row(&n.down, size, l.down()));
        // Tổng và tích đứng riêng dòng thì cận nằm trên và dưới, dấu tích phân thì không.
        let wide = matches!(&n.k, Kind::Sign('∑' | '∏', _)) || matches!(&n.k, Kind::Name(w) if ["lim", "max", "min", "sup", "inf", "gcd", "det"].contains(&&**w));
        if l == Level::Show && wide {
            let w = t.w.max(a.w).max(b.w);
            let mut o = Tile::default();
            o.put(&t, (w - t.w) / 2.0, 0.0);
            if !n.up.is_empty() { o.put(&a, (w - a.w) / 2.0, -(t.h + (axis[0] + a.d).max(axis[1]))) }
            if !n.down.is_empty() { o.put(&b, (w - b.w) / 2.0, t.d + (axis[2] + b.h).max(axis[3])) }
            o.w = w;
            return (o, c);
        }
        up = up.max(a.d + low);
        down = down.max(b.h - sub_top);
        if !n.up.is_empty() && !n.down.is_empty() {
            let gap = up - a.d - (b.h - down);
            if gap < both { down += both - gap; let more = (top - (up - a.d)).max(0.0); up += more; down -= more; }
        }
        let (w, lean) = (t.w, std::mem::take(&mut t.lean));
        if !n.up.is_empty() { t.put(&a, w + lean, -up); t.w += after }
        if !n.down.is_empty() { let end = t.w; t.put(&b, w, down); t.w = end.max(w + b.w + after) }
        (t, c)
    }
    /// Cả hàng, kèm khoảng cách TeX đặt trước từng phần và lớp của phần đó.
    fn list(&mut self, v: &[Node], size: f32, l: Level) -> Vec<(f32, Tile, Class)> {
        let mut o: Vec<(f32, Tile, Class)> = v.iter().map(|n| { let (t, c) = self.node(n, size, l); (0.0, t, c) }).collect();
        // Dấu trừ ở đầu, hay sau một dấu khác, là dấu âm chứ không phải phép trừ.
        for i in 0..o.len() {
            if o[i].2 == Bin && (i == 0 || matches!(o[i - 1].2, Bin | Op | Rel | Open | Punct)) { o[i].2 = Ord }
            if matches!(o[i].2, Rel | Close | Punct) && i > 0 && o[i - 1].2 == Bin { o[i - 1].2 = Ord }
        }
        if let Some(x) = o.last_mut().filter(|x| x.2 == Bin) { x.2 = Ord }
        let mu = self.size(size, l) / 18.0;
        for i in 1..o.len() {
            let (a, b, small) = (o[i - 1].2, o[i].2, l >= Level::Small);
            let gap = match (a, b) {
                (Op, Ord | Op) | (Ord | Close | Inner, Op) => 3.0,
                (Bin, _) | (_, Bin) if !small => 4.0,
                (Rel, Rel) => 0.0,
                (Rel, Close | Punct) | (Open, Rel) => 0.0,
                (Rel, _) | (_, Rel) if !small => 5.0,
                (Punct, _) if !small => 3.0,
                (Inner, _) if matches!(&v[i].k, Kind::Sign('.', _)) || b == Punct => 0.0,
                (Inner, Ord | Open | Inner) | (Ord | Close, Inner) if !small => 3.0,
                _ => 0.0,
            };
            // Chữ nghiêng đứng trước ngoặc hay chữ đứng thì chừa thêm phần nhô ra.
            let lean = if v[i - 1].up.is_empty() { o[i - 1].1.lean } else { 0.0 };
            o[i].0 = gap * mu + if b == Ord && matches!(&v[i].k, Kind::Sign(c, _) if c.is_ascii_alphabetic()) { 0.0 } else { lean };
        }
        o
    }
    fn row(&mut self, v: &[Node], size: f32, l: Level) -> Tile { let mut t = Tile::default(); for (g, x, _) in self.list(v, size, l) { t.add(&x, g); t.lean = x.lean } t }

    // ---- Dàn đoạn ----
    /// Đổi lời văn thành ô chữ, khoảng co giãn và chỗ được ngắt.
    fn items(&mut self, l: &[Bit], style: usize, size: f32, o: &mut Vec<Item>) {
        let mut word = Tile::default();
        fn flush(w: &mut Tile, o: &mut Vec<Item>) { if !w.marks.is_empty() { o.push(Item::Tile(std::mem::take(w))) } }
        for (i, b) in l.iter().enumerate() {
            match b {
                Bit::Char(' ', _) => { flush(&mut word, o); if matches!(o.last(), Some(Item::Tile(_))) { let more = if let Some(Bit::Char('.' | '?' | '!' | ':', _)) = i.checked_sub(1).map(|i| &l[i]) { 1.5 } else { 1.0 }; o.push(Item::Gap(size * 0.25, size * 0.125 * more, size * 0.083)) } }
                Bit::Char(c, lean) if !c.is_control() => {
                    let g = self.char(*c, if *lean && style == UP { LEAN } else { style }, size);
                    if chinese(*c) {
                        // Chữ Trung ngắt được ở mọi chỗ, trừ trước dấu đóng và sau dấu mở.
                        if !"，。、；：！？）》」』”’".contains(*c) { flush(&mut word, o) }
                        word.add(&g, 0.0);
                        if !"（《「『“‘".contains(*c) && !matches!(l.get(i + 1), Some(Bit::Char(n, _)) if "，。、；：！？）》」』”’".contains(*n)) { flush(&mut word, o); o.push(Item::Gap(0.0, size * 0.06, 0.0)) }
                    } else { word.add(&g, 0.0); if matches!(c, '-' | '–' | '—') && word.marks.len() > 1 { flush(&mut word, o); o.push(Item::Cut(50.0)) } }
                }
                Bit::Char(..) => {}
                Bit::Math(v) => {
                    let list = self.list(v, size, Level::Line);
                    let n = list.len();
                    for (k, (gap, t, _)) in list.iter().enumerate() {
                        let last = k.checked_sub(1).map(|k| list[k].2);
                        // Công thức chỉ ngắt sau dấu quan hệ hay phép tính nằm ngoài mọi ngoặc.
                        if let (Some(c @ (Rel | Bin)), true) = (last, k < n) { flush(&mut word, o); o.push(Item::Cut(if c == Rel { 500.0 } else { 700.0 })); o.push(Item::Gap(*gap, gap * 0.5, if c == Bin { *gap * 0.5 } else { 0.0 })); word.add(t, 0.0) }
                        else if matches!(list[k].2, Rel | Bin) && k > 0 { flush(&mut word, o); o.push(Item::Tie(*gap, gap * 0.5, if list[k].2 == Bin { *gap * 0.5 } else { 0.0 })); word.add(t, 0.0) }
                        else { word.add(t, *gap) }
                        word.lean = t.lean;
                    }
                    let lean = std::mem::take(&mut word.lean);
                    word.w += lean;
                }
            }
        }
        flush(&mut word, o);
    }
    /// Các dòng của một đoạn rộng `w`.
    fn lines(&mut self, items: Vec<Item>, w: f32, size: f32) -> Vec<Tile> {
        let cuts = breaks(&items, w, size);
        let (mut o, mut from) = (vec![], 0);
        for (n, &to) in cuts.iter().enumerate() {
            let part: Vec<&Item> = items[from..to].iter().skip_while(|i| !matches!(i, Item::Tile(_))).collect();
            let (have, more, less) = part.iter().fold((0.0, 0.0, 0.0), |s, i| match i { Item::Tile(t) => (s.0 + t.w, s.1, s.2), Item::Gap(a, b, c) | Item::Tie(a, b, c) => (s.0 + a, s.1 + b, s.2 + c), _ => s });
            let r = if have > w { (w - have) / f32::max(less, 0.001) } else if n + 1 == cuts.len() || more == 0.0 { 0.0 } else { (w - have) / more };
            let mut t = Tile::default();
            for i in part { match i { Item::Tile(x) => t.add(x, 0.0), Item::Gap(a, b, c) | Item::Tie(a, b, c) => t.w += a + if r > 0.0 { b * r } else { c * r.max(-1.0) }, _ => {} } }
            o.push(t);
            from = to;
        }
        o
    }
}
fn sign_like(c: char) -> bool { !c.is_alphanumeric() || matches!(c, 'ℕ' | 'ℤ' | 'ℚ' | 'ℝ' | 'ℂ' | 'ℙ' | '𝔽' | 'ℓ' | 'Α'..='Ω') }
fn chinese(c: char) -> bool { matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}') }
#[derive(Debug)] enum Item { Tile(Tile), /** Rộng, giãn thêm được, co lại được. */ Gap(f32, f32, f32), /** Như `Gap` nhưng không ngắt ở đây. */ Tie(f32, f32, f32), /** Chỗ ngắt được, kèm mức phạt. */ Cut(f32) }
/// Chọn chỗ ngắt sao cho tổng độ xấu của mọi dòng là nhỏ nhất (Knuth và Plass), thay vì cứ đầy dòng thì xuống.
fn breaks(l: &[Item], w: f32, size: f32) -> Vec<usize> {
    let mut at = vec![0];
    at.extend((1..l.len()).filter(|&i| matches!(l[i], Item::Cut(_)) || matches!(l[i], Item::Gap(..)) && matches!(l[i - 1], Item::Tile(_))));
    if at.last() != Some(&l.len()) { at.push(l.len()) }
    // Cộng dồn, để bề rộng của khúc bất kỳ chỉ là một phép trừ.
    let mut sum = vec![(0f32, 0f32, 0f32)];
    for i in l { let s = sum[sum.len() - 1]; sum.push(match i { Item::Tile(t) => (s.0 + t.w, s.1, s.2), Item::Gap(a, b, c) | Item::Tie(a, b, c) => (s.0 + a, s.1 + b, s.2 + c), _ => s }) }
    let start = |i: usize| (i..l.len()).find(|&k| matches!(l[k], Item::Tile(_))).unwrap_or(l.len());
    let mut best: Vec<(f64, usize)> = vec![(0.0, 0)];
    for j in 1..at.len() {
        let (mut b, last) = ((f64::MAX, j - 1), j + 1 == at.len());
        let fine = if let Some(Item::Cut(p)) = l.get(at[j]) { *p as f64 } else { 0.0 };
        for i in (0..j).rev() {
            let s = start(at[i]).min(at[j]);
            let (have, more, less) = (sum[at[j]].0 - sum[s].0, sum[at[j]].1 - sum[s].1, sum[at[j]].2 - sum[s].2);
            // Một ô rộng hơn cả dòng thì đành để nó tràn, còn lại thì dừng ở đây.
            if have - less > w + 0.01 && i + 1 < j { break }
            let r = if have > w { (have - w) / less.max(0.001) } else if last { 0.0 } else { (w - have) / (more + size * 0.6) };
            let bad = (100.0 * (r as f64).powi(3)).min(1e7);
            let cost = best[i].0 + (1.0 + bad).powi(2) + fine * fine;
            if cost < b.0 { b = (cost, i) }
        }
        best.push(b);
    }
    let (mut o, mut j) = (vec![], at.len() - 1);
    while j > 0 { o.push(at[j]); j = best[j].1 }
    o.reverse();
    o
}

// ---- Dàn trang ----
/// Một dòng trên trang. `gap` là khoảng thêm ở trước, `step` là khoảng cách dòng, `hold` là phải ở cùng trang với dòng sau.
struct Row { t: Tile, x: f32, gap: f32, step: f32, hold: bool, qed: bool }
/// Trang in của bản TeX. None nếu có chỗ không theo mẫu.
pub fn pages(f: &mut Fonts, tex: &str) -> Option<(Vec<Page>, Chars)> {
    let parts = body(tex)?;
    let k = f.maths(MATH * 4).filter(|k| k.len() == USUAL.len()).unwrap_or(USUAL.to_vec());
    let mut s = Set { f, chars: Chars::new(), k };
    let (mut rows, mut head, mut eq) = (Vec::<Row>::new(), 0, 0);
    let digits = |n: usize| n.to_string().chars().map(|c| Bit::Char(c, false)).collect::<Vec<_>>();
    for p in &parts {
        match p {
            Part::Title(l) => {
                let mut it = vec![];
                s.items(l, BOLD, 18.7, &mut it);
                let v = s.lines(it, WIDE * 0.86, 18.7);
                let n = v.len();
                // Tên bài đứng giữa nên các khoảng trống giữ nguyên cỡ.
                for (i, t) in v.into_iter().enumerate() { rows.push(Row { x: (WIDE - t.w) / 2.0, t, gap: 0.0, step: 23.0, hold: i < n, qed: false }) }
                if let Some(r) = rows.last_mut() { r.t.d += 8.0 }
            }
            Part::Head(l) => {
                head += 1;
                let (mut it, mut no) = (vec![], vec![]);
                s.items(&digits(head), BOLD, 15.6, &mut no);
                let mut t = Tile::default();
                for i in &no { if let Item::Tile(x) = i { t.add(x, 0.0) } }
                let x = t.w + 15.6;
                rows.push(Row { t, x: 0.0, gap: 12.0, step: 19.0, hold: true, qed: false });
                s.items(l, BOLD, 15.6, &mut it);
                for (i, t) in s.lines(it, WIDE - x, 15.6).into_iter().enumerate() { if i == 0 { rows.last_mut()?.t.put(&t, x, 0.0) } else { rows.push(Row { t, x, gap: 0.0, step: 19.0, hold: true, qed: false }) } }
                rows.last_mut()?.t.d += 5.0;
            }
            Part::Para(label, l, env, indent, last) => {
                let (size, pad) = if *env == Env::Abstract { (11.7, 34.0) } else { (SIZE, 0.0) };
                let mut it = vec![];
                if *indent { it.push(Item::Tile(Tile { w: 28.3, ..Default::default() })) }
                if !label.is_empty() { s.items(label, BOLD, size, &mut it); it.push(Item::Gap(size * 0.33, size * 0.125, size * 0.08)) }
                s.items(l, if *env == Env::Theorem { LEAN } else { UP }, size, &mut it);
                while matches!(it.last(), Some(Item::Gap(..) | Item::Cut(_))) { it.pop(); }
                let v = if it.is_empty() { vec![] } else { s.lines(it, WIDE - pad * 2.0, size) };
                let n = v.len();
                let gap = if !label.is_empty() { 9.0 } else { 3.0 };
                // Không để dòng đầu hay dòng cuối của đoạn đứng một mình ở trang khác.
                for (i, t) in v.into_iter().enumerate() { rows.push(Row { t, x: pad, gap: if i == 0 { gap } else { 0.0 }, step: size * 1.2, hold: n > 1 && (i == 0 || i + 2 == n), qed: false }) }
                if *last {
                    // Hết chỗ ở dòng cuối thì ô vuông xuống dòng riêng.
                    if n == 0 || rows.last().is_some_and(|r| r.x + r.t.w > WIDE - 14.0) { if let Some(r) = rows.last_mut() { r.hold = true } rows.push(Row { t: Tile::default(), x: 0.0, gap: 0.0, step: SIZE * 1.2, hold: false, qed: true }) } else { rows.last_mut()?.qed = true }
                }
            }
            Part::Figures(l) => {
                if let Some(r) = rows.last_mut() { r.hold = true }
                // Các hình đứng chung một chân, câu ghi ở dưới; cả hàng là một khối nên không bị cắt đôi.
                let (mut t, room) = (Tile::default(), WIDE / l.len() as f32);
                for (i, g) in l.iter().enumerate() { let g = s.figure(g); t.put(&g, room * (i as f32 + 0.5) - g.w / 2.0, 0.0) }
                rows.push(Row { t: t.seated(), x: 0.0, gap: 8.0, step: SIZE * 1.2, hold: false, qed: false });
            }
            Part::Side(left, l, g) => {
                if let Some(r) = rows.last_mut() { r.hold = true }
                let (mut t, mut y, w) = (Tile::default(), 0.0, WIDE * left);
                for b in l {
                    let mut it = vec![Item::Tile(Tile { w: 28.3, ..Default::default() })];
                    s.items(b, UP, SIZE, &mut it);
                    for u in s.lines(it, w, SIZE) { t.put(&u, 0.0, y); y += SIZE * 1.2 }
                    y += 3.0;
                }
                let (share, g) = (g.share, s.figure(g));
                t.put(&g, WIDE * (1.0 - share / 2.0) - g.w / 2.0, g.h - SIZE * 0.7);
                rows.push(Row { t: t.seated(), x: 0.0, gap: 6.0, step: SIZE * 1.2, hold: false, qed: false });
            }
            Part::Show(v, count) => {
                eq += *count as usize;
                if let Some(r) = rows.last_mut() { r.hold = true }
                let list = s.list(v, SIZE, Level::Show);
                let mut no = Tile::default();
                for c in if *count { format!("({eq})") } else { String::new() }.chars() { let g = s.char(c, UP, SIZE); no.add(&g, 0.0) }
                // Dài quá thì xuống dòng trước dấu quan hệ, hoặc trước phép tính.
                let (room, mut lines, mut t, mut good) = (WIDE - no.w * 2.0 - 20.0, vec![], Tile::default(), None::<(usize, Tile)>);
                let mut i = 0;
                while i < list.len() {
                    let (gap, x, c) = &list[i];
                    if matches!(c, Rel | Bin) && t.w > room * if *c == Rel { 0.3 } else { 0.6 } { good = Some((i, t.clone())) }
                    if let Some((k, u)) = if t.w + gap + x.w > room { good.take() } else { None } { lines.push(u); t = Tile::default(); i = k; t.add(&list[i].1, 0.0); i += 1; continue }
                    t.add(x, if t.marks.is_empty() { 0.0 } else { *gap });
                    i += 1;
                }
                lines.push(t);
                let n = lines.len();
                for (i, mut t) in lines.into_iter().enumerate() {
                    let x = if n == 1 { (WIDE - t.w) / 2.0 } else if i == 0 { no.w + 10.0 } else { WIDE - no.w - 10.0 - t.w }.max(0.0);
                    if i + 1 == n { t.put(&no, WIDE - no.w - x, 0.0); t.d += 5.0 }
                    rows.push(Row { t, x, gap: if i == 0 { 5.0 } else { 3.0 }, step: SIZE * 1.2, hold: i + 1 < n, qed: false });
                }
            }
        }
    }
    let mut o = vec![];
    let mut i = 0;
    while i < rows.len() {
        // Xếp đầy trang rồi lùi về chỗ được phép sang trang.
        let (mut y, mut j, mut at) = (SIDE, i, vec![]);
        while let Some(r) = rows.get(j) {
            let b = if j == i { y + r.t.h.max(SIZE * 0.7) } else { let p = &rows[j - 1]; y + r.gap + r.step.max(p.t.d + r.t.h + 1.5) + (p.t.d - 6.0).clamp(0.0, 8.0) * (p.t.d + r.t.h < r.step) as u8 as f32 };
            if b + r.t.d.min(r.step * 0.3) > END && j > i { break }
            at.push(b); y = b; j += 1;
        }
        if j < rows.len() { j = (i + 1..=j).rev().find(|&k| !rows[k - 1].hold).unwrap_or(j) }
        let mut p = Page::default();
        for (r, y) in rows[i..j].iter().zip(at) {
            let mut t = Tile::default();
            t.put(&r.t, SIDE + r.x, y);
            p.marks.extend(t.marks); p.boxes.extend(t.bars); p.lines.extend(t.lines);
            if r.qed { p.boxes.push([SIDE + WIDE - 7.0, y - 7.0, 7.0, 7.0]) }
        }
        o.push(p);
        i = j;
    }
    for (i, p) in o.iter_mut().enumerate() {
        let mut t = Tile::default();
        for c in (i + 1).to_string().chars() { let g = s.char(c, UP, SIZE); t.add(&g, 0.0) }
        p.marks.extend(t.marks.iter().map(|m| Mark { x: m.x + (A4.0 - t.w) / 2.0, y: A4.1 - 32.0, ..*m }));
    }
    // Dấu cách không có hình trên trang nhưng cần có trong PDF để chép ra không dính chữ.
    for (face, l) in &mut s.chars { let g = s.f.pick(' ', *face as usize / 4); if g.face == *face { l.insert(g.id, ' '); } }
    Some((o, s.chars))
}

#[cfg(test)]
mod tests { use super::*;
    fn doc(s: &str) -> String { format!("x\\begin{{document}}\n{s}\n\\end{{document}}") }
    /// Mọi ký hiệu bộ viết TeX có thể ghi ra thì ở đây đều đọc được.
    #[test] fn reads_every_sign() {
        for x in crate::engine::paper::SIGNS.split('|') { let c = x.chars().next().unwrap(); let m = crate::engine::paper::math(&format!("a{c}b")); assert!(math(&m.chars().collect::<Vec<_>>()).is_some_and(|v| !v.is_empty()), "{c} {m}") }
        for w in WORDS { assert!(math(&format!("\\{w} x").chars().collect::<Vec<_>>()).is_some(), "{w}") }
        assert!(pages(&mut Fonts::default(), &doc("Lệnh \\la lùng")).is_none());
    }
    #[test] fn places_the_formula() {
        let mut f = Fonts::default();
        let mut go = |s: &str| { let (p, _) = pages(&mut f, &doc(s)).unwrap(); p };
        let p = go("$x^{2}_{1}$");
        let m = &p[0].marks;
        assert!(m[1].y < m[0].y && m[2].y > m[0].y && m[1].size < m[0].size && m[1].x > m[0].x, "mũ ở trên, chỉ số ở dưới");
        let p = go("\\begin{equation}\n\\frac{a}{b}=\\sqrt{c}\n\\end{equation}");
        assert_eq!(p[0].boxes.len(), 2, "gạch phân số và gạch căn");
        assert!(p[0].marks[0].y < p[0].boxes[0][1] && p[0].marks[1].y > p[0].boxes[0][1]);
        // Mọi dòng trừ dòng cuối thẳng cả hai lề, không chữ nào ra ngoài; không trang nào tràn.
        let p = go(&format!("\\begin{{gmproof}}{{Proof.}}\n{}\n\\end{{gmproof}}", "Every even number $2k+1\\ge x^{2}$ is a sum of two others. ".repeat(160)));
        assert!(p.len() > 2);
        for q in &p { for m in &q.marks { assert!(m.x >= SIDE - 1.0 && m.x < A4.0 - SIDE + 1.0 && m.y < A4.1 - 30.0) } }
        let mut ends: HashMap<i32, f32> = HashMap::new();
        for m in &p[0].marks { let e = ends.entry((m.y * 10.0) as i32).or_default(); *e = e.max(m.x) }
        assert!(ends.values().filter(|x| **x > A4.0 - SIDE - 14.0).count() > 35, "{ends:?}");
    }
    /// In mọi bài đã lưu ra thư mục `PRINT_TO`, cả TeX lẫn PDF, để so với bản dịch bằng xelatex.
    #[test] #[ignore] fn prints_every_solution() {
        use crate::{engine::{paper::tex, project::Project}, ui::paper};
        let out = std::path::PathBuf::from(std::env::var("PRINT_TO").unwrap());
        let mut f = Fonts::default();
        // Tệp TeX tự viết để thử thêm công thức.
        if let Ok(s) = std::fs::read_to_string(out.join("0mix.tex")) { let (g, c) = pages(&mut f, &s).unwrap(); std::fs::write(out.join("0mix-r.pdf"), paper::file(&mut f, &[], &g, c).unwrap()).unwrap() }
        for p in Project::all().iter().filter(|p| paper::ready(p) && !p.text.proof.is_empty()) {
            let (l, t) = (paper::blocks(p), std::time::Instant::now());
            let s = tex(&l, crate::ui::lang::now());
            let (g, c) = pages(&mut f, &s).expect(&p.id);
            let b = paper::file(&mut f, &l, &g, c).unwrap();
            println!("{} {} trang {:?}", p.id, g.len(), t.elapsed());
            std::fs::write(out.join(format!("{}.tex", p.id)), s).unwrap();
            std::fs::write(out.join(format!("{}-r.pdf", p.id)), b).unwrap();
        }
    }
}
