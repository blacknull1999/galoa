//! Trang web của app: người khác mở bằng trình duyệt, còn mọi việc vẫn chạy trên máy này, chung phần xử lý và danh sách bài với cửa sổ.
//! Chỉ nghe ở 127.0.0.1; `ssh` tới VPS hoặc `cloudflared` mang nó ra ngoài. Đường dẫn có mã ngẫu nhiên, mỗi lần bật một mã khác, tự tắt sau một ngày.
//! Trình duyệt chỉ được làm đúng những việc trong `order`: không đụng tới agent, khoá, cài đặt máy, và không xoá được bài.
use crate::{engine::{files, json::{parse, V}, log, markdown, paper::tex, proc, project::{Project, STAGES}, store, tools, Cmd, Event}, os, ui::{font::Fonts, lang, paper, sheet::Sheet}};
use std::{collections::{HashMap, VecDeque}, io::{BufRead, BufReader, Read, Write}, net::{Shutdown, TcpListener, TcpStream}, process::Stdio, sync::{atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst}, mpsc::{channel, Receiver, RecvTimeoutError, Sender}, Arc, Condvar, Mutex, MutexGuard}, thread::spawn, time::{Duration, Instant}};

const PORT: u16 = 8711;
const DAY: Duration = Duration::from_secs(24 * 3600);
/// Nhiều kết nối nhất cùng lúc, chữ dài nhất của một tin, tệp nặng nhất.
const CROWD: usize = 48;
const LONG: usize = 100_000;
const HEAVY: usize = 15_000_000;
const HTML: &[u8] = include_bytes!("../assets/web/page.html");
const JS: &[u8] = include_bytes!("../assets/web/page.js");
const WASM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/page.wasm"));
const FONTS: [&[u8]; 5] = [include_bytes!("../assets/web/0.gz"), include_bytes!("../assets/web/1.gz"), include_bytes!("../assets/web/2.gz"), include_bytes!("../assets/web/3.gz"), include_bytes!("../assets/web/4.gz")];

/// Bản mới nhất của mọi bài, kèm số lần sửa. Bài cũ nhất đứng đầu.
struct Hall { list: Mutex<(u64, Vec<(u64, Arc<Project>)>)>, bell: Condvar, /** Lần bật thứ mấy; đổi là mọi kết nối cũ tự đóng. */ turn: AtomicU64, crowd: AtomicUsize }
static HALL: Hall = Hall { list: Mutex::new((0, vec![])), bell: Condvar::new(), turn: AtomicU64::new(0), crowd: AtomicUsize::new(0) };
/// Báo cho các luồng ghi. Cầm khoá một nhịp để tin không rơi đúng lúc luồng ghi sắp ngủ.
fn ring() { drop(hold(&HALL.list)); HALL.bell.notify_all(); }
fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
impl Hall {
    fn hear(&self, e: &Event) {
        let mut l = hold(&self.list);
        match e {
            Event::Project(p) => { l.0 += 1; let n = l.0; match l.1.iter_mut().find(|x| x.1.id == p.id) { Some(x) => *x = (n, p.clone()), None => l.1.push((n, p.clone())) } }
            Event::Gone(id) => l.1.retain(|x| x.1.id != *id),
            _ => return,
        }
        self.bell.notify_all();
    }
    fn find(&self, id: &str) -> Option<Arc<Project>> { hold(&self.list).1.iter().find(|x| x.1.id == id).map(|x| x.1.clone()) }
}
/// Đứng giữa cửa sổ và phần xử lý: nghe mọi kết quả, và nhận riêng lệnh bật tắt trang web.
pub fn join((to, from): (Sender<Cmd>, Receiver<Event>), wake: fn()) -> (Sender<Cmd>, Receiver<Event>) {
    let ((tx, jobs), (out, rx)) = (channel::<Cmd>(), channel());
    let up = out.clone();
    spawn(move || for e in from { HALL.hear(&e); if out.send(e).is_err() { break } wake() });
    spawn(move || {
        let tell = move |e| { let _ = up.send(e); wake() };
        for c in jobs { match c { Cmd::Web(true) => open(to.clone(), tell.clone()), Cmd::Web(false) => shut(), c => if to.send(c).is_err() { break } } }
        shut();
    });
    (tx, rx)
}
fn shut() { HALL.turn.fetch_add(1, SeqCst); ring(); }
fn on(turn: u64) -> bool { HALL.turn.load(SeqCst) == turn }

