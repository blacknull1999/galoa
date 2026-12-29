mod api;
mod audio;
mod echo;
mod install;
mod net;
mod window;
use api::*;
pub use {audio::{Mic, Speaker}, echo::Echo, install::{handle, open_pack, remove}, net::Http, window::{copy, run, system, wake, Edit}};
use std::{fs, io, os::windows::{io::AsRawHandle, process::CommandExt}, path::{Path, PathBuf}, process::{Child, Command}, ptr::{null, null_mut}};

pub const PACK: &str = "-Setup.exe";
pub const SETUP: &str = "Setup.exe";

pub fn data_dir() -> PathBuf {
    static D: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        if let Some(d) = std::env::var_os("GALOA_DATA") { return d.into() }
        let (new, old) = (std::env::home_dir().unwrap_or_default().join(".galoa-app").join("data"), PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(crate::ID));
        if new.exists() || !old.exists() { return new }
        let t = old.join(format!("test-{}", std::process::id()));
        let boxed = fs::write(&t, "").and_then(|_| t.canonicalize()).map_or(true, |p| p.to_string_lossy().to_lowercase().contains("\\packages\\"));
        let _ = fs::remove_file(&t);
        if !boxed && new.parent().is_some_and(|p| fs::create_dir_all(p).is_ok()) && fs::rename(&old, &new).is_ok() { new } else { old }
    }).clone()
}
pub fn write_private(p: &Path, b: &[u8]) -> io::Result<()> { fs::write(p, b) }
pub fn map_file(p: &Path) -> Option<&'static [u8]> {
    let f = fs::File::open(p).ok()?;
    let n = f.metadata().ok()?.len() as usize;
    unsafe {
        let m = CreateFileMappingW(f.as_raw_handle() as H, null_mut(), 2, 0, 0, null());
        if m.is_null() { return None }
        let v = MapViewOfFile(m, 4, 0, 0, 0) as *const u8;
        CloseHandle(m);
        (!v.is_null()).then(|| std::slice::from_raw_parts(v, n))
    }
}
pub fn font_files(face: usize, i: usize) -> Vec<PathBuf> {
    let n = [["segoeui.ttf", "msyh.ttc", "seguisym.ttf", "seguiemj.ttf"], ["seguisb.ttf", "msyhbd.ttc", "seguisym.ttf", "seguiemj.ttf"], ["pala.ttf", "cambria.ttc", "msyh.ttc", "seguisym.ttf"], ["palai.ttf", "cambriai.ttf", "msyh.ttc", "seguisym.ttf"], ["consola.ttf", "cambria.ttc", "msyh.ttc", "seguisym.ttf"], ["times.ttf", "cambria.ttc", "msyh.ttc", "seguisym.ttf"], ["timesbd.ttf", "cambriab.ttf", "msyhbd.ttc", "seguisym.ttf"], ["timesi.ttf", "cambriai.ttf", "msyh.ttc", "seguisym.ttf"], ["cambria.ttc", "times.ttf", "seguisym.ttf", "msyh.ttc"]][face][i];
    vec![PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("Fonts").join(n)]
}
pub fn crypt(d: &mut [u8], open: bool) -> Option<Vec<u8>> {
    unsafe {
        let (i, mut o, z) = (BLOB { len: d.len() as u32, p: d.as_mut_ptr() }, BLOB { len: 0, p: null_mut() }, null_mut());
        if if open { CryptUnprotectData(&i, z, z, z, z, 1, &mut o) } else { CryptProtectData(&i, null(), z, z, z, 1, &mut o) } == 0 { return None }
        let s = std::slice::from_raw_parts_mut(o.p, o.len as usize);
        let r = s.to_vec();
        for x in s { std::ptr::write_volatile(x, 0) }
        LocalFree(o.p as H);
        Some(r)
    }
}

