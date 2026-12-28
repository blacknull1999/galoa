//! Cửa công cụ: máy chủ MCP nhỏ trên chính máy này, để Claude Code và Codex tự gọi Lean, tìm trong Mathlib và nộp bài.
//! Chỉ nghe ở 127.0.0.1, đường dẫn có mã ngẫu nhiên, và chỉ có đúng năm công cụ dưới đây.
use super::json::{parse, V};
use std::{hash::{BuildHasher, Hasher}, io::{Read, Write}, net::{TcpListener, TcpStream}, time::{Duration, Instant}};

/// Tên, việc làm, tên tham số và ý nghĩa của nó.
pub const LIST: [(&str, &str, &str, &str); 5] = [
    ("search", "Look up Mathlib declarations whose name or statement contains all the words.", "words", "words separated by spaces"),
    ("read", "Print the type and definition of a declaration.", "name", "full name of the declaration"),
    ("lean", "Compile Lean 4 code against the file and get errors and goals. Compile early and often.", "code", "Lean 4 code without import lines"),
    ("done", "Submit the final Lean code. The answer is `accepted` or the reason for rejection.", "code", "Lean 4 code without import lines"),
    ("wrong", "Report that the statement is false.", "why", "a genuine counterexample, explained"),
];
pub struct Door { l: TcpListener, path: String }
impl Door {
    pub fn open() -> Result<Door, String> {
        let l = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
        Ok(Door { l, path: format!("/{}", code()) })
    }
    pub fn url(&self) -> String { format!("http://{}{}", self.l.local_addr().map_or(String::new(), |a| a.to_string()), self.path) }
    /// Trả lời mọi yêu cầu đang chờ. `call` nhận tên công cụ và tham số.
    pub fn serve(&self, call: &mut dyn FnMut(&str, &str) -> String) { while let Ok((s, _)) = self.l.accept() { let _ = self.one(s, call); } }
    fn one(&self, mut s: TcpStream, call: &mut dyn FnMut(&str, &str) -> String) -> Option<()> {
        let (head, body) = request(&mut s)?;
        let mut first = head.lines().next()?.split(' ');
        let (way, path) = (first.next()?, first.next()?);
        let (code, o) = if path != self.path { ("404 Not Found", String::new()) }
            else if way != "POST" { ("405 Method Not Allowed", String::new()) }
            else { match parse(&String::from_utf8_lossy(&body)).and_then(|v| reply(&v, call)) { Some(v) => ("200 OK", v.dump()), None => ("202 Accepted", String::new()) } };
        write!(s, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{o}", o.len()).ok()?;
        s.flush().ok()
    }
}
/// Đọc trọn một yêu cầu HTTP: phần đầu và thân.
pub fn request(s: &mut TcpStream) -> Option<(String, Vec<u8>)> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(10))).ok()?;
    let (mut got, mut b, from) = (vec![], [0u8; 16384], Instant::now());
    loop {
        let n = s.read(&mut b).ok().filter(|n| *n > 0)?;
        got.extend_from_slice(&b[..n]);
        if got.len() > 4 << 20 || from.elapsed() > Duration::from_secs(10) { return None }
        let Some(h) = got.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&got[..h]).into_owned();
        let want = head.lines().find_map(|l| l.split_once(':').filter(|x| x.0.eq_ignore_ascii_case("content-length"))?.1.trim().parse::<usize>().ok()).unwrap_or(0);
        if got.len() >= h + 4 + want { break Some((head, got[h + 4..h + 4 + want].to_vec())) }
    }
}
/// Mã ngẫu nhiên: mỗi `RandomState` mới lấy hạt giống ngẫu nhiên của hệ điều hành.
pub fn code() -> String { let r = || std::collections::hash_map::RandomState::new().build_hasher().finish(); format!("{:016x}{:016x}", r(), r()) }
/// Một tin JSON-RPC; tin báo không có `id` thì không trả lời.
fn reply(v: &V, call: &mut dyn FnMut(&str, &str) -> String) -> Option<V> {
    if !v.has("id") { return None }
    let r = match v.s("method") {
        "initialize" => crate::obj! { "protocolVersion" => if v.at("params.protocolVersion").str().is_empty() { "2025-06-18" } else { v.at("params.protocolVersion").str() }, "capabilities" => crate::obj! { "tools" => crate::obj! {} }, "serverInfo" => crate::obj! { "name" => "lean", "version" => env!("CARGO_PKG_VERSION") } },
        "ping" => crate::obj! {},
        "tools/list" => crate::obj! { "tools" => LIST.iter().map(|(n, d, k, m)| { let mut p = crate::obj! {}; p.set(k, crate::obj! { "type" => "string", "description" => *m }); crate::obj! { "name" => *n, "description" => *d, "inputSchema" => crate::obj! { "type" => "object", "properties" => p, "required" => vec![V::from(*k)], "additionalProperties" => false } } }).collect::<Vec<_>>() },
        "tools/call" => {
            let n = v.at("params.name").str();
            let t = match LIST.iter().find(|t| t.0 == n) { Some(t) => call(n, v.at("params.arguments").s(t.2)), None => "no such tool".into() };
            crate::obj! { "content" => vec![crate::obj! { "type" => "text", "text" => t }] }
        }
        _ => return Some(crate::obj! { "jsonrpc" => "2.0", "id" => v.get("id").clone(), "error" => crate::obj! { "code" => -32601, "message" => "unknown method" } }),
    };
    Some(crate::obj! { "jsonrpc" => "2.0", "id" => v.get("id").clone(), "result" => r })
}
#[cfg(test)]
mod tests { use super::*;
    fn post(url: &str, path: &str, body: &str, d: &Door, call: &mut dyn FnMut(&str, &str) -> String) -> String {
        let at = url.trim_start_matches("http://").split('/').next().unwrap();
        let mut s = TcpStream::connect(at).unwrap();
        write!(s, "POST {path} HTTP/1.1\r\nhost: x\r\ncontent-length: {}\r\n\r\n{body}", body.len()).unwrap();
        let from = Instant::now();
        std::thread::scope(|t| { let r = t.spawn(move || { let mut o = String::new(); let _ = s.read_to_string(&mut o); o }); while !r.is_finished() && from.elapsed() < Duration::from_secs(20) { d.serve(call); std::thread::sleep(Duration::from_millis(5)) } r.join().unwrap() })
    }
    #[test] fn answers_tools_only_with_the_code() {
        let d = Door::open().unwrap();
        let (u, mut seen) = (d.url(), vec![]);
        let mut call = |n: &str, a: &str| { seen.push(format!("{n}:{a}")); "được".to_string() };
        assert!(post(&u, "/doan-mo", "{\"id\":1,\"method\":\"tools/list\"}", &d, &mut call).starts_with("HTTP/1.1 404"));
        assert!(post(&u, &d.path.clone(), "{\"id\":1,\"method\":\"tools/list\"}", &d, &mut call).contains("inputSchema"));
        assert!(post(&u, &d.path.clone(), "{\"method\":\"notifications/initialized\"}", &d, &mut call).starts_with("HTTP/1.1 202"));
        assert!(post(&u, &d.path.clone(), "{\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"lean\",\"arguments\":{\"code\":\"theorem a\"}}}", &d, &mut call).contains("được"));
        assert!(post(&u, &d.path.clone(), "{\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"shell\",\"arguments\":{}}}", &d, &mut call).contains("no such tool"));
        assert_eq!(seen, ["lean:theorem a"]);
    }
}