/// Mở cổng, rồi mở đường ra ngoài qua VPS hoặc `cloudflared`.
fn open(tx: Sender<Cmd>, tell: impl Fn(Event) + Send + Clone + 'static) {
    let turn = HALL.turn.fetch_add(1, SeqCst) + 1;
    let l = match TcpListener::bind(("127.0.0.1", PORT)).or_else(|_| TcpListener::bind("127.0.0.1:0")) { Ok(l) => l, Err(e) => { tell(Event::Web(false, String::new())); return tell(Event::Failed(e.to_string())) } };
    let (port, code) = (l.local_addr().map_or(PORT, |a| a.port()), tools::code());
    sweep();
    log::add("web", "on");
    listen(l, code.clone(), tx, turn);
    spawn(move || {
        let from = Instant::now();
        let vps = proc::which("ssh").and_then(|_| Vps::read(&std::fs::read_to_string(key("galoa.vps")).ok()?));
        if vps.is_none() && proc::which("cloudflared").is_none() { tell(Event::Web(true, format!("http://127.0.0.1:{port}/{code}/"))); tell(Event::Failed("NO_TUNNEL".into())); while going(turn, from) { nap(300) } }
        let mut bad = 0;
        // Đứt thì nối lại. Qua VPS liên kết giữ nguyên, qua Cloudflare là liên kết mới.
        while going(turn, from) {
            let mut w = Way { vps: vps.clone(), ..Way::default() };
            ride(&mut w, port, &code, turn, from, &tell);
            if !going(turn, from) { break }
            log::add("web", &w.why);
            if w.up { bad = 0; tell(Event::Web(true, String::new())) } else { bad += 1; if bad == 2 { tell(Event::Failed(format!("TUNNEL|{}", w.why))) } }
            let rest = Instant::now();
            while going(turn, from) && rest.elapsed().as_secs() < 5 { nap(200) }
        }
        // Hết ngày thì tự tắt.
        if on(turn) { shut(); log::add("web", "off after a day"); tell(Event::Web(false, String::new())) }
    });
}
fn going(turn: u64, from: Instant) -> bool { on(turn) && from.elapsed() < DAY }
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
/// Tệp cạnh khoá SSH của người dùng: `galoa` (khoá), `galoa.vps` (địa chỉ), `galoa.hosts` (khoá của VPS).
fn key(name: &str) -> std::path::PathBuf { std::path::PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default()).join(".ssh").join(name) }
/// VPS chỉ chuyển tiếp: `tên@máy https://địa-chỉ`.
#[derive(Clone)] struct Vps { login: String, url: String }
impl Vps {
    fn read(s: &str) -> Option<Vps> { let mut w = s.split_whitespace(); let (l, u) = (w.next()?, w.next()?); (l.contains('@') && !l.starts_with('-') && u.starts_with("https://")).then(|| Vps { login: l.into(), url: u.trim_end_matches('/').into() }) }
    /// Chạy ngay trong `.ssh` nên chỉ cần tên tệp: đường dẫn có dấu nháy thì `ssh` của Git không đọc được. Chỉ dùng đúng một khoá, và chỉ nối tới VPS có khoá đã ghi.
    fn args(&self, port: u16) -> Vec<String> {
        let o = ["BatchMode=yes", "IdentitiesOnly=yes", "ForwardAgent=no", "ExitOnForwardFailure=yes", "ServerAliveInterval=15", "ServerAliveCountMax=3", "ConnectTimeout=15", "StrictHostKeyChecking=yes", "IdentityFile=galoa", "UserKnownHostsFile=galoa.hosts"];
        o.iter().flat_map(|o| ["-o", o]).chain(["-F", "none", "-v", "-N", "-T", "-R", &format!("127.0.0.1:{PORT}:127.0.0.1:{port}"), &self.login]).map(String::from).collect()
    }
}
/// Một lần mở đường ra ngoài: `ssh` tới VPS nếu có, không thì `cloudflared`.
#[derive(Default)] struct Way { vps: Option<Vps>, link: String, up: bool, bad: u32, /** Lỗi gần nhất nó in ra. */ why: String }
impl Way {
    fn start(&self, port: u16) -> std::io::Result<std::process::Child> {
        let mut c = proc::quiet(&proc::which(if self.vps.is_some() { "ssh" } else { "cloudflared" }).ok_or(std::io::ErrorKind::NotFound)?);
        os::group(&mut c);
        if let Some(v) = &self.vps {
            c.current_dir(key("")).args(v.args(port));
        } else {
            // Cấu hình riêng của máy có thể đổi hướng đường hầm, nên trỏ vào một tệp trống.
            let cfg = store::dir().join("web").join("cloudflared.yml");
            let _ = store::put(&cfg, b"");
            c.arg("tunnel").arg("--config").arg(&cfg).args(["--no-autoupdate", "--url", &format!("http://127.0.0.1:{port}")]);
        }
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()
    }
    /// Nghe một dòng nó in ra. Chỉ đưa liên kết khi đã nối xong, không thì người nhận mở ra trang lỗi.
    fn hear(&mut self, s: &str, code: &str) -> Option<Event> {
        let s = s.trim();
        if let Some(v) = &self.vps {
            if !s.is_empty() && !s.starts_with("debug") { self.why = s.chars().take(200).collect() }
            if self.up || !s.contains("remote forward success") { return None }
            self.link = format!("{}/{code}/", v.url);
        } else {
            if let Some(e) = s.split(" ERR ").nth(1) { self.why = e.trim().chars().take(200).collect() }
            if self.up { return None }
            if let Some(u) = public(s) { self.link = format!("{u}/{code}/") }
            // Trượt hai lần thì báo một lần; cloudflared vẫn tự thử lại, nối được là liên kết hiện ra.
            if s.contains(" ERR ") && !self.link.is_empty() { self.bad += 1; if self.bad == 2 { return Some(Event::Failed("BLOCKED".into())) } }
            if !s.contains("Registered tunnel connection") || self.link.is_empty() { return None }
        }
        self.up = true;
        Some(Event::Web(true, self.link.clone()))
    }
}
/// Giữ một đường ra tới khi tắt, hết ngày hoặc nó đứt.
fn ride(w: &mut Way, port: u16, code: &str, turn: u64, from: Instant, tell: &impl Fn(Event)) {
    let job = os::Job::new();
    let mut ch = match w.start(port) { Ok(c) => c, Err(e) => { w.why = e.to_string(); return } };
    job.add(&ch);
    let ((tx, rx), r) = (channel(), ch.stderr.take());
    // Đọc hết những gì nó in, không thì nó đứng chờ.
    spawn(move || for s in r.into_iter().flat_map(|r| BufReader::new(r).split(b'\n').map_while(Result::ok)) { if tx.send(String::from_utf8_lossy(&s).into_owned()).is_err() { break } });
    while going(turn, from) {
        match rx.recv_timeout(Duration::from_millis(300)) { Ok(s) => if let Some(e) = w.hear(&s, code) { tell(e) }, Err(RecvTimeoutError::Timeout) => if !matches!(ch.try_wait(), Ok(None)) { break }, Err(_) => break }
    }
    job.kill();
    let _ = ch.kill();
    let _ = ch.wait();
}
/// Địa chỉ công khai trong một dòng của `cloudflared`.
fn public(s: &str) -> Option<String> { let r = &s[s.find("https://")? + 8..]; let h: String = r.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.')).collect(); (h.ends_with(".trycloudflare.com") && h != "api.trycloudflare.com").then(|| format!("https://{h}")) }
/// Tệp người dùng web gửi hôm trước không còn cần: AI đã chép ra chữ từ lúc nhận.
fn sweep() { for e in std::fs::read_dir(store::dir().join("web")).into_iter().flatten().flatten() { if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t > DAY)) { let p = e.path(); let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }; } } }

