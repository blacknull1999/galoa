//! Nút micro: nghe rồi ghi thành chữ ngay trên máy (xem `voice`). Tiếng nói không gửi đi đâu.
//! Mô hình của Telegram tải một lần khi chọn thứ tiếng; nghe xong thì trả lại bộ nhớ.
pub use super::tongues::*;
use super::{ai::Stop, json, setup, store, voice::{Model, Word, RATE}};
use crate::os::Mic;
use std::{fs, path::PathBuf, sync::Mutex, thread::sleep, time::{Duration, Instant}};

const FROM: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/7a22af6ecb5b28aab96afb92be6b528b079a4d7d/models/";
/// Một khúc tiếng 0,1 giây.
const BUF: usize = RATE / 10;
/// Im lặng chừng này giây thì tự tắt micro.
const QUIET: u64 = 20;

/// Thứ tiếng đang chọn; None là tắt.
pub fn chosen() -> Option<usize> { let v = store::load("voice.json"); TONGUES.iter().position(|t| t.1 == v.s("tongue")) }
/// Nhớ một lựa chọn về giọng nói.
pub fn keep(k: &str, x: json::V) -> Result<(), String> { let mut v = store::load("voice.json"); if !matches!(v, json::V::Obj(_)) { v = crate::obj!{} } v.set(k, x); store::save("voice.json", &v).map_err(|e| e.to_string()) }
pub fn choose(i: Option<usize>) -> Result<(), String> { let s = i.and_then(|i| TONGUES.get(i)).map_or("", |t| t.1); keep("tongue", s.into()) }
fn file(i: usize) -> PathBuf { store::dir().join("asr").join(format!("{}.tzf", TONGUES[i].2)) }
pub fn ready(i: usize) -> bool { file(i).is_file() }
/// Tải gói của thứ tiếng `i` nếu chưa có; `tell` nhận phần trăm.
pub fn fetch(i: usize, stop: &Stop, tell: &dyn Fn(u32)) -> Result<(), String> {
    // Vừa đổi thứ tiếng thì chờ lượt tải cũ dừng hẳn.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock();
    if ready(i) || stop.on() { return Ok(()) }
    let (name, size, hash) = PACKS.iter().find(|p| p.0 == TONGUES[i].2).ok_or("BAD_FILE")?;
    let gz = file(i).with_extension("gz");
    fs::create_dir_all(gz.parent().unwrap()).map_err(|e| e.to_string())?;
    setup::fetch(&format!("{FROM}{name}.tzf.gz"), &gz, *size, hash, stop, &|n| tell((n * 100 / size) as u32))?;
    let raw = fs::read(&gz).ok().and_then(|b| gunzip(&b));
    let _ = fs::remove_file(&gz);
    store::put(&file(i), &raw.ok_or("BAD_FILE")?).map_err(|e| e.to_string())
}
pub fn load(i: usize) -> Result<Model, String> { Model::load(&file(i), TONGUES[i].1).map_err(|_| { let _ = fs::remove_file(file(i)); "BAD_FILE".into() }) }
/// Nghe tới khi dừng hoặc im lâu; `say` nhận cả bài nói mỗi khi chữ đổi.
pub fn listen(i: usize, stop: &Stop, say: &dyn Fn(String)) -> Result<(), String> {
    // Mở micro trước khi nạp mô hình để không mất tiếng đầu.
    let mut mic = Mic::open().ok_or("NO_MIC")?;
    let m = load(i)?;
    let (mut talk, mut last, mut any, t0) = (Talk::new(&m), Instant::now(), false, Instant::now());
    loop {
        let end = stop.on() || last.elapsed().as_secs() >= QUIET;
        let x = mic.read(end);
        any |= x.iter().any(|v| *v != 0.0);
        if !x.is_empty() { if let Some(t) = talk.push(&x, false) { last = Instant::now(); say(t) } }
        // Máy chặn quyền thì micro vẫn mở nhưng chỉ toàn số 0.
        if !any && t0.elapsed().as_secs() >= 4 { return Err("DEAD_MIC".into()) }
        if end { break }
        sleep(Duration::from_millis(30));
    }
    drop(mic);
    if let Some(t) = talk.push(&[], true) { say(t) }
    Ok(())
}
fn upper(t: &str) -> String { let mut c = t.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }

