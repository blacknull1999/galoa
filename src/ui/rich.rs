//! Chữ có liên kết: lời văn toán (nghiêng, mũ, chỉ số, công thức đứng riêng, canh đều hai bên) và mã Lean.
use super::{font::Fonts, geom::*};

/// Một chữ đã đặt chỗ. `y` là đường chân; `link` 0 là không có.
#[derive(Clone, Copy)] pub struct Bit { pub face: u8, pub id: u16, pub x: f32, pub y: f32, pub size: f32, pub link: u16, pub dim: bool }
/// `spots` là các khung của liên kết, đánh số từ 1 theo `links`.
#[derive(Default)] pub struct Rich { pub bits: Vec<Bit>, pub spots: Vec<(R, u16)>, pub links: Vec<String>, /** Từng dòng: mép trên, và chữ đầu tiên của nó. */ pub rows: Vec<(f32, usize)>, pub w: f32, pub h: f32, /** Số công thức đứng riêng đã đánh, tính cả các đoạn trước. */ pub eq: usize }
#[derive(Clone, Copy)] struct Cell { c: char, id: u16, face: u8, size: f32, up: f32, wide: f32, link: u16, dim: bool }

impl Rich {
    fn row(&mut self, l: &[Cell], x: f32, base: f32, top: f32, step: f32, gap: f32) {
        let mut x = x;
        if self.rows.last().is_none_or(|r| r.0 != top) { self.rows.push((top, self.bits.len())) }
        for c in l {
            if c.link > 0 { match self.spots.last_mut() { Some(s) if s.1 == c.link && s.0.y == top && (s.0.r - x).abs() < 0.5 + gap => s.0.r = x + c.wide, _ => self.spots.push((rc(x, top, c.wide, step), c.link)) } }
            if c.c != ' ' { self.bits.push(Bit { face: c.face, id: c.id, x, y: base - c.up, size: c.size, link: c.link, dim: c.dim }) }
            x += c.wide + if c.c == ' ' { gap } else { 0.0 };
        }
        self.w = self.w.max(x);
    }
    fn link(&mut self, name: &str) -> u16 { (self.links.iter().position(|l| l == name).unwrap_or_else(|| { self.links.push(name.into()); self.links.len() - 1 }) + 1).min(u16::MAX as usize) as u16 }
}
fn cell(f: &mut Fonts, c: char, face: usize, size: f32, up: f32, link: u16) -> Cell { let g = f.pick(c, face); Cell { c, id: g.id, face: g.face, size, up, wide: g.wide * size, link, dim: false } }
fn han(c: char) -> bool { matches!(c as u32, 0x2e80..=0x9fff | 0xf900..=0xfaff | 0xff00..=0xff60) }

