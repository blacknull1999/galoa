//! Tải Lean 4 và Mathlib về máy khi người dùng bật. Mất mạng thì lần sau tải tiếp; đúng mã SHA-256 mới mở.
use super::{ai::Stop, hash::Sha, lean, net, proc};
use std::{fs, io::{Read, Write}, path::Path, process::Stdio};

pub const VERSION: &str = "4.35.0";
/// Dung lượng ghi trên nút bật: tải về, và chỗ chiếm sau khi mở ra.
pub const SIZE: &str = "10 GB";
const PACKS: [(&str, &str, u64, &str); 5] = [
    ("windows", "x86_64", 902262322, "5fc033e93e1a7bc59c5ebf311103d2c9cd18d4b3eddda4ffa3414e8adb0ef79e"),
    ("darwin", "x86_64", 897507697, "67002270b63c6cb12d6024fd00a38aa1e5fc9dc9b6c91cd3bd6f5aa34ed333ef"),
    ("darwin_aarch64", "aarch64", 884857559, "55132a570e3dfc6203626944b262793c0f0f6a8230c0d09344a06ac992fac4a9"),
    ("linux", "x86_64", 925899528, "c8531faaa4a93d5a4dae0c742cbc1bd42a2993594d02f93a9d629ebf299fb2c8"),
    ("linux_aarch64", "aarch64", 928084075, "ffdfdbe00c975e3f31880fcb636135f6bec806d569583dcb280f5a68b6873e05"),
];
fn pack() -> Option<(String, u64, &'static str)> {
    let os = match std::env::consts::OS { "macos" => "darwin", o => o };
    PACKS.iter().find(|p| p.0.starts_with(os) && p.1 == std::env::consts::ARCH).map(|p| (format!("lean-{VERSION}-{}", p.0), p.2, p.3))
}
/// Làm nốt những phần còn thiếu. `tell` nhận phần trăm của cả việc.
pub fn install(stop: &Stop, tell: &dyn Fn(u32)) -> Result<(), String> {
    let home = lean::home();
    fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    if !home.join("lean").is_dir() {
        let (name, size, sha) = pack().ok_or("NO_PACK")?;
        let zip = home.join("lean.zip");
        fetch(&format!("https://github.com/leanprover/lean4/releases/download/v{VERSION}/{name}.zip"), &zip, size, sha, stop, &|n| tell((n * 35 / size) as u32))?;
        let out = home.join("open");
        let _ = fs::remove_dir_all(&out);
        fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        run(crate::os::unzip(&zip, &out), stop, &|_| {})?;
        fs::rename(out.join(&name), home.join("lean")).map_err(|e| e.to_string())?;
        let _ = fs::remove_dir_all(&out);
        let _ = fs::remove_file(&zip);
    }
    tell(40);
    if lean::has_mathlib() { return Ok(()) }
    let m = home.join("mathlib");
    let git = proc::which("git").ok_or("NO_GIT")?;
    if !m.join("lakefile.lean").is_file() && !m.join("lakefile.toml").is_file() {
        let _ = fs::remove_dir_all(&m);
        let mut c = proc::quiet(&git);
        c.args(["clone", "-q", "--depth", "1", "-b", &format!("v{VERSION}"), "https://github.com/leanprover-community/mathlib4"]).arg(&m);
        run(c, stop, &|_| {})?;
    }
    tell(45);
    // Gọi `lake` bằng đường dẫn đầy đủ: để thư mục của Lean lên đầu PATH thì git nạp nhầm thư viện của nó.
    let mut c = proc::quiet(&lean::exe("lake").ok_or("PART")?);
    c.args(["exe", "cache", "get"]).current_dir(&m).env("MATHLIB_CACHE_DIR", home.join("cache"));
    run(c, stop, &|s| if let Some(n) = s.rsplit("= ").next().and_then(|x| x.split('%').next()?.trim().parse::<u32>().ok()) { tell(45 + n.min(100) * 54 / 100) })?;
    let _ = fs::remove_dir_all(home.join("cache"));
    if !lean::has_mathlib() { return Err("PART".into()) }
    lean::warm(&|| stop.on())
}
fn run(mut c: std::process::Command, stop: &Stop, say: &dyn Fn(&str)) -> Result<(), String> {
    let job = crate::os::Job::new();
    crate::os::group(&mut c);
    let mut ch = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    job.add(&ch);
    let (tx, rx) = std::sync::mpsc::channel();
    for mut r in [Box::new(ch.stdout.take().unwrap()) as Box<dyn Read + Send>, Box::new(ch.stderr.take().unwrap())] { let tx = tx.clone(); std::thread::spawn(move || { let mut b = [0; 4096]; while let Ok(n) = r.read(&mut b) { if n == 0 || tx.send(String::from_utf8_lossy(&b[..n]).into_owned()).is_err() { break } } }); }
    drop(tx);
    let mut tail = String::new();
    loop {
        match rx.recv_timeout(std::time::Duration::from_millis(200)) { Ok(s) => { say(&s); tail += &s; if tail.len() > 4000 { let mut n = tail.len() - 1500; while !tail.is_char_boundary(n) { n += 1 } tail.drain(..n); } } Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break, _ => {} }
        if stop.on() { job.kill(); let _ = ch.wait(); return Err("STOPPED".into()) }
    }
    if ch.wait().is_ok_and(|s| s.success()) { Ok(()) } else { Err(tail.trim().lines().rev().take(3).collect::<Vec<_>>().join(" ")) }
}
/// Tải có nối tiếp, chỉ qua https từ GitHub, hoặc từ Hugging Face cho mô hình giọng nói; mã SHA-256 mới quyết định có dùng không.
pub fn fetch(url: &str, to: &Path, size: u64, sha: &str, stop: &Stop, tell: &dyn Fn(u64)) -> Result<(), String> {
    let part = to.with_extension("part");
    let hash = |p: &Path| -> Option<String> { let (mut f, mut s, mut b) = (fs::File::open(p).ok()?, Sha::new(), vec![0; 1 << 20]); loop { let n = f.read(&mut b).ok()?; if n == 0 { break } s.add(&b[..n]) } Some(s.end().iter().map(|x| format!("{x:02x}")).collect()) };
    let mut left = 20;
    while fs::metadata(&part).map_or(0, |m| m.len()) < size {
        let r = piece(url, &part, stop, tell);
        if stop.on() { return Err("STOPPED".into()) }
        if let Err(e) = r { left -= 1; if left == 0 { return Err(e) } stop.nap(3000) }
    }
    if hash(&part).as_deref() != Some(sha) { let _ = fs::remove_file(&part); return Err("BAD_FILE".into()) }
    fs::rename(&part, to).map_err(|e| e.to_string())
}
fn piece(url: &str, part: &Path, stop: &Stop, tell: &dyn Fn(u64)) -> Result<(), String> {
    let mut at = fs::metadata(part).map_or(0, |m| m.len());
    let mut u = url.to_string();
    for _ in 0..5 {
        let hub = net::url(&u).is_some_and(|u| u.https && u.port == 443 && (u.host == "huggingface.co" || u.host.ends_with(".huggingface.co") || u.host.ends_with(".hf.co")));
        if !hub && !super::update::trusted(&u) { return Err("BAD_URL".into()) }
        let mut r = net::send("GET", &u, &[("Range", format!("bytes={at}-"))], &[], 60_000)?;
        match r.status {
            200 | 206 => {
                if r.status == 200 { at = 0 }
                let mut f = fs::OpenOptions::new().create(true).write(true).append(r.status == 206).truncate(r.status == 200).open(part).map_err(|e| e.to_string())?;
                while let Some(b) = r.chunk()? { f.write_all(&b).map_err(|e| e.to_string())?; at += b.len() as u64; tell(at); if stop.on() { break } }
                return Ok(());
            }
            301 | 302 | 303 | 307 | 308 => u = r.header("Location"),
            s => return Err(format!("NET|{s}")),
        }
    }
    Err("NET".into())
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn has_a_pack_for_this_machine() { assert!(pack().is_some_and(|p| p.2.len() == 64 && p.1 > 1 << 29)) }
    /// Tải thật một tệp nhỏ, dừng giữa chừng rồi tải tiếp: `cargo test resumes -- --ignored`
    #[test] #[ignore] fn resumes() {
        let d = std::env::temp_dir().join(format!("{}-tai-{}", crate::ID, std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let p = d.join("x.part");
        let u = "https://github.com/leanprover/elan/releases/download/v4.1.2/elan-x86_64-pc-windows-msvc.zip";
        piece(u, &p, &Stop::default(), &|_| {}).unwrap();
        let whole = fs::read(&p).unwrap();
        fs::write(&p, &whole[..whole.len() / 2]).unwrap();
        piece(u, &p, &Stop::default(), &|_| {}).unwrap();
        assert!(fs::read(&p).unwrap() == whole && whole.len() > 100_000);
        fs::remove_dir_all(d).unwrap();
    }
}
