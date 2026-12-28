//! Phần trình duyệt: cùng bộ tên với các hệ khác để `ui` chạy nguyên trong WebAssembly. Trình duyệt chỉ vẽ và nhận chuột phím;
//! mọi việc khác gửi về máy chủ trong app (`src/web.rs`), nên những hàm của phần xử lý ở đây đều trả lỗi.
#![allow(dead_code)]
mod page;
pub use page::{copy, system, wake, Edit};
use std::{cell::RefCell, io, path::{Path, PathBuf}, process::{Child, Command}, time::Duration};

/// Đang chạy trong trình duyệt: bỏ phần chỉ chủ máy mới dùng (agent, cài, gỡ, micro, nút cửa sổ).
pub const WEB: bool = true;
pub const PACK: &str = "";
pub const SETUP: &str = "";
pub const NAMES: &[&str] = &[];
/// Đồng hồ của trang; đồng hồ của thư viện chuẩn không chạy ở đây.
#[derive(Clone, Copy, PartialEq, PartialOrd)] pub struct Instant(f64);
impl Instant { pub fn now() -> Instant { Instant(page::clock()) } pub fn elapsed(&self) -> Duration { Instant::now() - *self } }
impl std::ops::Sub for Instant { type Output = Duration; fn sub(self, o: Instant) -> Duration { Duration::from_secs_f64((self.0 - o.0).max(0.0) / 1000.0) } }

thread_local! { static FONTS: RefCell<Vec<&'static [u8]>> = const { RefCell::new(vec![]) }; }
/// Phông mã nguồn mở do máy chủ gửi, theo thứ tự: thường, đậm, có chân, chân nghiêng, đều bề rộng.
pub fn add_font(b: Vec<u8>) { FONTS.with(|f| f.borrow_mut().push(b.leak())) }
pub fn font_files(face: usize, i: usize) -> Vec<PathBuf> { match i { 0 => vec![[0, 1, 2, 3, 4, 2, 1, 3, 2][face].to_string().into()], 1 => vec!["0".into()], _ => vec![] } }
pub fn map_file(p: &Path) -> Option<&'static [u8]> { let i: usize = p.to_str()?.parse().ok()?; FONTS.with(|f| f.borrow().get(i).copied()) }

pub fn data_dir() -> PathBuf { PathBuf::new() }
pub fn write_private(_: &Path, _: &[u8]) -> io::Result<()> { Err(io::ErrorKind::Unsupported.into()) }
pub fn crypt(_: &mut [u8], _: bool) -> Option<Vec<u8>> { None }
pub fn zone() -> i64 { 0 }
pub fn remove() {}
pub fn open_pack(_: &Path) -> bool { false }
pub struct Job;
impl Job { pub fn new() -> Job { Job } pub fn add(&self, _: &Child) {} pub fn kill(&self) {} }
pub fn quiet(exe: &Path) -> Command { Command::new(exe) }
pub fn unzip(_: &Path, _: &Path) -> Command { Command::new("") }
pub fn group(_: &mut Command) {}
pub fn tool_dirs() -> Vec<PathBuf> { vec![] }
pub fn console_text(b: &[u8]) -> String { String::from_utf8_lossy(b).into_owned() }
pub fn pick(_: &[&str]) -> Result<Vec<String>, String> { Err("NO_PICK".into()) }
pub fn save(_: &str) -> Result<Option<PathBuf>, String> { Err("NO_SAVE".into()) }
pub fn shown(_: &Path, _: &[&str]) -> Command { Command::new("") }
pub fn get_cli(_: &str) -> Command { Command::new("") }
pub struct Mic;
impl Mic { pub fn open() -> Option<Mic> { None } pub fn read(&mut self, _: bool) -> Vec<f32> { vec![] } }
pub struct Speaker;
impl Speaker { pub fn open(_: u32) -> Option<Speaker> { None } pub fn play(&mut self, _: &[f32]) -> bool { false } pub fn busy(&mut self) -> bool { false } pub fn done(&mut self) -> usize { 0 } pub fn reset(&mut self) {} pub fn stop(&mut self) {} pub fn pause(&self, _: bool) {} }
pub struct Echo;
impl Echo { pub fn start() -> Option<std::sync::mpsc::Receiver<Vec<f32>>> { None } }
pub struct Http { pub status: u32 }
impl Http {
    pub fn open(_: &str, _: &crate::engine::net::Url, _: &[(&str, String)], _: &[u8], _: i32) -> Result<Http, String> { Err("NET".into()) }
    pub fn header(&self, _: &str) -> String { String::new() }
    pub fn read(&mut self, _: &mut [u8]) -> Result<usize, String> { Err("NET".into()) }
}
