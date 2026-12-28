//! Tệp người dùng đính kèm. Tệp chữ chép thẳng vào đề; ảnh và PDF thì gửi cho AI chép ra chữ một lần (xem `ai::read`).
use super::json::V;
use std::{fs, path::Path};

pub const WORDS: [&str; 7] = ["lean", "tex", "md", "txt", "csv", "json", "bib"];
pub const MEDIA: [(&str, &str); 6] = [("png", "image/png"), ("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("webp", "image/webp"), ("gif", "image/gif"), ("pdf", "application/pdf")];
/// Các đuôi tệp hiện trong hộp chọn.
pub fn all() -> Vec<&'static str> { MEDIA.iter().map(|m| m.0).chain(WORDS).collect() }
pub fn name(p: &str) -> &str { p.rsplit(['/', '\\']).next().unwrap_or(p) }
pub fn mime(p: &str) -> Option<&'static str> { let e = Path::new(p).extension()?.to_str()?.to_lowercase(); MEDIA.iter().find(|m| m.0 == e).map(|m| m.1) }
/// Tệp dùng được không; kiểm ngay lúc chọn để khỏi gửi rồi mới hỏng.
pub fn fits(p: &str) -> Result<(), String> {
    let n = fs::metadata(p).ok().filter(|m| m.is_file()).ok_or_else(|| format!("NO_ATTACH|{}", name(p)))?.len();
    if n > if mime(p).is_some() { 15_000_000 } else { 200_000 } { return Err(format!("BIG_ATTACH|{}", name(p))) }
    if mime(p).is_some() { Ok(()) } else { words(p).map(|_| ()) }
}
pub fn words(p: &str) -> Result<String, String> { fs::read(p).map_err(|_| format!("NO_ATTACH|{}", name(p))).and_then(|b| String::from_utf8(b).ok().filter(|s| !s.contains('\0')).ok_or_else(|| format!("BAD_ATTACH|{}", name(p)))).map(|s| s.trim_start_matches('\u{feff}').replace("\r\n", "\n").trim().to_string()) }
/// Cất một tệp từ trình duyệt vào thư mục riêng. Chỉ nhận đuôi trong danh sách và nội dung đúng với đuôi; tên không thể dẫn ra ngoài thư mục.
pub fn keep(dir: &Path, name_: &str, b: &[u8]) -> Result<std::path::PathBuf, String> {
    let n: String = name(name_).chars().filter(|c| !c.is_control() && !"<>:\"|?*".contains(*c)).collect();
    let (stem, ext) = n.rsplit_once('.').ok_or_else(|| format!("BAD_ATTACH|{n}"))?;
    let (stem, ext) = (stem.trim_matches(['.', ' ']).chars().take(80).collect::<String>(), ext.to_lowercase());
    let head: &[&[u8]] = match &*ext { "png" => &[b"\x89PNG\r\n\x1a\n"], "jpg" | "jpeg" => &[b"\xff\xd8\xff"], "gif" => &[b"GIF87a", b"GIF89a"], "webp" => &[b"RIFF"], "pdf" => &[b"%PDF-"], _ => &[b""] };
    if !all().contains(&&*ext) || !head.iter().any(|h| b.starts_with(h)) || ext == "webp" && b.get(8..12) != Some(b"WEBP") { return Err(format!("BAD_ATTACH|{n}")) }
    // Tên thiết bị của Windows như CON, NUL không dùng làm tên tệp được.
    let odd = { let u = stem.split('.').next().unwrap_or("").trim().to_uppercase(); matches!(&*u, "" | "CON" | "PRN" | "AUX" | "NUL") || (u.starts_with("COM") || u.starts_with("LPT")) && u.chars().count() == 4 };
    fs::create_dir_all(dir).map_err(|_| "NO_SAVE")?;
    let p = dir.join(format!("{}.{ext}", if odd { "tep" } else { &stem }));
    fs::write(&p, b).map_err(|_| "NO_SAVE")?;
    fits(&p.display().to_string()).inspect_err(|_| { let _ = fs::remove_file(&p); })?;
    Ok(p)
}
/// Ghép chữ gõ tay với các tệp chữ; trả về cả những tệp còn phải nhờ AI đọc.
pub fn join(text: &str, files: &[String]) -> Result<(String, Vec<String>), String> {
    let (media, plain): (Vec<String>, Vec<String>) = files.iter().cloned().partition(|f| mime(f).is_some());
    let mut o = text.trim().to_string();
    for f in &plain { let s = words(f)?; o = if o.is_empty() { s } else { format!("{o}\n\n[{}]\n{s}", name(f)) } }
    Ok((o, media))
}
/// Một ảnh hay PDF đã nạp, sẵn để gửi.
pub struct Media { pub path: String, pub mime: &'static str, pub data: String }
impl Media {
    pub fn open(p: &str) -> Result<Media, String> { fits(p)?; Ok(Media { path: p.into(), mime: mime(p).ok_or_else(|| format!("BAD_ATTACH|{}", name(p)))?, data: base64(&fs::read(p).map_err(|_| format!("NO_ATTACH|{}", name(p)))?) }) }
    pub fn pdf(&self) -> bool { self.mime == "application/pdf" }
    /// Dạng của chuẩn Anthropic.
    pub fn block(&self) -> V { crate::obj! { "type" => if self.pdf() { "document" } else { "image" }, "source" => crate::obj! { "type" => "base64", "media_type" => self.mime, "data" => &self.data } } }
}
pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) { let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; for i in 0..4 { o.push(if i > c.len() { '=' } else { A[(v >> (18 - 6 * i) & 63) as usize] as char }) } }
    o
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn packs() { assert_eq!(["", "a", "ab", "abc", "abcd"].map(|s| base64(s.as_bytes())), ["", "YQ==", "YWI=", "YWJj", "YWJjZA=="]) }
    #[test] fn keeps_only_safe_files() {
        let d = std::env::temp_dir().join(format!("{}-web-{}", crate::ID, std::process::id()));
        for (n, b) in [("a.exe", &b"MZ"[..]), ("a.png", b"MZ"), ("a.pdf", b"<html>"), ("khong-duoi", b"x"), ("a.txt", b"\0\x01"), ("a.webp", b"RIFF0000AVI "), ("x.png.exe", b"\x89PNG\r\n\x1a\n"), ("a.html", b"<p>"), ("", b"")] { assert!(keep(&d, n, b).is_err(), "{n}") }
        for (n, b, want) in [("../../đề bài.md", &b"xin"[..], "đề bài.md"), ("C:\\x\\CON.txt", b"a", "tep.txt"), ("..txt", b"a", "tep.txt"), ("Đề.PDF", b"%PDF-1.7", "Đề.pdf"), ("a:b?.lean", b"x", "ab.lean")] { let p = keep(&d, n, b).unwrap(); assert!(p.parent() == Some(&d) && p.file_name().unwrap() == want && p.is_file(), "{n}") }
        fs::remove_dir_all(d).unwrap();
    }
    #[test] fn joins_and_refuses() {
        let d = std::env::temp_dir().join(format!("{}-kem-{}", crate::ID, std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let f = |n: &str, b: &[u8]| { let p = d.join(n); fs::write(&p, b).unwrap(); p.display().to_string() };
        let (t, p, z) = (f("đề.txt", "xin\r\nchào".as_bytes()), f("b.PDF", b"%PDF"), f("c.zip", &[80, 0, 1]));
        assert_eq!(join("hỏi", &[t.clone(), p.clone()]).unwrap(), ("hỏi\n\n[đề.txt]\nxin\nchào".into(), vec![p.clone()]));
        assert_eq!(join(" ", &[t]).unwrap().0, "xin\nchào");
        assert!(fits(&p).is_ok() && fits(&z).unwrap_err().starts_with("BAD_ATTACH") && fits("khong-co.txt").unwrap_err().starts_with("NO_ATTACH"));
        assert!(Media::open(&p).unwrap().block().dump().contains("application/pdf") && Media::open(&p).unwrap().block().dump().contains("JVBE"));
        fs::remove_dir_all(d).unwrap();
    }
}