pub struct Job(H);
unsafe impl Send for Job {}
unsafe impl Sync for Job {}
impl Job {
    pub fn new() -> Job { unsafe {
        let j = CreateJobObjectW(null_mut(), null());
        let l = JOBLIMIT { flags: 0x2000, ..Default::default() };
        SetInformationJobObject(j, 9, &l as *const _ as _, size_of::<JOBLIMIT>() as u32);
        Job(j)
    } }
    pub fn add(&self, c: &Child) { unsafe { AssignProcessToJobObject(self.0, c.as_raw_handle() as H) }; }
    pub fn kill(&self) { unsafe { TerminateJobObject(self.0, 1) }; }
}
impl Drop for Job { fn drop(&mut self) { unsafe { CloseHandle(self.0) }; } }
pub fn quiet(exe: &Path) -> Command { let mut c = Command::new(exe); c.creation_flags(0x0800_0000); c }
pub fn unzip(zip: &Path, to: &Path) -> Command { let mut c = quiet(&PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\tar.exe")); c.arg("-xf").arg(zip).arg("-C").arg(to); c }
pub fn group(_: &mut Command) {}
pub const NAMES: &[&str] = &[".exe", ".cmd", ".bat"];
pub fn tool_dirs() -> Vec<PathBuf> { let u = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default(); [".local\\bin", "AppData\\Roaming\\npm", "AppData\\Local\\Microsoft\\WinGet\\Links", ".bun\\bin", "AppData\\Local\\pnpm", "scoop\\shims", "AppData\\Local\\Volta\\bin", "AppData\\Local\\Microsoft\\WindowsApps"].iter().map(|d| u.join(d)).chain(codex_app(&u)).collect() }
fn codex_app(u: &Path) -> Vec<PathBuf> { let mut l: Vec<_> = std::fs::read_dir(u.join("AppData\\Local\\OpenAI\\Codex\\bin")).into_iter().flatten().flatten().map(|d| d.path()).filter(|d| d.is_dir()).collect(); l.sort_by_key(|d| std::cmp::Reverse(d.metadata().and_then(|m| m.modified()).ok())); l }
pub fn zone() -> i64 {
    #[link(name = "kernel32")] extern "system" { fn GetTimeZoneInformation(z: *mut i32) -> u32; }
    let mut z = [0i32; 43];
    let now = unsafe { GetTimeZoneInformation(z.as_mut_ptr()) };
    -60 * (z[0] + match now { 1 => z[21], 2 => z[42], _ => 0 }) as i64
}
pub fn console_text(b: &[u8]) -> String { unsafe { let mut o = vec![0u16; b.len()]; let n = MultiByteToWideChar(GetOEMCP(), 0, b.as_ptr(), b.len() as i32, o.as_mut_ptr(), o.len() as i32); String::from_utf16_lossy(&o[..n.max(0) as usize]) } }

#[repr(C)] struct Chooser { size: u32, owner: H, inst: H, filter: P, custom: H, custom_n: u32, index: u32, file: *mut u16, file_n: u32, title: H, title_n: u32, dir: P, caption: P, flags: u32, off: u16, ext: u16, def: P, data: usize, hook: usize, template: P, res: H, res2: u32, flags2: u32 }
#[link(name = "comdlg32")] extern "system" { fn GetOpenFileNameW(c: *mut Chooser) -> i32; fn GetSaveFileNameW(c: *mut Chooser) -> i32; fn CommDlgExtendedError() -> u32; }
pub fn pick(exts: &[&str]) -> Result<Vec<String>, String> { unsafe {
    CoInitializeEx(null_mut(), 2);
    let l = exts.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";");
    let (filter, mut b) = (wide(format!("{l}\0{l}\0")), vec![0u16; 1 << 16]);
    let mut c: Chooser = std::mem::zeroed();
    (c.size, c.owner, c.filter, c.file, c.file_n, c.flags) = (size_of::<Chooser>() as u32, window::wnd(), filter.as_ptr(), b.as_mut_ptr(), b.len() as u32, 0x80000 | 0x200 | 0x1000 | 0x800 | 8 | 4);
    if GetOpenFileNameW(&mut c) == 0 { return if CommDlgExtendedError() == 0 { Ok(vec![]) } else { Err("NO_PICK".into()) } }
    let l: Vec<String> = b.split(|x| *x == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect();
    Ok(if l.len() < 2 { l } else { l[1..].iter().map(|n| Path::new(&l[0]).join(n).to_string_lossy().into_owned()).collect() })
} }
pub fn save(name: &str) -> Result<Option<PathBuf>, String> { unsafe {
    CoInitializeEx(null_mut(), 2);
    let ext = name.rsplit('.').next().unwrap_or("");
    let (filter, ext, mut b) = (wide(format!("*.{ext}\0*.{ext}\0")), wide(ext), vec![0u16; 1 << 15]);
    for (a, c) in b.iter_mut().zip(name.encode_utf16().take(200)) { *a = c }
    let mut c: Chooser = std::mem::zeroed();
    (c.size, c.owner, c.filter, c.file, c.file_n, c.def, c.flags) = (size_of::<Chooser>() as u32, window::wnd(), filter.as_ptr(), b.as_mut_ptr(), b.len() as u32, ext.as_ptr(), 0x80000 | 0x800 | 8 | 4 | 2);
    if GetSaveFileNameW(&mut c) == 0 { return if CommDlgExtendedError() == 0 { Ok(None) } else { Err("NO_PICK".into()) } }
    Ok(Some(PathBuf::from(String::from_utf16_lossy(b.split(|x| *x == 0).next().unwrap_or(&[])))))
} }
pub fn shown(exe: &Path, args: &[&str]) -> Command { let mut c = Command::new(exe); c.args(args).creation_flags(0x10); c }
pub fn get_cli(name: &str) -> Command { shown(Path::new("powershell"), &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", if name == "codex" { "npm install -g @openai/codex; pause" } else if name == "hermes" { "Start-Process https://github.com/theblacknull/app-skill/tree/main/app-mau/galoa-bubble" } else { "irm https://claude.ai/install.ps1 | iex; pause" }]) }
pub fn memory() -> u64 {
    #[link(name = "kernel32")] extern "system" { fn GetPhysicallyInstalledSystemMemory(kb: *mut u64) -> i32; }
    let mut kb = 0;
    unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) };
    kb >> 10
}
pub fn console() {
    #[link(name = "kernel32")] unsafe extern "system" { fn AttachConsole(p: u32) -> i32; fn GetStdHandle(n: u32) -> isize; fn SetStdHandle(n: u32, h: isize) -> i32; fn CreateFileW(n: *const u16, a: u32, s: u32, p: *const u8, c: u32, f: u32, t: isize) -> isize; }
    unsafe {
        let had = [10u32, 11, 12].map(|k| (0u32.wrapping_sub(k), GetStdHandle(0u32.wrapping_sub(k))));
        if had.iter().all(|h| h.1 > 0) || AttachConsole(u32::MAX) == 0 { return }
        for (n, h) in had { if h > 0 { SetStdHandle(n, h); } else { SetStdHandle(n, CreateFileW(wide(if n == 0u32.wrapping_sub(10) { "CONIN$" } else { "CONOUT$" }).as_ptr(), 0xC000_0000, 3, std::ptr::null(), 3, 0, 0)); } }
    }
}