fn listen(l: TcpListener, code: String, tx: Sender<Cmd>, turn: u64) {
    let _ = l.set_nonblocking(true);
    spawn(move || while on(turn) {
        let Ok((mut s, _)) = l.accept() else { std::thread::sleep(Duration::from_millis(20)); continue };
        if HALL.crowd.fetch_add(1, SeqCst) >= CROWD { HALL.crowd.fetch_sub(1, SeqCst); continue }
        let (code, tx) = (code.clone(), tx.clone());
        spawn(move || { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve(&mut s, &code, tx, turn))); HALL.crowd.fetch_sub(1, SeqCst); });
    });
}
/// Một yêu cầu: cách gọi, đường dẫn, phần đầu, và phần thân đã tới sớm.
struct Ask { way: String, path: String, heads: Vec<(String, String)>, early: Vec<u8> }
impl Ask {
    fn read(s: &mut TcpStream) -> Option<Ask> {
        s.set_nonblocking(false).ok()?;
        s.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
        s.set_write_timeout(Some(Duration::from_secs(30))).ok()?;
        let (mut got, mut b, from) = (vec![], [0u8; 8192], Instant::now());
        let end = loop {
            let n = s.read(&mut b).ok().filter(|n| *n > 0)?;
            got.extend_from_slice(&b[..n]);
            if let Some(i) = got.windows(4).position(|w| w == b"\r\n\r\n") { break i }
            if got.len() > 32_768 || from.elapsed().as_secs() > 15 { return None }
        };
        let head = String::from_utf8_lossy(&got[..end]).into_owned();
        let mut l = head.lines();
        let mut first = l.next()?.split(' ');
        Some(Ask { way: first.next()?.into(), path: first.next()?.into(), heads: l.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.to_lowercase(), v.trim().into())).collect(), early: got.split_off(end + 4) })
    }
    fn head(&self, k: &str) -> &str { self.heads.iter().find(|h| h.0 == k).map_or("", |h| &h.1) }
    /// Phần thân, tới hạn mức thì thôi.
    fn body(&mut self, s: &mut TcpStream, most: usize) -> Option<Vec<u8>> {
        let want: usize = self.head("content-length").parse().ok().filter(|n| *n <= most)?;
        let mut b = std::mem::take(&mut self.early);
        b.truncate(want);
        let (mut x, from) = ([0u8; 16_384], Instant::now());
        while b.len() < want { if from.elapsed().as_secs() > 300 { return None } let k = x.len().min(want - b.len()); let n = s.read(&mut x[..k]).ok().filter(|n| *n > 0)?; b.extend_from_slice(&x[..n]) }
        Some(b)
    }
}
/// So hết mọi chữ để thời gian trả lời không để lộ mã.
fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |o, (x, y)| o | (x ^ y)) == 0 }
/// Chữ `%xx` trong đường dẫn.
fn unescape(s: &str) -> String { let b = s.as_bytes(); let (mut o, mut i) = (vec![], 0); while i < b.len() { match (b[i], b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())) { (b'%', Some(c)) => { o.push(c); i += 3 } (c, _) => { o.push(c); i += 1 } } } String::from_utf8_lossy(&o).into_owned() }
fn reply(s: &mut TcpStream, code: &str, kind: &str, more: &str, b: &[u8]) -> Option<()> {
    let head = format!("HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nX-Robots-Tag: noindex\r\n{more}\r\n", b.len());
    s.write_all(&[head.as_bytes(), b].concat()).ok()?;
    s.flush().ok()
}
fn serve(s: &mut TcpStream, code: &str, tx: Sender<Cmd>, turn: u64) -> Option<()> {
    let mut q = Ask::read(s)?;
    let (path, query) = q.path.split_once('?').map_or((q.path.clone(), String::new()), |(a, b)| (a.into(), b.into()));
    let (key, rest) = path.strip_prefix('/')?.split_once('/').unwrap_or(("", ""));
    let none = |s: &mut TcpStream| reply(s, "404 Not Found", "text/plain", "", b"");
    if !same(key, code) { return none(s) }
    let host = q.head("host").to_string();
    // Trang khác không được nhờ trình duyệt của người dùng gọi vào đây.
    let ours = q.head("origin").split_once("://").is_some_and(|o| o.1 == host);
    const PLAIN: &str = "text/plain; charset=utf-8";
    match (q.way.as_str(), rest) {
        ("GET", "") => reply(s, "200 OK", "text/html; charset=utf-8", &format!("Cache-Control: no-store\r\nContent-Security-Policy: default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; font-src 'self'; connect-src 'self' ws://{host} wss://{host}; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n"), HTML),
        ("GET", "page.js") => reply(s, "200 OK", "text/javascript; charset=utf-8", "Cache-Control: no-cache\r\n", JS),
        ("GET", "page.wasm") => reply(s, "200 OK", "application/wasm", "Cache-Control: no-cache\r\n", WASM),
        ("GET", f) if f.strip_suffix(".ttf").and_then(|n| n.parse::<usize>().ok()).is_some_and(|i| i < FONTS.len()) => reply(s, "200 OK", "font/ttf", "Content-Encoding: gzip\r\nCache-Control: private, max-age=86400\r\n", FONTS[f[..1].parse::<usize>().ok()?]),
        ("GET", "ws") if ours && q.head("upgrade").eq_ignore_ascii_case("websocket") => {
            // Gửi trọn trong một lần, không để thành nhiều gói nhỏ.
            s.write_all(format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", accept(q.head("sec-websocket-key"))).as_bytes()).ok()?;
            talk(s, std::mem::take(&mut q.early), tx, turn)
        }
        ("POST", "file") if ours => {
            let name = unescape(query.strip_prefix("name=").unwrap_or(""));
            let Some(b) = q.body(s, HEAVY) else {
                let r = reply(s, "413 Content Too Large", PLAIN, "", format!("BIG_ATTACH|{}", files::name(&name)).as_bytes());
                // Đọc bỏ phần đang tới một lúc, không thì trình duyệt chỉ thấy đứt kết nối.
                let _ = (s.shutdown(Shutdown::Write), s.set_read_timeout(Some(Duration::from_secs(2))));
                let _ = std::io::copy(&mut (&mut *s).take(HEAVY as u64 * 10), &mut std::io::sink());
                return r;
            };
            let id = tools::code();
            match files::keep(&store::dir().join("web").join(&id), &name, &b) { Ok(p) => reply(s, "200 OK", PLAIN, "", format!("{id}/{}", files::name(&p.display().to_string())).as_bytes()), Err(e) => { let _ = std::fs::remove_dir(store::dir().join("web").join(&id)); reply(s, "422 Unprocessable Content", PLAIN, "", e.as_bytes()) } }
        }
        ("POST", "markdown") if ours => { let b = q.body(s, 4 << 20)?; reply(s, "200 OK", PLAIN, "", markdown::from_html(&String::from_utf8_lossy(&b)).as_bytes()) }
        _ => none(s),
    }
}

// ---- WebSocket ----
/// SHA-1 chỉ để bắt tay theo chuẩn WebSocket, không dùng cho việc bảo mật nào.
fn sha1(b: &[u8]) -> [u8; 20] {
    let mut h = [0x67452301u32, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut m = b.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 { m.push(0) }
    m.extend((b.len() as u64 * 8).to_be_bytes());
    for c in m.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (w, c) in w.iter_mut().zip(c.chunks_exact(4)) { *w = u32::from_be_bytes([c[0], c[1], c[2], c[3]]) }
        for i in 16..80 { w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1) }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i / 20 { 0 => (b & c | !b & d, 0x5A827999), 1 => (b ^ c ^ d, 0x6ED9EBA1), 2 => (b & c | b & d | c & d, 0x8F1BBCDC), _ => (b ^ c ^ d, 0xCA62C1D6u32) };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (a, b, c, d, e) = (t, a, b.rotate_left(30), c, d);
        }
        for (h, v) in h.iter_mut().zip([a, b, c, d, e]) { *h = h.wrapping_add(v) }
    }
    let mut o = [0; 20];
    for (o, h) in o.chunks_exact_mut(4).zip(h) { o.copy_from_slice(&h.to_be_bytes()) }
    o
}
fn accept(key: &str) -> String { files::base64(&sha1(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes())) }
/// Một khung gửi đi: 1 chữ, 2 dữ liệu, 8 đóng, 9 hỏi thăm, 10 đáp.
fn frame(kind: u8, b: &[u8]) -> Vec<u8> { let mut o = vec![0x80 | kind]; match b.len() { n if n < 126 => o.push(n as u8), n if n < 65_536 => { o.push(126); o.extend((n as u16).to_be_bytes()) } n => { o.push(127); o.extend((n as u64).to_be_bytes()) } } o.extend(b); o }
/// Đọc một tin trọn vẹn; tin chia thành nhiều khung thì ghép lại. None là hỏng, quá dài, hoặc đã đóng.
fn hear(r: &mut impl Read) -> Option<(u8, Vec<u8>)> {
    let (mut kind, mut all) = (0, vec![]);
    loop {
        let mut h = [0u8; 2];
        r.read_exact(&mut h).ok()?;
        let (end, k) = (h[0] & 0x80 != 0, h[0] & 15);
        // Trình duyệt luôn phải che dữ liệu gửi đi.
        if h[0] & 0x70 != 0 || h[1] & 0x80 == 0 { return None }
        let n = match h[1] & 127 { 126 => { let mut b = [0; 2]; r.read_exact(&mut b).ok()?; u16::from_be_bytes(b) as usize } 127 => { let mut b = [0; 8]; r.read_exact(&mut b).ok()?; usize::try_from(u64::from_be_bytes(b)).ok()? } n => n as usize };
        if n > (LONG * 8).saturating_sub(all.len()) { return None }
        let (mut key, mut b) = ([0; 4], vec![0; n]);
        r.read_exact(&mut key).ok()?;
        r.read_exact(&mut b).ok()?;
        for (i, x) in b.iter_mut().enumerate() { *x ^= key[i % 4] }
        // Khung điều khiển có thể chen giữa một tin dài.
        if k >= 8 { return if end && n < 126 && all.is_empty() { Some((k, b)) } else if k == 8 || n > 125 { None } else { continue } }
        if (k == 0) == (kind == 0) { return None }
        if k > 0 { kind = k }
        all.extend(b);
        if end { return Some((kind, all)) }
    }
}
/// Thứ luồng đọc nhờ luồng ghi gửi đi, và bài người dùng đang mở.
#[derive(Default)] struct Desk { out: VecDeque<Vec<u8>>, open: String, end: bool }
fn talk(s: &mut TcpStream, early: Vec<u8>, tx: Sender<Cmd>, turn: u64) -> Option<()> {
    // Luồng ghi hỏi thăm mỗi 20 giây, nên im hẳn một phút là đã mất kết nối.
    s.set_read_timeout(Some(Duration::from_secs(60))).ok()?;
    let _ = s.set_nodelay(true);
    let desk = Arc::new(Mutex::new(Desk::default()));
    let (d, mut w) = (desk.clone(), s.try_clone().ok()?);
    let h = spawn(move || { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| push(&mut w, &d, turn))); let _ = w.shutdown(Shutdown::Both); });
    let mut r = BufReader::new(std::io::Cursor::new(early).chain(&mut *s));
    let mut times: VecDeque<Instant> = VecDeque::new();
    while let Some((k, b)) = hear(&mut r).filter(|_| on(turn)) {
        let back = match k {
            8 => break,
            9 => Some(frame(10, &b)),
            1 => {
                times.push_back(Instant::now());
                while times.front().is_some_and(|t| t.elapsed().as_secs() >= 10) { times.pop_front(); }
                let r = if times.len() > 40 { Err("SLOW".into()) } else { order(&String::from_utf8_lossy(&b), &tx, &desk) };
                r.err().map(|e: String| frame(1, crate::obj! { "note" => e }.dump().as_bytes()))
            }
            _ => None,
        };
        if let Some(f) = back { hold(&desk).out.push_back(f) }
        ring();
    }
    hold(&desk).end = true;
    ring();
    let _ = h.join();
    Some(())
}
/// Mọi việc trình duyệt được phép nhờ.
fn order(s: &str, tx: &Sender<Cmd>, desk: &Mutex<Desk>) -> Result<(), String> {
    let v = parse(s).ok_or("SHAPE")?;
    let send = |c| tx.send(c).map_err(|_| "CRASH".to_string());
    let lang = (v.i("lang").max(0) as usize).min(3);
    let text = || { let t = markdown::clean(v.s("text")); if t.chars().count() > LONG { Err("LONG".to_string()) } else { Ok(t) } };
    let files = || v.get("files").list().iter().take(8).map(|f| kept(f.str())).collect::<Result<Vec<String>, String>>();
    if v.s("do") == "open" { hold(desk).open = v.s("id").into(); return Ok(()) }
    if v.s("do") == "new" {
        let (t, f) = (text()?, files()?);
        if t.is_empty() && f.is_empty() { return Ok(()) }
        let p = Project::with(&t, lang, &f)?;
        p.save().map_err(|e| e.to_string())?;
        return send(if p.settled { Cmd::Go(p.id) } else { Cmd::Answer(p.id) });
    }
    // Chỉ nhận mã của bài đang có, nên không thể chỉ tới thư mục khác.
    let p = HALL.find(v.s("id")).ok_or("CRASH")?;
    let id = p.id.clone();
    match v.s("do") {
        "say" => { let (t, f) = (text()?, files()?); if t.is_empty() && f.is_empty() { Ok(()) } else { send(Cmd::Say(id, t, f)) } }
        "go" if p.stage < STAGES => send(Cmd::Go(id)),
        "halt" => send(Cmd::Halt(id)),
        "tell" if p.stage >= STAGES && !p.running => send(Cmd::Tell(id, lang)),
        _ => Ok(()),
    }
}
/// Đường dẫn thật của một tệp đã nhận: `mã/tên`, và đúng là nằm trong thư mục của trang web.
fn kept(s: &str) -> Result<String, String> {
    let bad = || format!("NO_ATTACH|{}", files::name(s));
    let (id, n) = s.split_once('/').ok_or_else(bad)?;
    if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) || n.contains(['/', '\\', ':']) || n.starts_with('.') { return Err(bad()) }
    let p = store::dir().join("web").join(id).join(n).display().to_string();
    files::fits(&p).map(|_| p)
}