pub const BARE: usize = usize::MAX;
/// Dàn lời văn. `face` 0 là chữ thường, 2 là chữ có chân.
/// `from` là số công thức đã đánh ở những đoạn trước, `BARE` là không đánh số.
pub fn text(f: &mut Fonts, s: &str, face: usize, size: f32, w: f32, from: usize) -> Rich {
    let (mut o, step, mut y, mut eq) = (Rich::default(), (size * 1.55).round(), 0.0, from);
    for p in s.split('\n') {
        let p = p.trim();
        if p.is_empty() { y += step * 0.5; continue }
        let shown = p.strip_prefix(":: ");
        let ch: Vec<char> = shown.unwrap_or(p).chars().collect();
        let (mut l, mut i, mut tilt, mut link, mut level): (Vec<Cell>, usize, bool, u16, Vec<i8>) = (vec![], 0, shown.is_some(), 0, vec![]);
        while i < ch.len() {
            let c = ch[i];
            let next = ch.get(i + 1).copied();
            if c == '[' && next == Some('[') {
                if let Some(end) = (i + 2..ch.len().saturating_sub(1)).find(|&k| ch[k] == ']' && ch[k + 1] == ']') {
                    let bar = (i + 2..end).find(|&k| ch[k] == '|');
                    let name: String = ch[i + 2..bar.unwrap_or(end)].iter().collect();
                    link = o.link(&name);
                    i = bar.map_or(i + 2, |b| b + 1);
                    continue;
                }
            }
            if link > 0 && c == ']' && next == Some(']') { link = 0; i += 2; continue }
            if c == '*' && (tilt && shown.is_none() || next.is_some_and(|n| n != ' ') && ch[i + 1..].contains(&'*')) { tilt ^= true; i += 1; continue }
            if matches!(c, '^' | '_') && next == Some('{') && ch[i..].contains(&'}') { level.push(if c == '^' { 1 } else { -1 }); i += 2; continue }
            if c == '}' && !level.is_empty() { level.pop(); i += 1; continue }
            if c == '`' { i += 1; continue }
            i += 1;
            if c.is_control() { continue }
            let up: f32 = level.iter().map(|&k| if k > 0 { 0.36 } else { -0.16 }).sum();
            let fc = if tilt && face == 2 && c.is_alphabetic() && !han(c) { 3 } else { face };
            l.push(cell(f, c, fc, if level.is_empty() { size } else { size * 0.7 }, up * size, link));
        }
        if shown.is_some() {
            // Công thức đứng riêng: ở giữa, đánh số bên phải.
            if eq != BARE { eq += 1 }
            y += step * 0.3;
            let long: f32 = l.iter().map(|c| c.wide).sum();
            let no: Vec<Cell> = if eq == BARE { String::new() } else { format!("({eq})") }.chars().map(|c| Cell { dim: true, ..cell(f, c, face, size * 0.9, 0.0, 0) }).collect();
            let nw: f32 = no.iter().map(|c| c.wide).sum();
            if long + nw * 2.0 + 20.0 <= w { o.row(&l, (w - long) / 2.0, y + step * 0.7, y, step, 0.0); o.row(&no, w - nw, y + step * 0.7, y, step, 0.0); y += step * 1.3; continue }
        }
        while !l.is_empty() {
            let (mut x, mut good, mut k) = (0.0, 0, 0);
            while k < l.len() {
                let c = l[k];
                if k > 0 && (l[k - 1].c == ' ' || (han(c.c) || han(l[k - 1].c)) && !"，。！？、；：）》」』”%,.!?:;)".contains(c.c)) { good = k }
                if c.c != ' ' && x + c.wide > w && k > 0 { break }
                x += c.wide;
                k += 1;
            }
            let last = k == l.len();
            let cut = if last { k } else if good > 0 { good } else { k };
            let end = l[..cut].iter().rposition(|c| c.c != ' ').map_or(0, |e| e + 1);
            let used: f32 = l[..end].iter().map(|c| c.wide).sum();
            let n = l[..end].iter().filter(|c| c.c == ' ').count();
            let gap = if last || n < 3 { 0.0 } else { let g = (w - used) / n as f32; if g < size * 0.6 { g } else { 0.0 } };
            o.row(&l[..end], 0.0, y + step * 0.7, y, step, gap);
            y += step;
            l.drain(..cut);
        }
        y += step * 0.22;
    }
    (o.h, o.eq) = (y, eq);
    o
}
/// Dàn mã Lean, mỗi tên trong `known` thành một liên kết. Trả thêm chỗ bắt đầu của từng dòng.
pub fn code(f: &mut Fonts, s: &str, size: f32, w: f32, known: &dyn Fn(&str) -> bool) -> (Rich, Vec<f32>) {
    let (mut o, step, mut y, mut tops, mut deep) = (Rich::default(), (size * 1.5).round(), 0.0, vec![], false);
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '\'' | '.' | '!' | '?' | '«' | '»');
    for p in s.lines() {
        tops.push(y);
        let ch: Vec<char> = p.chars().map(|c| if c == '\t' { ' ' } else { c }).collect();
        let (mut l, mut i): (Vec<Cell>, usize) = (vec![], 0);
        while i < ch.len() {
            let mut n = i + 1;
            let mut link = 0;
            let mut note = deep;
            if deep { while n <= ch.len() { if n > i + 1 && ch[n - 2] == '-' && ch[n - 1] == '/' { deep = false; break } if n == ch.len() { break } n += 1 } }
            else if ch[i..].starts_with(&['-', '-']) { n = ch.len(); note = true }
            else if ch[i..].starts_with(&['/', '-']) { deep = true; continue }
            else if word(ch[i]) { while n < ch.len() && word(ch[n]) { n += 1 } while n > i + 1 && ch[n - 1] == '.' { n -= 1 } let t: String = ch[i..n].iter().collect(); if known(&t) { link = o.link(&t) } }
            for &c in &ch[i..n] { if !c.is_control() { l.push(Cell { dim: note, ..cell(f, c, 4, size, 0.0, link) }) } }
            i = n;
        }
        let lead: f32 = l.iter().take_while(|c| c.c == ' ').map(|c| c.wide).sum::<f32>().min(w * 0.4) + size;
        let mut x0 = 0.0;
        loop {
            let (mut x, mut k, mut good) = (x0, 0, 0);
            while k < l.len() && (x + l[k].wide <= w || k == 0) { x += l[k].wide; k += 1; if l[k - 1].c == ' ' && k > 6 { good = k } }
            let cut = if k == l.len() || good == 0 { k } else { good };
            o.row(&l[..cut], x0, y + step * 0.72, y, step, 0.0);
            y += step;
            l.drain(..cut);
            if l.is_empty() { break }
            x0 = lead;
        }
    }
    tops.push(y);
    o.h = y;
    (o, tops)
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn lays_prose() {
        let mut f = Fonts::default();
        let r = text(&mut f, "Tổng của [[Even'|hai số chẵn]] *x*^{2} + y_{n} và [[h:ha|giả thiết]] là một số chẵn, với câu đủ dài để xuống dòng.\n:: x^{2} ≤ 1", 2, 16.0, 200.0, 0);
        assert_eq!(r.links, ["Even'", "h:ha"]);
        assert!(r.w <= 201.0 && r.h > 90.0 && r.spots.len() >= 2 && r.bits.iter().any(|b| b.size < 12.0));
        for s in ["[[", "[[a", "]]", "*", "^{", "a}b", "**", "[[|]]", ":: ", "\\", "👨‍👩‍👧"] { text(&mut f, s, 2, 16.0, 50.0, 0); }
        assert!(text(&mut f, "中文没有空格也要换行才可以", 2, 16.0, 60.0, 0).h > 60.0);
    }
    #[test] fn lays_code() {
        let mut f = Fonts::default();
        let (r, t) = code(&mut f, "/-- x\nEven' -/\ntheorem goal : Even' 2 := by -- Even'\n  exact h", 12.0, 150.0, &|n| n == "Even'" || n == "goal");
        assert!(t.len() == 5 && r.links == ["goal", "Even'"] && r.spots.len() == 2 && r.w <= 151.0);
    }
}