/// Đoạn đang nói được nghe lại từ đầu mỗi lần có thêm tiếng, nên chữ cứ đúng dần; ngừng đủ lâu thì chốt và sang đoạn mới.
pub struct Talk<'a> { m: &'a Model, pub x: Vec<f32>, pub done: String, pub open: Vec<Word>, pub heard: usize, pub wait: usize, pub pause: f32 }
/// Ngừng nói chừng này giây thì hết câu.
const PAUSE: f32 = 1.5;
/// Đoạn dài hơn thế này (giây) thì cắt ở chỗ nghỉ dài nhất phía cuối.
const LONG: usize = 15;
const ENDS: [char; 12] = ['.', '?', '!', '…', '。', '？', '！', '।', '։', '።', '។', '။'];
/// Dấu chấm hết câu theo loại chữ của câu.
fn dot(t: &str) -> &'static str { match t.chars().last().map_or(0, |c| c as u32) { 0x3040..=0x9fff => "。", 0x900..=0x9ff => "।", 0x530..=0x58f => "։", 0x1200..=0x137f => "።", 0x1780..=0x17ff => "។", 0x1000..=0x109f => "။", 0xe00..=0xeff => "", _ => "." } }
/// Nối hai đoạn; chữ Trung và Nhật không cách.
fn glue(a: &str, b: &str) -> String { if a.is_empty() || b.is_empty() || a.chars().last().is_some_and(|c| matches!(c as u32, 0x3000..=0x9fff | 0xff00..=0xffef)) { format!("{a}{b}") } else { format!("{a} {b}") } }
fn join(w: &[Word]) -> String { w.iter().map(|w| &*w.text).collect::<Vec<_>>().join(" ") }
impl<'a> Talk<'a> {
    pub fn new(m: &'a Model) -> Self { Talk { pause: PAUSE, m, x: vec![], done: String::new(), open: vec![], heard: 0, wait: RATE / 2 } }
    pub fn text(&self) -> String { glue(&self.done, &self.cap(join(&self.open))) }
    /// Viết hoa chữ đầu câu.
    fn cap(&self, t: String) -> String { if !self.done.is_empty() && !self.done.ends_with(ENDS) { return t } upper(&t) }
    fn close(&mut self, n: usize, stop: bool) {
        let t = self.cap(join(&self.open[..n]));
        if t.is_empty() { return }
        self.done = glue(&self.done, &t);
        if stop && !t.ends_with(ENDS) && !t.ends_with([',', ':', '，', '、']) { self.done += dot(&t) }
        self.open.drain(..n);
    }
    /// Thêm tiếng; trả về cả bài nói nếu chữ vừa đổi.
    pub fn push(&mut self, x: &[f32], end: bool) -> Option<String> {
        self.x.extend_from_slice(x);
        let (was, t) = (self.text(), Instant::now());
        if self.x.len() == self.heard { let now = self.text(); return (now != was).then_some(now) }
        if self.x.len() - self.heard < self.wait && !end { return None }
        // Im phăng phắc thì khỏi nghe.
        let loud = self.x.chunks(BUF).any(|c| c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32 > 1e-6);
        self.open = if loud { self.m.hear(&self.x) } else { vec![] };
        self.heard = self.x.len();
        // Máy chậm thì nghe lại thưa hơn, để dùng nhiều nhất một phần ba thời gian.
        self.wait = ((t.elapsed().as_secs_f32() * 3.0 * RATE as f32) as usize).max(RATE / 2);
        let long = self.x.len() as f32 / RATE as f32;
        let cut = match self.open.last() {
            None => self.x.len().saturating_sub(RATE),
            Some(w) if long - w.end > self.pause => { let at = ((w.end + 1.0) * RATE as f32) as usize; self.close(self.open.len(), true); at }
            Some(_) if self.x.len() > LONG * RATE => {
                let gap = |i: usize| self.open[i].start - self.open[i - 1].end;
                match (1..self.open.len()).filter(|i| self.open[*i].start > long * 0.5).max_by(|a, b| gap(*a).total_cmp(&gap(*b))) {
                    Some(i) => { let at = (self.open[i].start - gap(i).min(0.4) / 2.0) * RATE as f32; self.close(i, false); at as usize }
                    None => { self.close(self.open.len(), false); self.x.len() }
                }
            }
            _ => 0,
        };
        self.x.drain(..cut.min(self.x.len()));
        self.heard = self.heard.min(self.x.len());
        let now = self.text();
        (now != was).then_some(now)
    }
}

/// Giải nén gzip (RFC 1951, 1952).
pub fn gunzip(b: &[u8]) -> Option<Vec<u8>> {
    if b.len() < 18 || b[..3] != [31, 139, 8] { return None }
    let mut p = 10;
    if b[3] & 4 != 0 { p += 2 + u16::from_le_bytes([b[10], b[11]]) as usize }
    for f in [8, 16] { if b[3] & f != 0 { p += b.get(p..)?.iter().position(|x| *x == 0)? + 1 } }
    if b[3] & 2 != 0 { p += 2 }
    let size = u32::from_le_bytes(b[b.len() - 4..].try_into().ok()?) as usize;
    let out = inflate(b.get(p..b.len() - 8)?, size)?;
    (out.len() == size).then_some(out)
}
struct Bits<'a> { b: &'a [u8], p: usize, v: u64, n: u32 }
impl Bits<'_> {
    fn fill(&mut self) { while self.n <= 48 { self.v |= (self.b.get(self.p).copied().unwrap_or(0) as u64) << self.n; self.p += 1; self.n += 8 } }
    fn get(&mut self, k: u32) -> usize { self.fill(); let r = self.v & ((1 << k) - 1); self.v >>= k; self.n -= k; r as usize }
    fn sym(&mut self, t: &[u16]) -> Option<usize> { self.fill(); let e = t[self.v as usize & 0x7fff]; let k = (e & 15) as u32; self.v >>= k; self.n -= k; (k > 0).then_some((e >> 4) as usize) }
}
/// Bảng tra 15 bit: mỗi ô là mã chữ và độ dài của nó.
fn table(len: &[u8]) -> Option<Vec<u16>> {
    let (mut t, mut code) = (vec![0u16; 1 << 15], 0usize);
    for l in 1..=15usize {
        for (s, _) in len.iter().enumerate().filter(|x| *x.1 as usize == l) {
            if code >> l != 0 { return None }
            let mut i = code.reverse_bits() >> (usize::BITS as usize - l);
            while i < 1 << 15 { t[i] = (s as u16) << 4 | l as u16; i += 1 << l }
            code += 1;
        }
        code <<= 1;
    }
    Some(t)
}
fn inflate(b: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut o: Vec<u8> = Vec::with_capacity(size);
    let mut r = Bits { b, p: 0, v: 0, n: 0 };
    loop {
        let last = r.get(1) == 1;
        let (lit, dist) = match r.get(2) {
            0 => {
                r.get(r.n % 8);
                let n = r.get(16);
                if n ^ 0xffff != r.get(16) { return None }
                // Trả lại các byte đã đọc trước.
                let from = r.p - r.n as usize / 8;
                o.extend_from_slice(b.get(from..from + n)?);
                (r.p, r.v, r.n) = (from + n, 0, 0);
                if last { return Some(o) }
                continue;
            }
            1 => { let mut l = [8u8; 288]; l[144..256].fill(9); l[256..280].fill(7); (table(&l)?, table(&[5; 30])?) }
            2 => {
                let (hl, hd, hc) = (r.get(5) + 257, r.get(5) + 1, r.get(4) + 4);
                let mut c = [0u8; 19];
                for i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(hc) { c[i] = r.get(3) as u8 }
                let (t, mut l) = (table(&c)?, vec![]);
                while l.len() < hl + hd {
                    let (v, n) = match r.sym(&t)? { 16 => (*l.last()?, r.get(2) + 3), 17 => (0, r.get(3) + 3), 18 => (0, r.get(7) + 11), s => (s as u8, 1) };
                    l.resize(l.len() + n, v);
                }
                if l.len() != hl + hd { return None }
                (table(&l[..hl])?, table(&l[hl..])?)
            }
            _ => return None,
        };
        loop {
            match r.sym(&lit)? {
                s @ 0..=255 => o.push(s as u8),
                256 => break,
                s => {
                    let s = s - 257;
                    let n = match s { 0..=7 => s + 3, 28 => 258, 8..=27 => { let e = s / 4 - 1; ((4 + s % 4) << e) + 3 + r.get(e as u32) } _ => return None };
                    let d = r.sym(&dist)?;
                    let d = match d { 0..=3 => d + 1, 4..=29 => { let e = d / 2 - 1; ((2 + d % 2) << e) + 1 + r.get(e as u32) } _ => return None };
                    let from = o.len().checked_sub(d)?;
                    if d >= n { o.extend_from_within(from..from + n) } else { for i in 0..n { o.push(o[from + i]) } }
                }
            }
            if o.len() > size || r.p > b.len() + 16 { return None }
        }
        if last { return Some(o) }
    }
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn every_tongue_has_a_pack() {
        for t in TONGUES { assert!(PACKS.iter().any(|p| p.0 == t.2), "{}", t.0) }
        for p in PACKS { assert!(p.2.len() == 64 && TONGUES.iter().any(|t| t.2 == p.0)) }
        assert_eq!((glue("你好。", "再见"), dot("再见"), glue("a.", "B"), dot("B")), ("你好。再见".into(), "。", "a. B".into(), "."));
    }
    #[test] fn unpacks() {
        // Mã cố định, rồi khối không nén.
        assert_eq!(inflate(&[75, 76, 132, 129, 164, 100, 0], 12).unwrap(), b"aaaaaaaaaabc");
        assert_eq!(inflate(&[1, 2, 0, 253, 255, 104, 105], 2).unwrap(), b"hi");
        assert!(gunzip(b"khong phai gzip").is_none());
    }
    /// Đọc tệp WAV 16 kHz một kênh ở ASR_WAV từng khúc như micro: `cargo test --release hears -- --ignored --nocapture`
    #[test] #[ignore] fn hears() {
        let m = load(chosen().unwrap_or(3)).unwrap();
        let b = fs::read(std::env::var("ASR_WAV").unwrap()).unwrap();
        let x: Vec<f32> = b[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        let (t, mut k) = (Instant::now(), Talk::new(&m));
        for c in x.chunks(BUF) { k.push(c, false); }
        k.push(&[], true);
        println!("{:.1} giây tiếng, nghe mất {:?}: {}", x.len() as f32 / RATE as f32, t.elapsed(), k.text());
        assert!(!k.text().is_empty());
    }
}
