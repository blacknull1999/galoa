//! Phần giống nhau giữa macOS và Linux.
pub mod edit;
pub mod install;
mod net;
pub mod stage;
pub use {edit::Edit, stage::copy, install::{handle, open_pack, remove}, net::Http};
use std::{ffi::{c_int, c_void}, fs, io::{self, Write}, os::{fd::AsRawFd, unix::{fs::OpenOptionsExt, process::CommandExt}}, path::{Path, PathBuf}, process::{Child, Command}, sync::atomic::{AtomicI32, Ordering::SeqCst}};

extern "C" {
    fn mmap(a: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn kill(pid: i32, sig: c_int) -> c_int;
    fn flock(fd: c_int, op: c_int) -> c_int;
    fn signal(sig: c_int, f: usize) -> usize;
    fn pipe(p: *mut c_int) -> c_int;
    fn write(fd: c_int, b: *const c_void, n: usize) -> isize;
    fn read(fd: c_int, b: *mut c_void, n: usize) -> isize;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
}
pub const SETUP: &str = "goi-moi";
pub fn home() -> PathBuf { PathBuf::from(std::env::var_os("HOME").unwrap_or_default()) }
/// Tệp chỉ chủ máy đọc được.
pub fn write_mode(p: &Path, b: &[u8], mode: u32) -> io::Result<()> { let _ = fs::remove_file(p); fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(p)?.write_all(b) }
pub fn write_private(p: &Path, b: &[u8]) -> io::Result<()> { write_mode(p, b, 0o600) }
/// Ánh xạ cả tệp vào bộ nhớ tới khi thoát: máy chỉ nạp phần được đọc tới và dùng chung với app khác.
pub fn map_file(p: &Path) -> Option<&'static [u8]> {
    let f = fs::File::open(p).ok()?;
    let n = f.metadata().ok().filter(|m| m.is_file())?.len() as usize;
    unsafe { let v = mmap(std::ptr::null_mut(), n, 1, 2, f.as_raw_fd(), 0); (n > 0 && v as isize != -1).then(|| std::slice::from_raw_parts(v as *const u8, n)) }
}

/// Nhóm tiến trình: đóng nhóm là cả cây tiến trình con tắt theo. Lệnh phải qua `group` trước khi chạy.
pub struct Job(AtomicI32);
impl Job {
    pub fn new() -> Job { Job(AtomicI32::new(0)) }
    pub fn add(&self, c: &Child) { self.0.store(c.id() as i32, SeqCst) }
    pub fn kill(&self) { let p = self.0.swap(0, SeqCst); if p > 0 { unsafe { kill(-p, 9) }; } }
}
impl Drop for Job { fn drop(&mut self) { self.kill() } }
pub fn quiet(exe: &Path) -> Command { Command::new(exe) }
/// Lệnh mở tệp zip: `tar` của macOS đọc được zip, của Linux thì không.
pub fn unzip(zip: &Path, to: &Path) -> Command { if cfg!(target_os = "linux") { let mut c = Command::new("unzip"); c.arg("-q").arg(zip).arg("-d").arg(to); c } else { let mut c = Command::new("/usr/bin/tar"); c.arg("-xf").arg(zip).arg("-C").arg(to); c } }
pub fn group(c: &mut Command) { c.process_group(0); }
pub const NAMES: &[&str] = &[""];
/// App mở từ màn hình chính không có PATH của cửa sổ lệnh, nên phải tự tìm thêm.
pub fn tool_dirs() -> Vec<PathBuf> { [".local/bin", ".bun/bin", ".npm-global/bin", ".cargo/bin", ".volta/bin"].iter().map(|d| home().join(d)).chain(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from)).collect() }
pub fn console_text(b: &[u8]) -> String { String::from_utf8_lossy(b).into_owned() }

/// Ống báo tin về luồng giao diện: 1 có kết quả mới, 2 tắt app, 3 đưa cửa sổ lên trước. Ghi vào ống an toàn cả từ luồng khác lẫn từ tín hiệu của hệ điều hành.
static PIPE: [AtomicI32; 2] = [AtomicI32::new(-1), AtomicI32::new(-1)];
pub const WAKE: u8 = 1;
pub const QUIT: u8 = 2;
pub const FRONT: u8 = 3;
fn tell(v: u8) { let fd = PIPE[1].load(SeqCst); if fd >= 0 { unsafe { write(fd, &v as *const u8 as _, 1) }; } }
/// Luồng khác báo có tin mới.
pub fn wake() { tell(WAKE) }
extern "C" fn on_signal(s: c_int) { tell(if s == 15 || s == 2 { QUIT } else { FRONT }) }
const FRONT_SIGNAL: c_int = if cfg!(target_os = "linux") { 10 } else { 30 };
/// Mở ống và nhận tín hiệu tắt app. Trả về đầu đọc.
pub fn listen() -> i32 { unsafe {
    let mut p = [0; 2];
    pipe(p.as_mut_ptr());
    for fd in p { fcntl(fd, 2, 1); } // chương trình con không giữ ống
    let full: c_int = if cfg!(target_os = "linux") { 0x800 } else { 4 };
    fcntl(p[1], 4, full); // ống đầy thì bỏ qua, không treo
    PIPE[1].store(p[1], SeqCst);
    PIPE[0].store(p[0], SeqCst);
    for s in [2, 15, FRONT_SIGNAL] { signal(s, on_signal as *const () as usize); }
    p[0]
} }
/// Chờ rồi lấy tin trong ống.
pub fn heard(fd: i32) -> Vec<u8> { let mut b = [0; 256]; let n = unsafe { read(fd, b.as_mut_ptr() as _, 256) }; b[..n.max(0) as usize].to_vec() }