/// Những mục của bài mà trang web cần. Đường dẫn tệp, bản dịch cũ và dấu kiểm ở lại máy; diễn biến chỉ gửi khi đang mở bài hoặc bài đang chạy.
fn view(p: &Project, log: bool) -> V { let V::Obj(o) = p.dump() else { return V::Null }; V::Obj(o.into_iter().filter(|(k, _)| !matches!(k.as_str(), "files" | "told" | "sealed" | "until" | "checked") && (log || k != "log")).collect()) }
/// Chỉ những gì đã đổi so với bản trình duyệt đang có. Diễn biến dài thêm thì gửi phần thêm.
fn delta(p: &Project, was: Option<&V>, now: &V) -> V {
    let (mut set, mut more) = (crate::obj! {}, None);
    if let V::Obj(o) = now { for (k, v) in o {
        let old = was.map_or(&V::Null, |w| w.get(k));
        if old == v && was.is_some() { continue }
        if k == "log" { let (a, b) = (old.list(), v.list()); if !a.is_empty() && b.starts_with(a) { more = Some(b[a.len()..].to_vec()); continue } }
        set.set(k, v);
    } }
    let mut o = crate::obj! { "id" => &p.id, "running" => p.running, "talking" => p.talking, "set" => set };
    if let Some(m) = more { o.set("more", m); }
    o
}
/// Lỗi và diễn biến có thể nhắc tới thư mục người dùng; trang web chỉ thấy `~`.
fn hide(s: String) -> String {
    let Some(h) = std::env::home_dir().map(|h| h.display().to_string()).filter(|h| h.len() > 3) else { return s };
    [h.replace('\\', "\\\\"), h.replace('\\', "\\\\\\\\"), h.replace('\\', "/"), h].iter().fold(s, |s, h| s.replace(h, "~"))
}
fn push(w: &mut TcpStream, desk: &Mutex<Desk>, turn: u64) -> Option<()> {
    let mut sent: HashMap<String, (u64, bool, V)> = HashMap::new();
    // Bản PDF và TeX đã đẩy: dấu của lời văn lúc đó.
    let mut papers: HashMap<String, V> = HashMap::new();
    let mut fonts = Fonts::default();
    let mut beat = Instant::now();
    let ids: Vec<V> = hold(&HALL.list).1.iter().map(|x| V::from(&x.1.id)).collect();
    w.write_all(&frame(1, crate::obj! { "hello" => ids }.dump().as_bytes())).ok()?;
    let mut seen = u64::MAX;
    loop {
        let (out, open) = { let mut d = hold(desk); if d.end { return Some(()) } (std::mem::take(&mut d.out), d.open.clone()) };
        if !on(turn) { let _ = w.write_all(&frame(8, &[])); return Some(()) }
        for f in out { w.write_all(&f).ok()? }
        let list: Vec<(u64, Arc<Project>)> = { let l = hold(&HALL.list); seen = if seen == u64::MAX { 0 } else { l.0 }; l.1.clone() };
        let gone: Vec<String> = sent.keys().filter(|id| !list.iter().any(|x| x.1.id == **id)).cloned().collect();
        for id in gone { sent.remove(&id); papers.remove(&id); w.write_all(&frame(1, crate::obj! { "gone" => id }.dump().as_bytes())).ok()? }
        let mut fresh = vec![];
        for (n, p) in &list {
            let log = p.running || p.id == open || sent.get(&p.id).is_some_and(|s| s.1);
            if sent.get(&p.id).is_some_and(|s| s.0 == *n && s.1 == log) { continue }
            let now = view(p, log);
            let old = sent.get(&p.id);
            // Bài vừa giải xong trong lúc trang đang mở: đẩy bản in ngay, không đợi mở bài.
            if old.is_some_and(|o| o.2.i("stage") < STAGES as i64) && p.stage >= STAGES { fresh.push(p.id.clone()) }
            let d = delta(p, old.map(|o| &o.2), &now);
            w.write_all(&frame(1, hide(d.dump()).as_bytes())).ok()?;
            sent.insert(p.id.clone(), (*n, log, now));
        }
        let due: Vec<_> = list.iter().map(|x| &x.1).filter(|p| (p.id == open || fresh.contains(&p.id) || papers.contains_key(&p.id)) && paper::ready(p)).collect();
        for p in due {
            let mark = crate::arr![p.lang, &p.title, &p.input, sent[&p.id].2.get("text")];
            if papers.get(&p.id) == Some(&mark) { continue }
            for pdf in [true, false] { if let Some(b) = print(&mut fonts, p, pdf) { let mut o = vec![pdf as u8, p.id.len() as u8]; o.extend(p.id.as_bytes()); o.extend(b); w.write_all(&frame(2, &o)).ok()? } }
            papers.insert(p.id.clone(), mark);
        }
        if beat.elapsed().as_secs() >= 20 { beat = Instant::now(); w.write_all(&frame(9, &[])).ok()? }
        w.flush().ok()?;
        // Gom các lần sửa liền nhau thành một tin.
        std::thread::sleep(Duration::from_millis(100));
        let l = hold(&HALL.list);
        if l.0 == seen && l.1.len() == list.len() && on(turn) && { let d = hold(desk); d.out.is_empty() && !d.end && d.open == open } { drop(HALL.bell.wait_timeout(l, Duration::from_secs(1))) }
    }
}
/// Dàn bản in trên máy này, đúng bằng bản của cửa sổ app.
fn print(f: &mut Fonts, p: &Project, pdf: bool) -> Option<Vec<u8>> { lang::within(p.lang, || if pdf { Sheet::new(f, p, true)?.pack(f) } else { Some(tex(&paper::blocks(p), p.lang).into_bytes()) }) }

