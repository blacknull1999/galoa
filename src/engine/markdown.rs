//! Chữ từ trình duyệt gửi về: dọn sạch, và đổi nội dung dán có định dạng (HTML của Word, trang web) thành markdown.

/// Chỉ còn chữ, xuống dòng và dấu cách thường; không quá một dòng trống liền nhau.
pub fn clean(s: &str) -> String {
    let s: String = s.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| matches!(c, '\n' | '\t') || !c.is_control() && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')).map(|c| if c == '\u{a0}' { ' ' } else { c }).collect();
    let (mut o, mut gap) = (String::new(), 0);
    for l in s.lines() { let l = l.trim_end(); gap = if l.is_empty() { gap + 1 } else { 0 }; if gap < 2 { o += l; o.push('\n') } }
    o.trim().into()
}
fn entity(s: &str) -> Option<(String, usize)> {
    let end = s.char_indices().take(12).find(|c| c.1 == ';')?.0;
    let k = &s[1..end];
    let c = if let Some(n) = k.strip_prefix('#') { char::from_u32(n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?)? }
        else { match k { "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "nbsp" => ' ', "le" => '≤', "ge" => '≥', "ne" => '≠', "times" => '×', "divide" => '÷', "minus" => '−', "plusmn" => '±', "isin" => '∈', "forall" => '∀', "exist" => '∃', "infin" => '∞', "radic" => '√', "sum" => '∑', "int" => '∫', "pi" => 'π', "alpha" => 'α', "beta" => 'β', "hellip" => '…', "ndash" => '–', "mdash" => '—', "middot" => '·', "sup2" => '²', "sup3" => '³', "rarr" => '→', _ => return None } };
    Some((c.to_string(), end + 1))
}
/// Giá trị của thuộc tính `k` trong một thẻ.
fn attr(tag: &str, k: &str) -> String {
    let Some(i) = tag.to_ascii_lowercase().find(&format!("{k}=")) else { return String::new() };
    let r = &tag[i + k.len() + 1..];
    match r.chars().next() { Some(q @ ('"' | '\'')) => r[1..].split(q).next(), _ => r.split([' ', '>']).next() }.unwrap_or("").into()
}
/// Đổi HTML thành markdown. Công thức KaTeX và MathJax lấy đúng mã TeX kèm trong đó. Thẻ lạ thì bỏ thẻ, giữ chữ.
pub fn from_html(s: &str) -> String {
    let (mut o, mut r) = (String::new(), s);
    // Độ sâu của phần bị bỏ: tên thẻ đang bỏ và số lần nó lồng nhau.
    let mut skip: Option<(String, usize)> = None;
    let (mut lists, mut pre, mut tex): (Vec<usize>, bool, bool) = (vec![], false, false);
    fn line(o: &mut String) { while o.ends_with(' ') { o.pop(); } if !o.is_empty() && !o.ends_with('\n') { o.push('\n') } }
    while !r.is_empty() {
        if let Some(x) = r.strip_prefix("<!--") { r = x.find("-->").map_or("", |i| &x[i + 3..]); continue }
        if !r.strip_prefix('<').is_some_and(|x| x.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'))) {
            let c = r.chars().next().unwrap();
            let (t, n) = if c == '&' { entity(r).unwrap_or(("&".into(), 1)) } else { (c.to_string(), c.len_utf8()) };
            r = &r[n..];
            if skip.is_some() && !tex { continue }
            if pre || tex { o += &t } else if t.chars().all(char::is_whitespace) { if !o.is_empty() && !o.ends_with([' ', '\n']) { o.push(' ') } } else { o += &t }
            continue;
        }
        let Some(end) = r.find('>') else { break };
        let tag = &r[1..end];
        r = &r[end + 1..];
        let (off, body) = tag.strip_prefix('/').map_or((false, tag), |t| (true, t));
        let name = body.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("").to_ascii_lowercase();
        let name = name.as_str();
        if name == "annotation" { if off { if tex { o.push('$'); tex = false } } else if attr(tag, "encoding").contains("x-tex") { o.push('$'); tex = true } continue }
        if let Some((k, n)) = &mut skip { if name == k && !tag.ends_with('/') { if off { *n -= 1 } else { *n += 1 } if *n == 0 { skip = None } } continue }
        if !off && (matches!(name, "script" | "style" | "head" | "title" | "noscript" | "template" | "svg" | "object") || name == "math" && r.contains("x-tex") || name == "span" && attr(tag, "class").contains("katex-html")) { if !tag.ends_with('/') { skip = Some((name.into(), 1)) } continue }
        match name {
            "b" | "strong" => { if off { let t = o.trim_end().len(); let g = o[t..].to_string(); o.truncate(t); o += "**"; o += &g } else { o += "**" } }
            "i" | "em" | "var" => { if off { let t = o.trim_end().len(); let g = o[t..].to_string(); o.truncate(t); o.push('*'); o += &g } else { o.push('*') } }
            "sup" => o += if off { "}" } else { "^{" },
            "sub" => o += if off { "}" } else { "_{" },
            "pre" => { line(&mut o); o += "```\n"; pre = !off }
            "code" if !pre => o.push('`'),
            "br" => { while o.ends_with(' ') { o.pop(); } o.push('\n') }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => { line(&mut o); if off { o.push('\n') } else { o.push('\n'); o += &"#".repeat(name[1..].parse().unwrap_or(1)); o.push(' ') } }
            "ul" | "ol" => { line(&mut o); if off { lists.pop(); if lists.is_empty() { o.push('\n') } } else { lists.push(if name == "ol" { 1 } else { 0 }) } }
            "li" if !off => { line(&mut o); o += &"  ".repeat(lists.len().saturating_sub(1)); match lists.last_mut() { Some(n) if *n > 0 => { o += &format!("{n}. "); *n += 1 } _ => o += "- " } }
            "td" | "th" => if off { o += " | " } else if o.is_empty() || o.ends_with('\n') { o += "| " },
            "tr" | "li" => line(&mut o),
            "p" | "blockquote" | "table" => { line(&mut o); if off && lists.is_empty() { o.push('\n') } }
            "div" | "section" | "article" => line(&mut o),
            "img" => o += &attr(tag, "alt"),
            _ => {}
        }
    }
    clean(&o.replace("****", "").replace("\n**\n", "\n"))
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn cleans() { assert_eq!(clean("a\r\n\u{0}b\u{200b}\u{a0}c  \n\n\n\nd < e"), "a\nb c\n\nd < e") }
    #[test] fn turns_html_into_markdown() {
        assert_eq!(from_html("<html><head><style>p{}</style></head><body><!--x--><h2>Bài 1</h2><p>Cho <b>n</b> &lt; 3 v&#224; x<sup>2</sup> &ge; a<sub>1</sub>.</p><ul><li>một</li><li><i>hai</i></li></ul></body>"), "## Bài 1\n\nCho **n** < 3 và x^{2} ≥ a_{1}.\n\n- một\n- *hai*");
        assert_eq!(from_html("<ol><li>a<li>b</ol>c<br>d"), "1. a\n2. b\n\nc\nd");
        assert_eq!(from_html("Cho <span class=\"katex\"><math><semantics><mi>x</mi><annotation encoding=\"application/x-tex\">x^2 &lt; 1</annotation></semantics></math><span class=\"katex-html\"><span>x2</span></span></span> đúng"), "Cho $x^2 < 1$ đúng");
        assert!(!from_html("<script>alert(1)</script><img src=x onerror=alert(1) alt='hình'>").contains("alert"));
    }
    #[test] fn odd_html_is_no_crash() { for s in ["", "<", "a < b", "ế<", "<b", "&", "&#xffffffff;", "&ế;", "</li></ul>", "<svg", "<svg><svg></svg>", "<img alt=\"ế", "<a href=>ế", "<ế>"] { let _ = from_html(s); } assert_eq!(from_html("a < b và c > d"), "a < b và c > d") }
}
