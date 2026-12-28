//! Nhật ký của cả app: gọi AI, Lean, từng bước của mỗi bài, lỗi. Mỗi việc một dòng, ghi vào `log.txt` và báo ngay cho giao diện.
use super::{project::cut, store, Event};
use std::{fs, io::Write, sync::{mpsc::Sender, Mutex}, time::{Instant, SystemTime, UNIX_EPOCH}};

const FULL: u64 = 600_000;
/// Số dòng giao diện giữ lại.
pub const KEEP: usize = 500;
/// Giây tính từ 1970 theo giờ máy, ai làm, và làm gì.
#[derive(Clone, Debug, PartialEq)] pub struct Row { pub at: u64, pub who: String, pub text: String }
impl Row { pub fn clock(&self) -> String { let s = self.at % 86_400; format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } }
static EAR: Mutex<Option<(Sender<Event>, fn())>> = Mutex::new(None);

pub fn listen(out: Sender<Event>, wake: fn()) { *EAR.lock().unwrap_or_else(|e| e.into_inner()) = Some((out, wake)) }
pub fn add(who: &str, text: &str) {
    if cfg!(test) { return }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let r = Row { at: now.saturating_add_signed(crate::os::zone()), who: line(who, 80), text: line(&hide(text), 600) };
    let ear = EAR.lock().unwrap_or_else(|e| e.into_inner());
    let p = store::dir().join("log.txt");
    // Dài quá thì giữ nửa sau.
    if fs::metadata(&p).is_ok_and(|m| m.len() > FULL) { let s = fs::read_to_string(&p).unwrap_or_default(); let n = s.lines().count(); let _ = store::put(&p, (s.lines().skip(n / 2).collect::<Vec<_>>().join("\n") + "\n").as_bytes()); }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) { let _ = f.write_all(format!("{}\t{}\t{}\n", r.at, r.who, r.text).as_bytes()); }
    if let Some((out, wake)) = &*ear { let _ = out.send(Event::Log(vec![r])); wake() }
}
/// Một việc đã làm mất bao lâu.
pub fn time(who: &str, from: Instant, text: &str) { add(who, &format!("{:.1} s · {text}", from.elapsed().as_secs_f32())) }
/// Các dòng gần nhất đã ghi.
pub fn past() -> Vec<Row> { let s = fs::read_to_string(store::dir().join("log.txt")).unwrap_or_default(); let n = s.lines().count(); s.lines().skip(n.saturating_sub(KEEP)).filter_map(row).collect() }
fn row(l: &str) -> Option<Row> { let mut p = l.splitn(3, '\t'); Some(Row { at: p.next()?.parse().ok()?, who: p.next()?.into(), text: p.next()?.into() }) }
fn line(s: &str, most: usize) -> String { cut(&s.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" / ").replace('\t', " "), most) }
/// Lỗi của CLI có thể nhắc lại khoá; che đi trước khi ghi.
fn hide(s: &str) -> String { s.split_inclusive(|c: char| c.is_whitespace() || "\"',:=()".contains(c)).map(|w| if w.starts_with("sk-") && w.len() > 12 { "sk-…".to_string() + &w[w.trim_end_matches(|c: char| c.is_whitespace() || "\"',:=()".contains(c)).len()..] } else { w.into() }).collect() }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn one_line_and_no_keys() {
        assert_eq!(line("một\n\n hai\tba", 99), "một / hai ba");
        assert_eq!(hide("key: \"sk-abcdefghijkl123\", bad"), "key: \"sk-…\", bad");
        assert_eq!(row("12\tai\t3.0 s · xong"), Some(Row { at: 12, who: "ai".into(), text: "3.0 s · xong".into() }));
        assert!(row("hỏng").is_none());
    }
}
