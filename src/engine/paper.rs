//! Lời giải để in: danh sách khối chữ, ghi thành LaTeX hoặc PDF. PDF dàn từ chính bản LaTeX đó ở `ui::tex`, vì cần phông chữ.
use super::project::{Dot, Mark as Stroke, Part};
use std::{collections::HashMap, fmt::Write};

/// Một khối của bài báo. `Item` có nhãn đậm đứng đầu đoạn, như "Định lý 1.".
#[derive(Clone, Debug, PartialEq)] pub enum Block { Title(String), Head(String), Text(String), Item(Kind, String, String), /** Chứng minh có hình xen giữa: nhãn, rồi lời và hình. */ Proof(String, Vec<Block>), /** Các hình đứng cạnh nhau, giữa trang. */ Figures(Vec<Figure>), /** Hình đi cùng các dòng ngắn: đứng bên phải nếu còn chỗ, không thì giữa trang. */ Side(Figure, Vec<String>) }
/// Một hình và câu ghi dưới nó. Nét dùng cùng số kiểu với `project::Mark`.
#[derive(Clone, Debug, PartialEq)] pub struct Figure { pub say: String, pub dots: Vec<Dot>, pub marks: Vec<Stroke> }
impl Figure {
    /// Hình của đề: không có điểm phụ, không tô điều phải chứng minh.
    pub fn plain(g: &Part) -> Figure { Figure { say: String::new(), dots: g.dots.iter().filter(|d| !d.new).cloned().collect(), marks: g.marks.iter().filter(|m| m.look < 3).cloned().collect() } }
    /// Hình của một ý: tô điều phải chứng minh, ghi nó ở dưới.
    pub fn part(g: &Part, say: String) -> Figure { Figure { say, dots: g.dots.clone(), marks: g.marks.clone() } }
    /// Hình viết bằng TikZ, toạ độ tính theo điểm: chiếm `share` bề rộng trang, cao không quá `tall`. Trả về cả bề cao.
    fn tex(&self, share: f32, tall: f32, say: &str) -> (String, f32) {
        let (mut a, mut b) = ([f32::MAX; 2], [f32::MIN; 2]);
        let mut see = |x: f32, y: f32, r: f32| { a = [a[0].min(x - r), a[1].min(y - r)]; b = [b[0].max(x + r), b[1].max(y + r)] };
        for m in &self.marks { if let [x, y, r] = m.at[..] { see(x, y, r) } else { for p in m.at.chunks(2) { see(p[0], p[1], 0.0) } } }
        for d in &self.dots { see(d.at[0], d.at[1], 0.0) }
        let k = ((WIDE * share - 24.0) / (b[0] - a[0]).max(1.0)).min(tall / (b[1] - a[1]).max(1.0)).min(1.0);
        let at = |x: f32, y: f32| format!("({:.1},{:.1})", (x - a[0]) * k, (b[1] - y) * k);
        let mut o = format!("\\begin{{gmfigure}}{{{share}}}{{{say}}}\n");
        for m in &self.marks {
            let pen = PENS[m.look.min(6) as usize].0;
            let _ = if let [x, y, r] = m.at[..] { writeln!(o, "\\draw[{pen}] {} circle ({:.1});", at(x, y), r * k) } else {
                let l = m.at.chunks(2).map(|p| at(p[0], p[1])).collect::<Vec<_>>().join(" -- ");
                writeln!(o, "\\draw[{pen}] {l}{};", if m.at.len() == 6 { " -- cycle" } else { "" })
            };
        }
        for d in &self.dots { let _ = writeln!(o, "\\node[gmdot] at {} {{}};", at(d.at[0], d.at[1])); }
        // Tên giữ nguyên khoảng cách tới điểm dù hình thu nhỏ.
        for d in &self.dots { let t = |i: usize| d.at[i] + (d.tag[i] - d.at[i]) * 0.72 / k; let _ = writeln!(o, "\\node[gmname] at {} {{${}$}};", at(t(0), t(1)), math(&d.name)); }
        (o + "\\end{gmfigure}\n", (b[1] - a[1]) * k + 24.0)
    }
}
/// Bút vẽ hình: tên trong TeX, màu, bề rộng nét. Theo thứ tự kiểu nét, thêm chấm điểm.
pub const PENS: [(&str, u32, f32); 7] = [("gmline", 0x1a1a1a, 0.8), ("gmthin", 0x9a9a9a, 0.5), ("gmdash", 0x9a9a9a, 0.5), ("gmextra", 0xc27a12, 0.8), ("gmgoal", 0x2f8f57, 1.6), ("gmstep", 0x2f6fe0, 1.4), ("gmdot", 0x1a1a1a, 0.0)];
fn pens() -> String {
    let mut o = String::from("\\usepackage{tikz}\n");
    for (n, c, w) in PENS { let _ = writeln!(o, "\\definecolor{{{n}}}{{HTML}}{{{c:06X}}}\n\\tikzset{{{n}/.style={{{}}}}}", match n { "gmdot" => format!("circle,fill={n},inner sep=0pt,minimum size=3.6pt"), _ => format!("draw={n},line width={w}pt{}", if n == "gmdash" { ",dash pattern=on 3pt off 3pt" } else { "" }) }); }
    o + "\\tikzset{gmname/.style={inner sep=0pt,font=\\small}}\n\\newenvironment{gmfigures}{\\par\\nobreak\\vskip6pt\\begingroup\\centering\\noindent\\ignorespaces}{\\par\\endgroup\\vskip8pt}\n\\newenvironment{gmfigure}[2]{\\def\\gmsay{#2}\\begin{minipage}[t]{#1\\linewidth}\\centering\\begin{tikzpicture}[x=1pt,y=1pt,baseline/.expanded=\\gmbase]}{\\end{tikzpicture}\\par\\smallskip{\\small\\gmsay\\par}\\end{minipage}}\n\\newcommand{\\gmbase}{0pt}\n\\newenvironment{gmside}{\\par\\smallskip\\noindent\\renewcommand{\\gmbase}{(current bounding box.north)}}{\\par\\smallskip}\n\\newenvironment{gmleft}[1]{\\begin{minipage}[t]{#1\\linewidth}\\setlength{\\parindent}{1cm}\\setlength{\\parskip}{3pt}}{\\end{minipage}\\hfill}\n"
}
/// Tóm tắt lùi hai lề, định lý in nghiêng, chứng minh kết thúc bằng ô vuông.
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Kind { Abstract, Definition, Theorem, Proof }
/// Bỏ liên kết `[[tên|chữ]]`, chỉ giữ chữ.
pub fn plain(s: &str) -> String { let (mut o, mut r) = (String::new(), s); while let Some(i) = r.find("[[") { let Some(j) = r[i..].find("]]") else { break }; o += &r[..i]; let x = &r[i + 2..i + j]; o += x.split_once('|').map_or(x, |x| x.1); r = &r[i + j + 2..]; } o + r }

