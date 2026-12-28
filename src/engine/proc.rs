//! Chạy chương trình khác: nhóm tiến trình, tìm lệnh, lấy kết quả có giới hạn.
use crate::os::{self, Job};
#[allow(unused_imports)] pub use crate::os::quiet;
use std::{io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};

/// Tìm chương trình trong PATH rồi ở những nơi hay cài công cụ.
pub fn which(name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    let names = |d: PathBuf| -> Vec<PathBuf> { if p.extension().is_some() { vec![d.join(p)] } else { os::NAMES.iter().map(|e| d.join(format!("{name}{e}"))).collect() } };
    if p.is_absolute() { return names(PathBuf::new()).into_iter().find(|f| f.is_file()) }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).filter(|d| d.is_absolute()).chain(os::tool_dirs()).flat_map(names).find(|f| f.is_file())
}

/// Chạy lệnh, đưa `input` vào rồi lấy đủ đầu ra chuẩn và lỗi riêng nhau; dùng cho lệnh trả lời dài.
pub fn ask(mut c: Command, input: &str, limit: Duration, stop: &dyn Fn() -> bool) -> Result<(i32, String, String), String> {
    const MOST: u64 = 32 << 20;
    let job = Job::new();
    os::group(&mut c);
    let mut ch = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    job.add(&ch);
    let (mut i, text) = (ch.stdin.take().unwrap(), input.to_string());
    std::thread::spawn(move || { let _ = std::io::Write::write_all(&mut i, text.as_bytes()); });
    let read = |r: Box<dyn Read + Send>| std::thread::spawn(move || { let mut b = vec![]; let _ = r.take(MOST).read_to_end(&mut b); b });
    let (o, e) = (read(Box::new(ch.stdout.take().unwrap())), read(Box::new(ch.stderr.take().unwrap())));
    let start = Instant::now();
    let (code, why) = loop {
        if let Ok(Some(s)) = ch.try_wait() { break (s.code().unwrap_or(-1), "") }
        if stop() { break (-1, "STOPPED") }
        if start.elapsed() > limit { break (-1, "TIMEOUT") }
        std::thread::sleep(Duration::from_millis(15));
    };
    job.kill();
    let _ = ch.wait();
    let (o, e) = (console_text(&o.join().unwrap_or_default()), console_text(&e.join().unwrap_or_default()));
    if why.is_empty() { Ok((code, o, e)) } else { Err(why.into()) }
}
/// Chương trình chạy lâu, hỏi và đáp từng dòng. Bỏ đi thì nó cũng tắt.
pub struct Talk { /** Dòng lỗi cuối cùng nó in ra. */ pub why: std::sync::Arc<std::sync::Mutex<String>>, job: Job, child: std::process::Child, to: Option<std::process::ChildStdin>, from: std::sync::mpsc::Receiver<String> }
impl Talk {
    pub fn new(mut c: Command) -> Result<Talk, String> {
        let job = Job::new();
        os::group(&mut c);
        let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        job.add(&child);
        let (to, r, (tx, from)) = (child.stdin.take(), child.stdout.take().unwrap(), std::sync::mpsc::channel());
        std::thread::spawn(move || for l in std::io::BufRead::lines(std::io::BufReader::new(r)) { let Ok(l) = l else { break }; if tx.send(l).is_err() { break } });
        let why = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let (e, w) = (child.stderr.take().unwrap(), why.clone());
        std::thread::spawn(move || for l in std::io::BufRead::split(std::io::BufReader::new(e), b'\n') { let Ok(l) = l else { break }; let l = console_text(&l); if !l.trim().is_empty() { *w.lock().unwrap_or_else(|e| e.into_inner()) = l.trim().chars().take(300).collect() } });
        Ok(Talk { why, job, child, to, from })
    }
    pub fn say(&mut self, line: &str) -> Result<(), String> { use std::io::Write; let Some(to) = &mut self.to else { return Err("closed".into()) }; writeln!(to, "{line}").and_then(|_| to.flush()).map_err(|e| e.to_string()) }
    /// Hết lời: chương trình chỉ đọc một lần thì bắt đầu làm từ đây.
    pub fn shut(&mut self) { self.to = None }
    /// Dòng kế tiếp; None nếu chưa có gì trong `wait`, Err nếu chương trình đã tắt.
    pub fn hear(&self, wait: Duration) -> Result<Option<String>, ()> { use std::sync::mpsc::RecvTimeoutError::*; match self.from.recv_timeout(wait) { Ok(l) => Ok(Some(l)), Err(Timeout) => Ok(None), Err(Disconnected) => Err(()) } }
}
impl Drop for Talk { fn drop(&mut self) { self.job.kill(); let _ = self.child.wait(); } }
fn console_text(b: &[u8]) -> String { std::str::from_utf8(b).map_or_else(|_| os::console_text(b), Into::into) }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn runs_and_stops() {
        let (sh, args, say, end, long) = if cfg!(windows) { ("cmd", vec!["/d", "/c"], "echo xin& exit 3", "xin\r\n", "ping -n 30 127.0.0.1") } else { ("sh", vec!["-c"], "echo xin; exit 3", "xin\n", "sleep 30 & sleep 30") };
        let cmd = |a: &str| { let mut c = quiet(&which(sh).unwrap()); c.args(&args).arg(a); c };
        assert_eq!(ask(cmd(say), "", Duration::from_secs(9), &|| false).unwrap(), (3, end.into(), String::new()));
        let t = Instant::now();
        assert!(ask(cmd(long), "", Duration::from_millis(300), &|| false).is_err() && t.elapsed().as_secs() < 5);
    }
}