/// Hộp chọn tệp của máy: macOS có sẵn trong `osascript`, Linux dùng `zenity`. Bấm huỷ thì trả về rỗng.
pub fn pick(exts: &[&str]) -> Result<Vec<String>, String> {
    let mut c = if cfg!(target_os = "linux") {
        let mut c = Command::new("zenity");
        c.args(["--file-selection", "--multiple", "--separator=\n"]).arg(format!("--file-filter={}", exts.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(" ")));
        c
    } else {
        let mut c = Command::new("/usr/bin/osascript");
        for l in [&*format!("set l to choose file of type {{{}}} with multiple selections allowed", exts.iter().map(|e| format!("\"{e}\"")).collect::<Vec<_>>().join(", ")), "set o to \"\"", "repeat with f in l", "set o to o & POSIX path of f & linefeed", "end repeat", "return o"] { c.args(["-e", l]); }
        c
    };
    let o = c.output().map_err(|_| "NO_PICK")?;
    Ok(String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.is_empty()).map(Into::into).collect())
}
/// Hộp chọn chỗ lưu, gợi ý sẵn tên `name`. Bấm huỷ thì None.
pub fn save(name: &str) -> Result<Option<PathBuf>, String> {
    let mut c = if cfg!(target_os = "linux") { let mut c = Command::new("zenity"); c.args(["--file-selection", "--save", "--confirm-overwrite"]).arg(format!("--filename={name}")); c }
        else { let mut c = Command::new("/usr/bin/osascript"); c.args(["-e", "on run a", "-e", "return POSIX path of (choose file name default name (item 1 of a))", "-e", "end run", name]); c };
    let o = c.output().map_err(|_| "NO_PICK")?;
    let s = String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string();
    Ok((!s.is_empty()).then(|| PathBuf::from(s)))
}
/// Chưa làm micro cho macOS và Linux: báo không mở được thay vì giả vờ chạy.
pub struct Mic;
impl Mic { pub fn open() -> Option<Mic> { None } pub fn read(&mut self, _: bool) -> Vec<f32> { vec![] } }
/// Loa cũng chưa làm, nên live chat báo lỗi rõ ràng.
pub struct Speaker;
impl Speaker { pub fn open(_: u32) -> Option<Speaker> { None } pub fn play(&mut self, _: &[f32]) -> bool { false } pub fn busy(&mut self) -> bool { false } pub fn done(&mut self) -> usize { 0 } pub fn reset(&mut self) {} pub fn stop(&mut self) {} pub fn pause(&self, _: bool) {} }
pub struct Echo;
impl Echo { pub fn start() -> Option<std::sync::mpsc::Receiver<Vec<f32>>> { None } }
fn terminal(line: &str) -> Command {
    if cfg!(target_os = "linux") { let mut c = Command::new("x-terminal-emulator"); c.args(["-e", "sh", "-c", line]); return c }
    let mut c = Command::new("/usr/bin/osascript");
    c.args(["-e", &format!("tell application \"Terminal\" to do script \"{}\"", line.replace('\\', "\\\\").replace('"', "\\\"")), "-e", "tell application \"Terminal\" to activate"]);
    c
}
/// Chạy lệnh trong một cửa sổ lệnh hiện ra cho người dùng tự thao tác.
pub fn shown(exe: &Path, args: &[&str]) -> Command { terminal(&format!("'{}' {}", exe.display().to_string().replace('\'', "'\\''"), args.join(" "))) }
/// Cách cài chính thức của từng hãng.
pub fn get_cli(name: &str) -> Command { terminal(if name == "codex" { "npm install -g @openai/codex" } else if name == "hermes" { "echo Hermes: https://github.com/theblacknull/app-skill/tree/main/app-mau/galoa-bubble; read x" } else { "curl -fsSL https://claude.ai/install.sh | bash" }) }
/// Giờ máy lệch bao nhiêu giây so với giờ quốc tế.
pub fn zone() -> i64 {
    #[repr(C)] struct Tm { parts: [c_int; 9], off: std::ffi::c_long, name: *const std::ffi::c_char }
    extern "C" { fn time(t: *mut i64) -> i64; fn localtime_r(t: *const i64, o: *mut Tm) -> *mut Tm; }
    let mut o = Tm { parts: [0; 9], off: 0, name: std::ptr::null() };
    unsafe { let t = time(std::ptr::null_mut()); if localtime_r(&t, &mut o).is_null() { 0 } else { o.off as i64 } }
}
/// Ở đây chương trình nào cũng đã nối sẵn với cửa sổ lệnh.
pub fn console() {}