pub const SIGNS: &str = "≤ \\le|≥ \\ge|≠ \\ne|≡ \\equiv|≢ \\not\\equiv|≈ \\approx|∼ \\sim|≅ \\cong|∈ \\in|∉ \\notin|∋ \\ni|⊂ \\subset|⊆ \\subseteq|⊃ \\supset|⊇ \\supseteq|∪ \\cup|∩ \\cap|∅ \\varnothing|∖ \\setminus|∀ \\forall|∃ \\exists|∄ \\nexists|¬ \\neg|∧ \\land|∨ \\lor|→ \\to|← \\leftarrow|↔ \\leftrightarrow|⇒ \\Rightarrow|⇐ \\Leftarrow|⇔ \\Leftrightarrow|↦ \\mapsto|⟹ \\Longrightarrow|⟺ \\Longleftrightarrow|∣ \\mid|∤ \\nmid|∥ \\parallel|⊥ \\perp|· \\cdot|⋅ \\cdot|× \\times|÷ \\div|± \\pm|∓ \\mp|∘ \\circ|⊕ \\oplus|⊗ \\otimes|∑ \\sum|∏ \\prod|∫ \\int|∂ \\partial|∇ \\nabla|∞ \\infty|⋯ \\cdots|… \\dots|⌊ \\lfloor|⌋ \\rfloor|⌈ \\lceil|⌉ \\rceil|⟨ \\langle|⟩ \\rangle|− -|′ '|∎ \\blacksquare|□ \\square|∴ \\therefore|⟂ \\perp|∡ \\measuredangle|∵ \\because|∠ \\angle|△ \\triangle|° ^{\\circ}|ℕ \\mathbb{N}|ℤ \\mathbb{Z}|ℚ \\mathbb{Q}|ℝ \\mathbb{R}|ℂ \\mathbb{C}|ℙ \\mathbb{P}|𝔽 \\mathbb{F}|ℓ \\ell|α \\alpha|β \\beta|γ \\gamma|δ \\delta|ε \\varepsilon|ϵ \\epsilon|ζ \\zeta|η \\eta|θ \\theta|ι \\iota|κ \\kappa|λ \\lambda|μ \\mu|ν \\nu|ξ \\xi|π \\pi|ρ \\rho|σ \\sigma|τ \\tau|υ \\upsilon|φ \\varphi|ϕ \\phi|χ \\chi|ψ \\psi|ω \\omega|Γ \\Gamma|Δ \\Delta|Θ \\Theta|Λ \\Lambda|Ξ \\Xi|Π \\Pi|Σ \\Sigma|Φ \\Phi|Ψ \\Psi|Ω \\Omega";
pub const WORDS: [&str; 17] = ["gcd", "sin", "cos", "tan", "log", "ln", "max", "min", "lim", "det", "exp", "sup", "inf", "deg", "dim", "ker", "arg"];
const UPS: &str = "⁰0¹1²2³3⁴4⁵5⁶6⁷7⁸8⁹9⁺+⁻-⁼=⁽(⁾)ⁿnⁱi";
const DOWNS: &str = "₀0₁1₂2₃3₄4₅5₆6₇7₈8₉9₊+₋-₌=₍(₎)ₙnᵢiⱼjₖkₘmₐaₓx";
/// Chữ một kiểu (tiêu đề, tóm tắt, danh sách): `A_{1}` thành `A₁`, `x^{2}` thành `x²`. Ký tự không có dạng nhỏ thì chỉ bỏ ngoặc.
pub fn flat(s: &str) -> String {
    let (mut o, mut s) = (String::new(), s);
    while let Some(i) = s.find(['_', '^']) {
        let (sign, rest) = (&s[i..i + 1], &s[i + 1..]);
        o += &s[..i];
        match rest.strip_prefix('{').and_then(|r| r.split_once('}')) {
            Some((x, end)) => {
                let table: Vec<char> = if sign == "_" { DOWNS } else { UPS }.chars().collect();
                match x.chars().map(|c| table.chunks(2).find(|p| p[1] == c).map(|p| p[0])).collect::<Option<String>>() { Some(t) => o += &t, None => { o += sign; o += x } }
                s = end;
            }
            None => { o += sign; s = rest }
        }
    }
    o + s
}
fn small(t: &str, c: char) -> Option<char> { let v: Vec<char> = t.chars().collect(); v.chunks(2).find(|p| p[0] == c).map(|p| p[1]) }
/// Ký hiệu có lệnh LaTeX đứng ở đầu `c`, và lệnh đó dài bao nhiêu chữ.
pub fn sign_at(c: &[char]) -> Option<(char, usize)> { SIGNS.split('|').filter_map(|x| { let y = x.chars().next()?; let s = x[y.len_utf8()..].trim_start(); let n = s.chars().count(); (s.starts_with('\\') && c.iter().copied().take(n).eq(s.chars()) && !(s.ends_with(|c: char| c.is_ascii_alphabetic()) && c.get(n).is_some_and(|c| c.is_ascii_alphabetic()))).then_some((y, n)) }).max_by_key(|x| x.1) }
fn sign(c: char) -> Option<&'static str> { SIGNS.split('|').find_map(|x| x.strip_prefix(c)).map(str::trim_start) }
/// Chữ thường trong LaTeX.
fn safe(s: &str) -> String { s.chars().map(|c| match c { '\\' => "\\textbackslash{}".into(), '{' | '}' | '$' | '&' | '%' | '#' | '_' => format!("\\{c}"), '^' => "\\^{}".into(), '~' => "\\~{}".into(), '<' => "\\textless{}".into(), '>' => "\\textgreater{}".into(), '|' => "\\textbar{}".into(), _ => c.to_string() }).collect() }
/// Chỗ đóng của ngoặc mở ở `i`.
fn close(c: &[char], i: usize) -> Option<usize> { let (a, b) = (c[i], if c[i] == '{' { '}' } else { ')' }); let mut n = 0; (i..c.len()).find(|&k| { if c[k] == a { n += 1 } else if c[k] == b { n -= 1 } n == 0 }) }
/// Từ hai chữ cái hay gặp trong lời văn, nên không phải tích hai biến.
const PAIRS: [&str; 34] = ["if", "or", "is", "in", "of", "to", "so", "by", "an", "as", "at", "we", "th", "va", "it", "on", "no", "be", "do", "st", "nd", "rd", "hs", "ta", "vi", "la", "co", "de", "ba", "my", "us", "he", "go", "up"];
/// Chữ cái viết liền là tích các biến: `ab`, `xyz`.
fn product(w: &str) -> bool { let b = w.as_bytes(); w.is_ascii() && match b.len() { 1 => true, 2 => !PAIRS.contains(&w), 3 => b[0] + 1 == b[1] && b[1] + 1 == b[2], _ => false } }
/// Hai chữ cái đứng ngay sau dấu tính, hoặc một mình trong ngoặc sau một biến, là tích dù trông như từ: `ab = ba`, `e(ez)`.
fn tied(c: &[char], i: usize, n: usize) -> bool { n == 2 && c[i..i + n].iter().all(|x| x.is_ascii_lowercase()) && (c[..i].iter().rfind(|x| **x != ' ').is_some_and(|x| matches!(x, '=' | '+')) || i > 1 && c[i - 1] == '(' && c.get(i + n) == Some(&')') && c[i - 2].is_ascii_lowercase()) }
/// Biến viết trong lời văn mà không được đánh dấu, bắt đầu ở `i`: trả về số chữ, 0 là không phải biến.
fn var(c: &[char], i: usize) -> usize {
    let n = c[i..].iter().take_while(|x| x.is_ascii_alphabetic()).count();
    let at = |k: usize| c.get(k).copied().unwrap_or(' ');
    let digits = c[..i].iter().rev().take_while(|x| x.is_ascii_digit()).count();
    let before = if i > digits { c[i - digits - 1] } else { ' ' };
    let prime = c[i + n..].iter().take_while(|x| **x == '\'').count();
    let after = at(i + n + prime);
    // Dính với chữ, dấu chấm hay gạch dưới là tên riêng: `Nat.add_comm`, `i.e.`, `it's`.
    if n == 0 || n > 3 || before.is_alphanumeric() || matches!(before, '_' | '.' | '\'' | '’' | '\\') && !(before == '.' && digits == 0 && i > 1 && c[i - 2] == ' ') || after.is_alphanumeric() && small(UPS, after).is_none() && small(DOWNS, after).is_none() || after == '’' || matches!(after, '.' | '_') && at(i + n + prime + 1).is_alphanumeric() { return 0 }
    let w: String = c[i..i + n].iter().collect();
    let near = |x: char| matches!(x, '=' | '<' | '>' | '+') || sign(x).is_some() && x != '…';
    let next = c[i + n + prime..].iter().position(|x| *x != ' ').map(|k| k + i + n + prime);
    let last = c[..i - digits].iter().rposition(|x| *x != ' ');
    let minus = |k: usize| at(k) == '-' && at(k + 1) == ' ' && k > 0 && c[k - 1] == ' ';
    let by = next.is_some_and(|k| near(c[k]) || minus(k)) || last.is_some_and(|k| near(c[k]) || minus(k));
    let raised = small(UPS, after).is_some() || small(DOWNS, after).is_some() || matches!(after, '^' | '_') && at(i + n + prime + 1) == '{';
    let ok = if digits > 0 { product(&w) && !matches!(&*w, "D") } else if n > 1 { tied(c, i, n) || (by || raised) && (product(&w) || w == "de" && by) }
        else if matches!(&*w, "a" | "A" | "I") {
            // Mạo từ tiếng Anh luôn đứng trước một từ khác.
            let k = next.unwrap_or(c.len());
            let word: String = c[k..].iter().take_while(|x| x.is_alphabetic()).collect();
            by || raised || w != "I" && (matches!(at(k), ',' | '.' | ')' | ';' | ':') || k >= c.len() || !word.is_ascii() || ["and", "or", "is", "be", "are", "divides"].contains(&&*word) || at(k) == '/' )
        } else { true };
    if ok { n + prime } else { 0 }
}
/// Cả đoạn là công thức.
pub fn math(s: &str) -> String {
    let c: Vec<char> = s.chars().filter(|c| *c != '*' && *c != '`').collect();
    let (mut o, mut i, mut word) = (String::new(), 0, String::new());
    fn end(o: &mut String, w: &mut String) { if !w.is_empty() { let _ = write!(o, "\\text{{{}}}", safe(w)); w.clear() } }
    while i < c.len() {
        let x = c[i];
        if x.is_alphabetic() && sign(x).is_none() && small(UPS, x).is_none() && small(DOWNS, x).is_none() {
            let n = c[i..].iter().take_while(|x| x.is_alphabetic() && sign(**x).is_none() && small(DOWNS, **x).is_none() && small(UPS, **x).is_none()).count();
            let w: String = c[i..i + n].iter().collect();
            i += n;
            if WORDS.contains(&&*w) { end(&mut o, &mut word); let _ = write!(o, "\\{w} "); }
            else if product(&w) || w == "de" || tied(&c, i - n, n) { end(&mut o, &mut word); o += &w }
            else { if word.is_empty() && !o.is_empty() { word.push(' ') } word += &w; if c.get(i) == Some(&' ') { word.push(' '); } }
            continue;
        }
        if x == ' ' { i += 1; continue }
        end(&mut o, &mut word);
        i += 1;
        if matches!(x, '^' | '_') {
            let (inner, to) = match c.get(i) { Some('{') => match close(&c, i) { Some(k) => (c[i + 1..k].iter().collect(), k + 1), None => (String::new(), i + 1) }, Some(y) => (y.to_string(), i + 1), None => (String::new(), i) };
            let _ = write!(o, "{x}{{{}}}", math(&inner)); i = to; continue;
        }
        if x == '√' {
            while c.get(i) == Some(&' ') { i += 1 }
            let to = match c.get(i) { Some('(') => close(&c, i).map_or(i + 1, |k| k + 1), Some(d) if d.is_ascii_digit() => i + c[i..].iter().take_while(|c| c.is_ascii_digit()).count(), Some(_) => i + 1, None => i };
            let inner: String = c[i..to].iter().collect();
            let bare = inner.strip_prefix('(').and_then(|s| s.strip_suffix(')')).unwrap_or(&inner);
            let _ = write!(o, "\\sqrt{{{}}}", math(bare)); i = to; continue;
        }
        if let Some((t, k)) = [(UPS, '^'), (DOWNS, '_')].into_iter().find(|t| small(t.0, x).is_some()) {
            let _ = write!(o, "{k}{{{}", small(t, x).unwrap_or(' '));
            while let Some(y) = c.get(i).and_then(|y| small(t, *y)) { o.push(y); i += 1 }
            o.push('}'); continue;
        }
        match sign(x) { Some(s) => { o += s; if s.starts_with('\\') && !s.ends_with('}') { o.push(' ') } } None if matches!(x, '{' | '}' | '%' | '#' | '&' | '$') => { o.push('\\'); o.push(x) } None if x == '\\' => o += "\\setminus ", None if x.is_ascii() => o.push(x), None => { let _ = write!(o, "\\text{{{x}}}"); } }
    }
    end(&mut o, &mut word);
    o.trim().into()
}
/// Công thức đứng riêng dòng: `a/b` thành phân số. Chỗ nào có thể hiểu hai cách (`1/2x`, `ℤ/3ℤ`) thì để nguyên.
fn over(s: &str) -> String {
    let c: Vec<char> = s.chars().filter(|c| *c != '*' && *c != '`').collect();
    let c: Vec<char> = (0..c.len()).filter(|&i| c[i] != ' ' || c[..i].iter().rfind(|c| **c != ' ') != Some(&'/') && c[i..].iter().find(|c| **c != ' ') != Some(&'/')).map(|i| c[i]).collect();
    let tail = |c: char| small(UPS, c).is_some() && c.is_numeric() || small(UPS, c).is_some() && !c.is_alphabetic() || small(DOWNS, c).is_some() && c != 'ᵢ' || c == '\'';
    // Một thừa số bắt đầu ở `i`: số, chữ cái hay cặp ngoặc, kèm mũ.
    let one = |i: usize| -> Option<usize> {
        let mut k = match c.get(i)? { '(' => close(&c, i)? + 1, '√' => if c.get(i + 1) == Some(&'(') { close(&c, i + 1)? + 1 } else { i + 1 + c[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count().max(1) }, x if x.is_ascii_digit() => i + c[i..].iter().take_while(|c| c.is_ascii_digit()).count(), x if x.is_ascii_lowercase() => i + 1, _ => return None };
        while let Some(x) = c.get(k) { if tail(*x) || small(UPS, *x).is_some() || small(DOWNS, *x).is_some() { k += 1 } else if matches!(x, '^' | '_') && c.get(k + 1) == Some(&'{') { k = close(&c, k + 1)? + 1 } else { break } }
        Some(k)
    };
    let many = |mut i: usize| { while let Some(k) = one(i) { i = k } i };
    let bare = |a: usize, b: usize| { let (a, b) = if c[a] == '(' && close(&c, a) == Some(b - 1) { (a + 1, b - 1) } else { (a, b) }; over(&c[a..b].iter().collect::<String>()) };
    let (mut o, mut from, mut i) = (String::new(), 0, 0);
    while i < c.len() {
        let start = i == 0 || !c[i - 1].is_alphanumeric() && !tail(c[i - 1]) && !matches!(c[i - 1], '/' | '}' | ')');
        let k = if start { many(i) } else { i };
        if let Some(e) = (k > i && c.get(k) == Some(&'/')).then(|| one(k + 1)).flatten() {
            let next = c.get(e).copied().unwrap_or(' ');
            // Mẫu là tích của một cặp ngoặc duy nhất thì rõ, `a/bc` thì không.
            if !(next.is_alphanumeric() || matches!(next, '(' | '/' | '√')) { o += &math(&c[from..i].iter().collect::<String>()); if !o.is_empty() { o.push(' ') } let _ = write!(o, "\\frac{{{}}}{{{}}}", bare(i, k), bare(k + 1, e)); from = e; i = e; continue }
        }
        i += 1;
    }
    let rest = math(&c[from..].iter().collect::<String>());
    if !o.is_empty() && !rest.is_empty() { o.push(' ') }
    (o + &rest).trim().into()
}
/// Lời văn lẫn công thức: tìm những khúc là toán (chữ nghiêng, ký hiệu, mũ), nối các khúc kề nhau rồi đặt giữa hai dấu `$`.
pub fn words(s: &str) -> String {
    #[derive(PartialEq, Clone, Copy)] enum K { Word, Math, Mid }
    let c: Vec<char> = s.chars().filter(|c| *c != '`').collect();
    let (mut l, mut i): (Vec<(K, String)>, usize) = (vec![], 0);
    let mut put = |k: K, s: &str| match l.last_mut() { Some(x) if x.0 == k => x.1 += s, _ => l.push((k, s.into())) };
    while i < c.len() {
        let x = c[i];
        if x == '*' {
            if let Some(n) = c[i + 1..].iter().position(|c| *c == '*').filter(|n| *n > 0 && c[i + 1] != ' ') {
                let w: String = c[i + 1..i + 1 + n].iter().collect();
                // Nghiêng mà là cả một từ thì là nhấn mạnh, không phải biến.
                let long = w.split(|c: char| !c.is_alphabetic()).any(|w| w.chars().count() > 2 && !WORDS.contains(&w) && !product(w));
                if long { put(K::Word, &format!("\u{2}{w}\u{3}")) } else { put(K::Math, &w) }
                i += n + 2; continue;
            }
            i += 1; continue;
        }
        if matches!(x, '^' | '_') && c.get(i + 1) == Some(&'{') { if let Some(k) = close(&c, i + 1) { put(K::Math, &c[i..=k].iter().collect::<String>()); i = k + 1; continue } }
        if x == '√' { let to = match c.get(i + 1) { Some('(') => close(&c, i + 1).map_or(i + 2, |k| k + 1), Some(d) if d.is_ascii_digit() => i + 1 + c[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count(), _ => i + 1 }; put(K::Math, &c[i..to].iter().collect::<String>()); i = to; continue }
        if x != '…' && (sign(x).is_some() || small(UPS, x).is_some() || small(DOWNS, x).is_some()) { put(K::Math, &x.to_string()); i += 1; continue }
        if x.is_ascii_digit() || matches!(x, ' ' | '=' | '+' | '-' | '<' | '>' | '/' | '(' | ')' | '|' | ',' | '[' | ']') { put(K::Mid, &x.to_string()); i += 1; continue }
        // Đi trọn một từ, để giữa từ không bị nhận nhầm là biến.
        let n = var(&c, i);
        if n > 0 { put(K::Math, &c[i..i + n].iter().collect::<String>()); i += n; continue }
        let n = if x.is_ascii_alphabetic() { c[i..].iter().take_while(|x| x.is_ascii_alphabetic()).count() } else { 1 };
        put(K::Word, &c[i..i + n].iter().collect::<String>());
        i += n;
    }
    // Khúc giữa hai công thức nhập vào công thức nếu chỉ là số và dấu phép tính; nếu không thì chỉ lấy phần sát bên.
    let mut o: Vec<(bool, String)> = vec![];
    let mut add = |m: bool, s: &str| { if s.is_empty() { return } match o.last_mut() { Some(x) if x.0 == m => x.1 += s, _ => o.push((m, s.into())) } };
    let op = |c: char| matches!(c, '=' | '+' | '-' | '<' | '>' | '/');
    let mut deep = 0; // ngoặc đang mở trong công thức
    for i in 0..l.len() {
        let (k, s) = (l[i].0, l[i].1.as_str());
        if k == K::Word { deep = 0 }
        if k != K::Mid { add(k == K::Math, s); continue }
        let (left, right) = (i > 0 && l[i - 1].0 == K::Math, l.get(i + 1).is_some_and(|x| x.0 == K::Math));
        // Ngoặc mở ở đây phải đóng lại trước khi gặp chữ thường hay dấu phẩy.
        let far = |n: i32| { let mut n = n; for x in l[i + 1..].iter().take_while(|x| x.0 != K::Word) { for c in x.1.chars() { match c { '(' => n += 1, ')' => n -= 1, ',' if x.0 == K::Mid => return n <= 0, _ => {} } if n <= 0 { return true } } } n <= 0 };
        let (mut n, mut good) = (deep, !s.contains([',', '[', ']', '|']));
        for c in s.chars() { if c == '(' { n += 1 } else if c == ')' { n -= 1 } good &= n >= 0 }
        if left && right && good && far(n) { deep = n; add(true, s); continue }
        let v: Vec<char> = s.chars().collect();
        let (mut a, mut b) = (0, v.len());
        // Số đứng ngay sau hay ngay trước dấu quan hệ, phép tính thuộc về công thức.
        let edge = |c: Option<char>| c.is_some_and(|c| op(c) || c != '√' && sign(c).is_some_and(|s| !s.starts_with("\\mathbb")) && !c.is_alphabetic());
        if left && edge(l[i - 1].1.trim_end().chars().last()) { let d = v.iter().take_while(|c| **c == ' ').count(); let k = d + v[d..].iter().take_while(|c| c.is_ascii_digit()).count(); if k > d { a = k } }
        if right && edge(l[i + 1].1.trim_start().chars().next()) { let mut d = b; while d > a && v[d - 1] == ' ' { d -= 1 } if d > a && v[d - 1].is_ascii_digit() { b = d } }
        if left { while deep > 0 && v.get(a) == Some(&')') { a += 1; deep -= 1 } let mut j = a; loop { let mut k = j; while k < b && v[k] == ' ' { k += 1 } if k < b && op(v[k]) { k += 1 } else { break } while k < b && v[k] == ' ' { k += 1 } let d = k; while k < b && v[k].is_ascii_digit() { k += 1 } if k == d { break } j = k; a = k } }
        if right { while b > a && v[b - 1].is_ascii_digit() { b -= 1 } let mut k = b; while k > a && v[k - 1] == ' ' { k -= 1 } if k > a && op(v[k - 1]) { k -= 1; while k > a && v[k - 1] == ' ' { k -= 1 } let d = k; while k > a && v[k - 1].is_ascii_digit() { k -= 1 } if k < d { b = k } } }
        deep = 0;
        // Ngoặc mở đầu công thức, như `(2k)⁴`, vào cùng công thức nếu đóng lại được.
        if right { while b > a && v[b - 1] == '(' && far(deep + 1) { b -= 1; deep += 1; while b > a && v[b - 1].is_ascii_digit() { b -= 1 } } }
        for (m, t) in [(true, &v[..a]), (false, &v[a..b]), (true, &v[b..])] { add(m, &t.iter().collect::<String>()) }
    }
    o.iter().map(|(m, s)| if *m { let t = s.trim_start(); let e = t.trim_end(); format!("{}${}${}", " ".repeat((s.len() - t.len()).min(1)), math(e), " ".repeat((t.len() - e.len()).min(1))) } else { safe(s).replace('\u{2}', "\\emph{").replace('\u{3}', "}") }).collect()
}
fn body(s: &str) -> String { s.lines().map(|l| match l.trim().strip_prefix(":: ") { Some(f) => format!("\\begin{{equation}}\n{}\n\\end{{equation}}", over(f)), None if l.trim().is_empty() => String::new(), None => format!("{}\n", words(l.trim())) }).collect::<Vec<_>>().join("\n").replace("\n\n\\begin{equation}", "\n\\begin{equation}") }
/// Mẫu dùng cho mọi bài; app chỉ điền phông, bảng mã và lời giải vào chỗ `@…@`.
const FORM: &str = include_str!("../../assets/mau.tex");
/// Tệp LaTeX. `lang` theo thứ tự `lang::CODES`.
pub fn tex(l: &[Block], lang: usize) -> String {
    // Phông đầu tiên máy có thì dùng; không có phông nào thì để mặc định của LaTeX.
    let fonts: &[&str] = if lang == 1 { &["Microsoft YaHei", "Songti SC", "Noto Serif CJK SC", "WenQuanYi Micro Hei"] } else { &["Times New Roman", "Liberation Serif", "Noto Serif", "DejaVu Serif"] };
    let pick = fonts.iter().rev().fold(String::new(), |no, f| format!("\\IfFontExistsTF{{{f}}}{{\\setmainfont{{{f}}}}}{{{no}}}"));
    let pick = format!("{pick}\n{}", if lang == 1 { "\\XeTeXlinebreaklocale \"zh\"\n\\XeTeXlinebreakskip=0pt plus 1pt\n" } else { "" });
    // Tên và nhãn nằm trong tham số của lệnh, ở đó LaTeX không nhận dòng trống.
    let line = |s: &str| words(&s.split_whitespace().collect::<Vec<_>>().join(" "));
    fn block(b: &Block, line: &dyn Fn(&str) -> String) -> String { match b {
        Block::Proof(n, l) => format!("\n\\begin{{gmproof}}{{{}}}\n{}\\end{{gmproof}}\n", line(n), l.iter().map(|b| block(b, line)).collect::<Vec<_>>().join("\n").trim_end().to_string() + "\n"),
        Block::Title(s) => format!("\\gmtitle{{{}}}\n", line(s)),
        Block::Head(s) => format!("\n\\section{{{}}}\n", line(s)),
        Block::Text(s) => format!("{}\n", body(s)),
        Block::Item(k, n, s) => { let e = ["gmabstract", "gmdefinition", "gmtheorem", "gmproof"][*k as usize]; format!("\n\\begin{{{e}}}{{{}}}\n{}\n\\end{{{e}}}\n", line(n), body(s).trim()) }
        Block::Figures(l) => format!("\n\\begin{{gmfigures}}\n{}\\end{{gmfigures}}\n", l.iter().map(|f| { let n = l.len().clamp(1, 3) - 1; f.tex([0.6, 0.48, 0.31][n], [215.0, 170.0, 150.0][n], &line(&f.say)).0 }).collect::<String>()),
        Block::Side(f, l) => {
            // Dòng càng ngắn thì hình càng rộng. Ước chừng số dòng khi viết trong phần bên trái, rồi lấy vừa đủ bước để ngang với hình.
            let texts = |l: &[String]| l.iter().map(|s| body(s)).collect::<Vec<_>>().join("\n");
            let beside = [(0.5, 0.48, 41, 190.0, 0), (0.62, 0.36, 47, 170.0, 1)].into_iter().find_map(|(left, share, long, most, many)| {
                let (fig, tall) = f.tex(share, most, &line(&f.say));
                let rows = |s: &String| (s.chars().count() + 5).div_ceil(long);
                let (mut n, mut y) = (0, 0.0);
                while n < l.len() && y < tall - 8.0 { y += rows(&l[n]) as f32 * 15.6 + 3.0; n += 1 }
                let wrapped = l[..n].iter().filter(|s| rows(s) > 1).count();
                (y > tall * 0.6 && wrapped * 2 <= n * many).then(|| format!("\n\\begin{{gmside}}\n\\begin{{gmleft}}{{{left}}}\n{}\\end{{gmleft}}\n{fig}\\end{{gmside}}\n\n{}\n", texts(&l[..n]), texts(&l[n..])))
            });
            if let Some(s) = beside { s }
            else { format!("\n\\begin{{gmfigures}}\n{}\\end{{gmfigures}}\n\n{}\n", f.tex(0.6, 215.0, &line(&f.say)).0, texts(l)) }
        }
    } }
    let mut o: String = l.iter().map(|b| block(b, &line)).collect();
    // Bài hình trích số bước như (12), nên công thức không đánh số để khỏi nhầm.
    let drawn = l.iter().any(|b| matches!(b, Block::Figures(_) | Block::Side(..) | Block::Proof(..)));
    if drawn { o = o.replace("{equation}", "{equation*}") }
    FORM.replace("@FIGURES@\n", &if drawn { pens() } else { String::new() }).replace("@ENC@", ["T1", "T1", "T2A", "T5"][lang.min(3)]).replace("@FONTS@", pick.trim_end()).replace("@BABEL@", ["", "", "\\IfFileExists{russian.ldf}{\\usepackage[russian,shorthands=off]{babel}}{}", "\\IfFileExists{vietnamese.ldf}{\\usepackage[vietnamese]{babel}}{}"][lang.min(3)]).replace("@BODY@", o.trim())
}

/// Một chữ trên trang; `y` tính từ mép trên, đơn vị điểm (1/72 inch).
#[derive(Clone, Copy, Debug)] pub struct Mark { pub face: u8, pub id: u16, pub size: f32, pub x: f32, pub y: f32, pub grey: bool, pub bold: bool }
#[derive(Default)] pub struct Page { pub marks: Vec<Mark>, /** Khung; mảnh hơn 2 điểm thì là một gạch tô kín. */ pub boxes: Vec<[f32; 4]>, /** Nét của hình vẽ. */ pub lines: Vec<Stroke> }
/// Phông gốc: dữ liệu, chỗ bảng mục lục, và chữ ứng với từng hình đã dùng.
pub struct Source { pub d: &'static [u8], pub at: usize, pub chars: HashMap<u16, char> }
pub const A4: (f32, f32) = (595.0, 842.0);
/// Bề rộng phần chữ.
pub const WIDE: f32 = A4.0 - 56.7 * 2.0;
fn n16(d: &[u8], i: usize) -> usize { d.get(i..i + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize) }
fn n32(d: &[u8], i: usize) -> usize { d.get(i..i + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize) }
fn i16_(d: &[u8], i: usize) -> f32 { n16(d, i) as u16 as i16 as f32 }
/// Phông chỉ còn những hình cần dùng, đánh số lại từ 0. Trả về tệp phông, số mới của từng hình cũ, và bề rộng theo phần nghìn.
pub struct Small { pub file: Vec<u8>, pub to: HashMap<u16, u16>, wide: Vec<f32>, sizes: [f32; 6] }
pub fn shrink(s: &Source) -> Option<Small> {
    let (d, at) = (s.d, s.at);
    let table = |n: &[u8]| (0..n16(d, at + 4)).map(|i| at + 12 + i * 16).find(|&e| d.get(e..e + 4) == Some(n)).and_then(|e| d.get(n32(d, e + 8)..n32(d, e + 8) + n32(d, e + 12)));
    let (head, hhea, maxp, hmtx, loca, glyf) = (table(b"head")?, table(b"hhea")?, table(b"maxp")?, table(b"hmtx")?, table(b"loca")?, table(b"glyf")?);
    let long = n16(head, 50) != 0;
    let off = |i: usize| if long { n32(loca, i * 4) } else { n16(loca, i * 2) * 2 };
    let mut ids: Vec<u16> = std::iter::once(0).chain({ let mut v: Vec<u16> = s.chars.keys().copied().filter(|i| *i > 0).collect(); v.sort(); v }).collect();
    let mut to: HashMap<u16, u16> = ids.iter().enumerate().map(|(i, g)| (*g, i as u16)).collect();
    let (mut out, mut place, mut i) = (Vec::new(), vec![], 0);
    while i < ids.len() {
        place.push(out.len());
        let g = ids[i] as usize;
        i += 1;
        let mut b = glyf.get(off(g)..off(g + 1)).unwrap_or(&[]).to_vec();
        if b.len() > 10 && i16_(&b, 0) < 0.0 {
            // Chữ ghép trỏ tới hình khác: kéo hình đó theo và sửa số.
            let mut p = 10;
            while p + 4 <= b.len() {
                let (f, sub) = (n16(&b, p), n16(&b, p + 2) as u16);
                let new = *to.entry(sub).or_insert_with(|| { ids.push(sub); ids.len() as u16 - 1 });
                b[p + 2..p + 4].copy_from_slice(&new.to_be_bytes());
                p += 4 + if f & 1 != 0 { 4 } else { 2 } + if f & 8 != 0 { 2 } else if f & 0x40 != 0 { 4 } else if f & 0x80 != 0 { 8 } else { 0 };
                if f & 0x20 == 0 { break }
            }
        }
        out.extend(b);
        while out.len() % 4 != 0 { out.push(0) }
    }
    place.push(out.len());
    let (em, most) = ((n16(head, 18) as f32).max(1.0), n16(hhea, 34).max(1));
    let (mut wide, mut rows) = (vec![], vec![]);
    for g in &ids { let g = *g as usize; let w = n16(hmtx, g.min(most - 1) * 4); wide.push(w as f32 * 1000.0 / em); rows.extend((w as u16).to_be_bytes()); rows.extend((if g < most { n16(hmtx, g * 4 + 2) } else { n16(hmtx, most * 4 + (g - most) * 2) } as u16).to_be_bytes()) }
    let n = (ids.len() as u16).to_be_bytes();
    let (mut head2, mut hhea2, mut maxp2) = (head.to_vec(), hhea.to_vec(), maxp.to_vec());
    if head2.len() < 54 || hhea2.len() < 36 || maxp2.len() < 6 { return None }
    head2[8..12].fill(0); head2[50..52].copy_from_slice(&[0, 1]); hhea2[34..36].copy_from_slice(&n); maxp2[4..6].copy_from_slice(&n);
    let mut l: Vec<(&[u8], Vec<u8>)> = vec![(b"cvt ", table(b"cvt ").unwrap_or(&[]).to_vec()), (b"fpgm", table(b"fpgm").unwrap_or(&[]).to_vec()), (b"glyf", out), (b"head", head2), (b"hhea", hhea2), (b"hmtx", rows), (b"loca", place.iter().flat_map(|p| (*p as u32).to_be_bytes()).collect()), (b"maxp", maxp2), (b"prep", table(b"prep").unwrap_or(&[]).to_vec())];
    l.retain(|t| !t.1.is_empty());
    let k = l.len() as u16;
    let p = 1u16 << k.ilog2();
    let mut f = vec![0, 1, 0, 0];
    for v in [k, p * 16, p.ilog2() as u16, k * 16 - p * 16] { f.extend(v.to_be_bytes()) }
    let mut at = 12 + l.len() * 16;
    for (name, b) in &mut l {
        let long = b.len() as u32;
        while b.len() % 4 != 0 { b.push(0) }
        let sum = b.chunks(4).fold(0u32, |s, c| s.wrapping_add(u32::from_be_bytes([c[0], c[1], c[2], c[3]])));
        f.extend(&**name); f.extend(sum.to_be_bytes()); f.extend((at as u32).to_be_bytes()); f.extend(long.to_be_bytes());
        at += b.len();
    }
    for (_, b) in l { f.extend(b) }
    let z = |v: f32| v * 1000.0 / em;
    Some(Small { file: f, to, wide, sizes: [z(i16_(head, 36)), z(i16_(head, 38)), z(i16_(head, 40)), z(i16_(head, 42)), z(i16_(hhea, 4)), z(i16_(hhea, 6))] })
}
/// Tệp PDF có nhúng phông, chữ bôi đen và tìm được. None nếu không đọc được phông.
pub fn pdf(title: &str, pages: &[Page], fonts: &HashMap<u8, Source>) -> Option<Vec<u8>> {
    let mut faces: Vec<u8> = pages.iter().flat_map(|p| p.marks.iter().map(|m| m.face)).collect();
    faces.sort(); faces.dedup();
    let small: HashMap<u8, Small> = faces.iter().map(|f| Some((*f, shrink(fonts.get(f)?)?))).collect::<Option<_>>()?;
    let utf16 = |s: &str| s.encode_utf16().map(|u| format!("{u:04X}")).collect::<String>();
    // Vật 1: gốc, 2: danh sách trang, 3: thông tin; rồi 5 vật mỗi phông, 2 vật mỗi trang.
    let (font, page) = (|i: usize| 4 + i * 5, |i: usize| 4 + faces.len() * 5 + i * 2);
    let mut o: Vec<Vec<u8>> = vec![b"<</Type/Catalog/Pages 2 0 R>>".into(), format!("<</Type/Pages/Count {}/Kids[{}]>>", pages.len(), (0..pages.len()).map(|i| format!("{} 0 R ", page(i))).collect::<String>()).into(), format!("<</Title<FEFF{}>/Producer(Galoa Math)>>", utf16(title)).into()];
    let stream = |b: &[u8], more: &str| { let mut o = format!("<</Length {}{more}>>stream\n", b.len()).into_bytes(); o.extend(b); o.extend(b"\nendstream"); o };
    for (i, f) in faces.iter().enumerate() {
        let (s, k) = (&small[f], font(i));
        let name = format!("ABCDE{}+Galoa{f}", (b'A' + i as u8 % 26) as char);
        let v = s.sizes.map(|v| v.round() as i32);
        o.push(format!("<</Type/Font/Subtype/Type0/BaseFont/{name}/Encoding/Identity-H/DescendantFonts[{} 0 R]/ToUnicode {} 0 R>>", k + 1, k + 4).into());
        o.push(format!("<</Type/Font/Subtype/CIDFontType2/BaseFont/{name}/CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>/CIDToGIDMap/Identity/FontDescriptor {} 0 R/W[0[{}]]>>", k + 2, s.wide.iter().map(|w| format!("{w:.0} ")).collect::<String>()).into());
        o.push(format!("<</Type/FontDescriptor/FontName/{name}/Flags 4/FontBBox[{} {} {} {}]/ItalicAngle 0/Ascent {}/Descent {}/CapHeight 700/StemV 80/FontFile2 {} 0 R>>", v[0], v[1], v[2], v[3], v[4], v[5], k + 3).into());
        o.push(stream(&s.file, &format!("/Length1 {}", s.file.len())));
        let mut m: Vec<(u16, char)> = fonts[f].chars.iter().filter_map(|(g, c)| Some((*s.to.get(g)?, *c))).collect();
        m.sort();
        let mut t = String::from("/CIDInit/ProcSet findresource begin 12 dict begin begincmap/CMapName/G def/CMapType 2 def 1 begincodespacerange<0000><FFFF>endcodespacerange\n");
        for c in m.chunks(100) { let _ = writeln!(t, "{} beginbfchar", c.len()); for (g, c) in c { let _ = writeln!(t, "<{g:04X}><{}>", utf16(&c.to_string())); } t += "endbfchar\n" }
        o.push(stream((t + "endcmap end end").as_bytes(), ""));
    }
    let all: String = (0..faces.len()).map(|i| format!("/F{i} {} 0 R", font(i))).collect();
    for (i, p) in pages.iter().enumerate() {
        let mut s = String::from("0.1 G 0.1 g 0.6 w\n");
        for b in &p.boxes { let _ = writeln!(s, "{:.2} {:.2} {:.2} {:.2} re {}", b[0], A4.1 - b[1] - b[3], b[2], b[3], if b[3] < 2.0 { "f" } else { "S" }); }
        for m in &p.lines {
            let ((_, c, w), y) = (PENS[m.look.min(6) as usize], |y: f32| A4.1 - y);
            let c = [16, 8, 0].map(|i| format!("{:.3}", (c >> i & 255) as f32 / 255.0)).join(" ");
            let _ = write!(s, "q {c} RG {c} rg {w} w 1 J 1 j {}", if m.look == 2 { "[3 3] 0 d 0 J " } else { "" });
            if let [x, v, r] = m.at[..] {
                let (v, q) = (y(v), r * 0.5523);
                let _ = write!(s, "{:.2} {v:.2} m ", x + r);
                for (a, b) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0f32)] { let _ = write!(s, "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c ", x + a * r - b * q, v + b * r + a * q, x - b * r + a * q, v + a * r + b * q, x - b * r, v + a * r); }
            } else { for (i, a) in m.at.chunks(2).enumerate() { let _ = write!(s, "{:.2} {:.2} {} ", a[0], y(a[1]), if i == 0 { "m" } else { "l" }); } if m.at.len() == 6 { s += "h " } }
            s += if m.look > 5 { "f Q\n" } else { "S Q\n" };
        }
        let mut k = 0;
        while k < p.marks.len() {
            // Một dòng cùng phông, cùng cỡ thì ghi một lần, kèm khoảng xê dịch giữa hai chữ.
            let a = p.marks[k];
            let (f, i) = (&small[&a.face], faces.iter().position(|f| *f == a.face)?);
            let _ = write!(s, "BT {0} g {0} G {1} Tr {2:.2} w /F{i} {3:.2} Tf 1 0 0 1 {4:.2} {5:.2} Tm[", if a.grey { "0.4" } else { "0.1" }, if a.bold { 2 } else { 0 }, a.size * 0.028, a.size, a.x, A4.1 - a.y);
            let (mut x, blank) = (a.x, fonts[&a.face].chars.iter().find(|c| *c.1 == ' ').and_then(|c| f.to.get(c.0)));
            // Khoảng trống giữa hai từ ghi thành dấu cách thật, để chép ra không dính chữ.
            let space = |s: &mut String, x: &mut f32, to: f32| if let (Some(g), true) = (blank, to - *x > a.size * 0.12) { let _ = write!(s, "<{g:04X}>"); *x += f.wide[*g as usize] * a.size / 1000.0 };
            while let Some(m) = p.marks.get(k).filter(|m| (m.face, m.size, m.y, m.grey, m.bold) == (a.face, a.size, a.y, a.grey, a.bold) && m.x >= x - 1.0) {
                let g = *f.to.get(&m.id)?;
                space(&mut s, &mut x, m.x);
                let gap = (x - m.x) * 1000.0 / a.size;
                if gap.abs() >= 1.0 { let _ = write!(s, "{gap:.0}"); x = m.x }
                let _ = write!(s, "<{g:04X}>");
                x += f.wide[g as usize] * a.size / 1000.0;
                k += 1;
            }
            if let Some(m) = p.marks.get(k).filter(|m| (m.y - a.y).abs() < a.size * 0.5 && m.x > x) { space(&mut s, &mut x, m.x) }
            s += "]TJ ET\n";
        }
        o.push(format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Resources<</Font<<{all}>>>>/Contents {} 0 R>>", A4.0, A4.1, page(i) + 1).into());
        o.push(stream(s.as_bytes(), ""));
    }
    let mut f = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut at = vec![];
    for (i, b) in o.iter().enumerate() { at.push(f.len()); f.extend(format!("{} 0 obj\n", i + 1).bytes()); f.extend(b); f.extend(b"\nendobj\n") }
    let end = f.len();
    f.extend(format!("xref\n0 {}\n0000000000 65535 f \n", o.len() + 1).bytes());
    for a in at { f.extend(format!("{a:010} 00000 n \n").bytes()) }
    f.extend(format!("trailer<</Size {}/Root 1 0 R/Info 3 0 R>>\nstartxref\n{end}\n%%EOF\n", o.len() + 1).bytes());
    Some(f)
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn drops_links() { assert_eq!(plain("a [[X.y|số]] b [[z]] [[hỏng"), "a số b z [[hỏng") }
    #[test] fn finds_the_maths() {
        for (s, t) in [("Cho *n* là số", "Cho $n$ là số"), ("Viết *a* = 2*k* và *b* = 0.", "Viết $a=2k$ và $b=0$."), ("*a* + *b* = 2(*k* + *l*), nên", "$a+b=2(k+l)$, nên"), ("nếu x^{2} ≤ √2 thì 100% đúng", "nếu $x^{2}\\le \\sqrt{2}$ thì 100\\% đúng"), ("từ này *rất chẵn* nhé", "từ này \\emph{rất chẵn} nhé"), ("năm 2024 (hai) a_b", "năm 2024 (hai) a\\_b"), ("với mọi *x* ∈ ℝ, *y*", "với mọi $x\\in \\mathbb{R}$, $y$"),
            // Biến không được đánh dấu cũng phải thành công thức, chữ thường thì không.
            ("hence (2k)^{4} ≥ 16, while 4^{2k} is", "hence $(2k)^{4}\\ge 16$, while $4^{2k}$ is"), ("nên ab = ba và e(ez) = ez, to be so.", "nên $ab=ba$ và $e(ez)=ez$, to be so."), ("n > 0 (or m = 1) is", "$n>0$ (or $m=1$) is"), ("d = (2k + 1)² + 2b² − 2(2k + 1)b", "$d=(2k+1)^{2}+2b^{2}-2(2k+1)b$"), ("with n > 1 and 1 ≤ k. Then a prime p = de.", "with $n>1$ and $1\\le k$. Then a prime $p=de$."),
            ("by Nat.add_comm, i.e. it's a set of a and b", "by Nat.add\\_comm, i.e. it's a set of $a$ and $b$"), ("chia hết cho 3 (xem mục 2) và số a là", "chia hết cho 3 (xem mục 2) và số $a$ là"), ("the 2nd p-adic case, x' = 3", "the 2nd $p$-adic case, $x'=3$"), ("из n следует x − 1 ≥ 0", "из $n$ следует $x-1\\ge 0$")] { assert_eq!(words(s), t, "{s}") }
        for (s, t) in [("1 / (a^{3}(b + c)) = 2", "\\frac{1}{a^{3}(b+c)} =2"), ("1/(a³(b + c)) + (x+1)/2 ≥ 3/2", "\\frac{1}{a^{3}(b+c)}+ \\frac{x+1}{2}\\ge \\frac{3}{2}"), ("1/2x = ℤ/3ℤ", "1/2x=\\mathbb{Z}/3\\mathbb{Z}"), ("x²/(y+z)", "\\frac{x^{2}}{y+z}")] { assert_eq!(over(s), t, "{s}") }
        for (s, t) in [("n = 2k.", "n=2k."), ("abc = 1", "abc=1"), ("x²³ + a₁₀ = √(a+b)", "x^{23}+a_{10}=\\sqrt{a+b}"), ("gcd(a, b) = 1 với mọi n", "\\gcd (a,b)=1\\text{ với mọi }n"), ("∑_{i=1}^{n} i", "\\sum _{i=1}^{n}i")] { assert_eq!(math(s), t, "{s}") }
    }
    /// Chỉ bài hình mới kéo theo TikZ và bỏ số công thức; bài khác thì mẫu không đổi.
    #[test] fn only_figures_bring_tikz() {
        let f = Figure { say: "AB = AC".into(), dots: vec![Dot { name: "A".into(), at: [10.0, 20.0], tag: [5.0, 5.0], new: false }], marks: vec![Stroke { look: 0, at: vec![10.0, 20.0, 110.0, 220.0] }, Stroke { look: 4, at: vec![60.0, 60.0, 40.0] }] };
        let e = Block::Text(":: a = b".into());
        let a = tex(&[e.clone()], 0);
        assert!(a.contains("\\begin{equation}") && !a.contains("tikz") && !a.contains("@FIGURES@") && a.contains("\\usepackage{indentfirst}\n\\setlength"));
        let few = tex(&[Block::Side(f.clone(), vec!["(1) x".into()])], 0);
        let many = tex(&[e, Block::Side(f, vec!["(1) x".into(); 20])], 0);
        assert!(few.contains("\n\\begin{gmfigures}") && !few.contains("\n\\begin{gmside}"), "ít dòng thì hình đứng giữa");
        assert!(many.contains("\n\\begin{gmside}") && many.contains("equation*") && many.contains("\\draw[gmgoal]") && many.contains("circle ("), "{many}");
    }
    #[test] fn flattens_small_marks() { for (a, b) in [("(AA_{1}A_{2}), x^{10}", "(AA₁A₂), x¹⁰"), ("a_{qr} b_1 ^{", "a_qr b_1 ^{"), ("_", "_"), ("đường _{n+1}", "đường ₙ₊₁")] { assert_eq!(flat(a), b) } }
    #[test] fn odd_text_is_no_crash() { for s in ["", "^{", "√", "√(", "*", "**", "a^{b", "_{", "👨‍👩‍👧 \\ $ {", "((", "*a* (", ") *a*"] { let _ = (math(s), words(s), tex(&[Block::Text(s.into()), Block::Title(s.into())], 3)); } }
}