#[cfg(test)]
mod tests { use super::*;
    fn mask(kind: u8, b: &[u8], end: bool) -> Vec<u8> { let mut o = frame(kind, b); if !end { o[0] &= 0x7f } o[1] |= 0x80; let at = o.len() - b.len(); let key = [7, 1, 9, 3]; for (i, x) in o[at..].iter_mut().enumerate() { *x ^= key[i % 4] } o.splice(at..at, key); o }
    #[test] fn shakes_hands() { assert_eq!(accept("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=") }
    #[test] fn reads_frames() {
        for n in [0, 5, 125, 126, 70_000] { let b = vec![b'x'; n]; assert_eq!(hear(&mut &mask(1, &b, true)[..]), Some((1, b))) }
        let two = [mask(1, b"xin ", false), mask(9, b"", true), mask(0, "chào".as_bytes(), true)].concat();
        assert_eq!(hear(&mut &two[..]), Some((1, "xin chào".into())));
        // Không che, dài quá, cụt, hoặc nối vào chỗ không có gì.
        for b in [frame(1, b"x"), mask(1, &vec![0; LONG * 8 + 1], true), mask(1, b"abc", true)[..5].to_vec(), mask(0, b"x", true), vec![0x81, 0xff, 255, 255, 255, 255, 255, 255, 255, 255], vec![]] { assert!(hear(&mut &b[..]).is_none()) }
    }
    #[test] fn goes_through_the_vps() {
        for x in ["", "galoa@1.2.3.4", "-oProxyCommand=x@y https://a.b", "a@b http://a.b"] { assert!(Vps::read(x).is_none()) }
        let mut w = Way { vps: Vps::read("galoa@1.2.3.4 https://a.b/\r\n"), ..Way::default() };
        assert!(w.hear("galoa@1.2.3.4: Permission denied (publickey).\r", "ma").is_none() && w.why.ends_with("(publickey).") && !w.up);
        let up = "debug1: remote forward success for: listen 127.0.0.1:8711, connect 127.0.0.1:8711\r";
        assert!(matches!(w.hear(up, "ma"), Some(Event::Web(true, l)) if l == "https://a.b/ma/") && w.hear(up, "ma").is_none());
    }
    /// Máy có thể có nhiều `ssh` (của Windows, của Git), bản nào đứng trước trong PATH cũng phải đọc được lệnh. `-G` chỉ đọc lệnh, không nối đi đâu.
    #[test] fn every_ssh_understands() {
        let v = Vps::read("galoa@1.2.3.4 https://a.b").unwrap();
        assert!(!v.args(1).iter().any(|a| a.contains(['"', '\'', '\\', ' '])));
        for d in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
            let Some(exe) = proc::which(&d.join("ssh").to_string_lossy()) else { continue };
            let o = proc::quiet(&exe).arg("-G").args(v.args(1)).output().unwrap();
            let said = String::from_utf8_lossy(&o.stdout).to_lowercase();
            assert!(o.status.success() && said.contains("identityfile galoa") && said.contains("userknownhostsfile galoa.hosts"), "{}: {}", exe.display(), String::from_utf8_lossy(&o.stderr));
            println!("{}", exe.display());
        }
    }
    #[test] fn finds_the_link() { assert_eq!(public("INF |  https://a-b-c.trycloudflare.com   |").unwrap(), "https://a-b-c.trycloudflare.com"); assert!(public("Requesting https://api.trycloudflare.com/tunnel").is_none() && public("https://evil.com/.trycloudflare.com").is_none() && public("x").is_none()) }
    #[test] fn gives_the_link_only_when_it_works() {
        let (url, bad, good) = ("Z INF |  https://a-b.trycloudflare.com  |", "Z ERR Failed to dial a quic connection error=\"timeout\" connIndex=0", "Z INF Registered tunnel connection connIndex=0 location=x protocol=http2");
        let mut w = Way::default();
        assert!(w.hear(url, "ma").is_none() && w.hear(bad, "ma").is_none());
        assert!(matches!(w.hear(bad, "ma"), Some(Event::Failed(e)) if e == "BLOCKED") && w.hear(bad, "ma").is_none());
        assert!(matches!(w.hear(good, "ma"), Some(Event::Web(true, l)) if l == "https://a-b.trycloudflare.com/ma/") && w.hear(good, "ma").is_none());
    }
    #[test] fn sends_only_changes_and_no_paths() {
        let mut p = Project { id: "a1".into(), files: vec!["C:\\bi-mat.png".into()], ..Default::default() };
        p.say("Lean", "lean", "một");
        let a = view(&p, true);
        assert!(!a.dump().contains("bi-mat"));
        p.say("Lean", "lean", "hai"); p.stage = 2;
        let b = view(&p, true);
        let d = delta(&p, Some(&a), &b);
        assert!(d.get("more").list().len() == 1 && d.at("set.stage").num() == Some(2.0) && !d.get("set").has("log") && !d.get("set").has("title"));
        assert!(delta(&p, None, &b).get("set").has("log") && !view(&p, false).has("log"));
        let h = std::env::home_dir().unwrap().join("x").display().to_string();
        assert!(!hide(V::from(&h).dump()).contains(&V::from(&std::env::home_dir().unwrap().display().to_string()).dump().trim_matches('"').to_string()));
    }
    #[test] fn takes_only_its_own_files() { for s in ["", "x", "../../a.txt", "0123456789abcdef0123456789abcdef/../a.txt", "0123456789abcdef0123456789abcdef/C:a.txt", "0123456789abcdef0123456789abcdef/khong-co.txt", "C:/Windows/win.ini"] { assert!(kept(s).is_err(), "{s}") } }
    #[test] fn guards_the_door() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let (tx, rx) = channel();
        listen(l, "ma-thu".into(), tx, HALL.turn.load(SeqCst));
        let go = |s: String| { let mut c = TcpStream::connect(at).unwrap(); c.write_all(s.as_bytes()).unwrap(); let mut o = vec![]; let _ = c.read_to_end(&mut o); String::from_utf8_lossy(&o).into_owned() };
        let get = |p: &str| go(format!("GET {p} HTTP/1.1\r\nHost: a.vn\r\n\r\n"));
        for p in ["/", "/ma-thu", "/ma-thx/", "/ma-thu/9.ttf", "/ma-thu/../cli.rs", "/ma-thu/ws"] { assert!(get(p).starts_with("HTTP/1.1 404"), "{p}") }
        let home = get("/ma-thu/");
        assert!(home.starts_with("HTTP/1.1 200") && home.contains("frame-ancestors 'none'") && get("/ma-thu/page.wasm").contains("application/wasm"));
        let post = |p: &str, from: &str, b: &str| go(format!("POST /ma-thu/{p} HTTP/1.1\r\nHost: a.vn\r\nOrigin: {from}\r\nContent-Length: {}\r\n\r\n{b}", b.len()));
        assert!(post("markdown", "https://a.vn", "<b>x</b>").ends_with("\r\n\r\n**x**") && post("markdown", "https://b.vn", "x").starts_with("HTTP/1.1 404"));
        assert!(post("file?name=a.exe", "https://a.vn", "MZ").contains("BAD_ATTACH"));
        assert!(go("POST /ma-thu/file?name=a.png HTTP/1.1\r\nHost: a.vn\r\nOrigin: https://a.vn\r\nContent-Length: 99999999\r\n\r\n".into()).contains("BIG_ATTACH"));
        // Bài lạ, việc lạ: không việc nào tới được phần xử lý.
        let (d, tx) = (Mutex::default(), channel().0);
        for s in ["", "[]", r#"{"do":"halt","id":"../x"}"#, r#"{"do":"key","id":"a"}"#] { assert!(order(s, &tx, &d).is_err(), "{s}") }
        assert!(rx.try_recv().is_err());
    }
    /// Mở trang web thật với Lean thật và AI giả để thử bằng trình duyệt, không cần cửa sổ app: `GALOA_DATA=<thư mục tạm> GALOA_WEB=<số giây> cargo test stays_open -- --ignored --nocapture`
    #[test] #[ignore] fn stays_open() {
        use crate::engine::fakes::{fake, last, EVEN, GOAL, TOLD};
        assert!(std::env::var_os("GALOA_DATA").is_some(), "đặt GALOA_DATA vào thư mục tạm để không đụng dữ liệu thật");
        let at = fake(|v| {
            let (sys, (q, n)) = (v.s("instructions"), last(v));
            std::thread::sleep(Duration::from_secs(1));
            if sys.contains("You translate mathematics") { return format!("<lean>\nimport Mathlib\n{EVEN} := by sorry\n</lean>") }
            if sys.contains("strict, fast examiner") { return "{\"says\": \"đúng\", \"ok\": true, \"issues\": []}".into() }
            if sys.contains("You solve mathematics") { return format!("{TOLD}<lean>\n{GOAL} := by\n  obtain ⟨k, rfl⟩ := ha\n  obtain ⟨l, rfl⟩ := hb\n  exact ⟨k + l, by omega⟩\n</lean>") }
            if q.contains("số tự nhiên") || n > 0 { "Rõ rồi.\n@solve\nChứng minh tổng hai số chẵn là số chẵn.\n@end".into() } else { "Trên tập số nào?".into() }
        });
        let row = || crate::obj! { "cli" => "codex", "model" => "gia", "base" => &at, "key" => store::Secret::new("khoa-thu".into()).lock().unwrap() };
        store::save("ai.json", &crate::obj! { "agents" => vec![row(), row()] }).unwrap();
        let (tx, rx) = join(crate::engine::start(|| ()), || ());
        for c in [Cmd::Load, Cmd::Web(true)] { tx.send(c).unwrap() }
        let end = Instant::now() + Duration::from_secs(std::env::var("GALOA_WEB").ok().and_then(|n| n.parse().ok()).unwrap_or(5));
        let mut found = false;
        while let Some(t) = end.checked_duration_since(Instant::now()) { match rx.recv_timeout(t) { Ok(Event::Web(on, l)) => { println!("trang web {on}: {l}"); found |= on } Ok(Event::Failed(e)) => println!("lỗi: {e}"), _ => {} } }
        let _ = tx.send(Cmd::Web(false));
        assert!(found);
    }
}
