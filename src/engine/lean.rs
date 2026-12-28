//! Chạy Lean 4: biên dịch, xuất khai báo, tìm trong Mathlib. Mã do AI viết phải qua `guard` trước, vì Lean cho phép chạy lệnh ngay lúc biên dịch.
use super::{graph::Raw, json::{parse, V}, proc::{self, Talk}, store};
use std::{fs, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Mutex}, time::{Duration, Instant}};

const EXPORT: &str = include_str!("../../assets/Export.lean");
const LIMIT: Duration = Duration::from_secs(300);

/// Lean, Mathlib và bộ đệm nằm chung một chỗ; gỡ app là xoá cả thư mục này.
pub fn home() -> PathBuf { std::env::home_dir().unwrap_or_default().join(".galoa-math") }
/// Gỡ app thì xoá Lean và Mathlib đã tải.
pub fn wipe() { let _ = fs::remove_dir_all(home()); }
pub fn exe(name: &str) -> Option<PathBuf> { proc::which(&home().join("lean/bin").join(name).to_string_lossy()).or_else(|| if name == "lean" { proc::which("lean") } else { None }) }
/// Các thư mục `.olean` của Mathlib và những gói nó cần. Rỗng là chưa có Mathlib.
pub fn libs() -> Vec<PathBuf> {
    let m = home().join("mathlib");
    if !m.join(".lake/build/lib/lean/Mathlib.olean").is_file() { return vec![] }
    let mut v: Vec<PathBuf> = fs::read_dir(m.join(".lake/packages")).into_iter().flatten().flatten().map(|e| e.path().join(".lake/build/lib/lean")).filter(|p| p.is_dir()).collect();
    v.push(m.join(".lake/build/lib/lean"));
    v
}
pub fn has_mathlib() -> bool { !libs().is_empty() }
pub fn header() -> &'static str { if has_mathlib() { "import Mathlib\nset_option autoImplicit false\n" } else { "set_option autoImplicit false\n" } }

#[derive(Clone, Debug, PartialEq)] pub struct Msg { pub line: usize, pub level: String, pub text: String }
/// Kết quả một lần biên dịch. Số dòng tính theo mã đưa vào, không tính phần đầu app tự thêm.
#[derive(Clone, Debug, Default)] pub struct Check { pub ok: bool, pub msgs: Vec<Msg>, pub raw: Option<Raw> }
impl Check {
    /// Tin nhắn của Lean, gọn cho AI đọc.
    pub fn say(&self, most: usize) -> String {
        let mut o = String::new();
        for m in self.msgs.iter().filter(|m| m.level == "error").chain(self.msgs.iter().filter(|m| m.level != "error")) {
            o += &format!("line {}: {}: {}\n", m.line, m.level, m.text.trim());
            if o.len() > most { let mut n = most; while !o.is_char_boundary(n) { n -= 1 } o.truncate(n); o += "\n[cut]"; break }
        }
        if o.is_empty() { o = "No messages: it compiles.".into() }
        o
    }
}

/// Thư mục làm việc tạm, xong thì xoá.
struct Room(PathBuf);
impl Room { fn new() -> Result<Room, String> { static N: AtomicUsize = AtomicUsize::new(0); let d = store::dir().join("work").join(format!("{}-{}", std::process::id(), N.fetch_add(1, SeqCst))); fs::create_dir_all(&d).map_err(|e| e.to_string())?; Ok(Room(d)) } }
impl Drop for Room { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
pub fn sweep() { let _ = fs::remove_dir_all(store::dir().join("work")); }

fn command(dir: &Path, args: &[&str]) -> Result<std::process::Command, String> {
    let exe = exe("lean").ok_or("NO_LEAN")?;
    let path = std::env::join_paths([dir.to_path_buf(), tool()].into_iter().chain(libs())).map_err(|e| e.to_string())?;
    let mut c = proc::quiet(&exe);
    c.args(["-M", "8192", "-j", "2"]).args(args).current_dir(dir).env("LEAN_PATH", path);
    for k in ["LEAN_SRC_PATH", "LEAN_SYSROOT", "LEAN_CC"] { c.env_remove(k); }
    Ok(c)
}
fn run(dir: &Path, args: &[&str], limit: Duration, stop: &dyn Fn() -> bool) -> Result<(i32, String, String), String> {
    let c = command(dir, args)?;
    if stop() { return Err("STOPPED".into()) }
    proc::ask(c, "", limit, stop)
}
fn tool() -> PathBuf { home().join("tool") }
/// Bộ xuất được biên dịch sẵn một lần, nên mỗi lần dùng khỏi dịch lại.
fn ready() -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mark = format!("{}{}", super::hash::sha256(EXPORT.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect::<String>(), exe("lean").map(|e| e.display().to_string()).unwrap_or_default());
    if fs::read_to_string(tool().join("mark")).is_ok_and(|m| m == mark) && tool().join("GaloaExport.olean").is_file() { return Ok(()) }
    store::put(&tool().join("GaloaExport.lean"), EXPORT.as_bytes()).map_err(|e| e.to_string())?;
    let (code, o, e) = run(&tool(), &["-o", "GaloaExport.olean", "GaloaExport.lean"], LIMIT, &|| false)?;
    if code != 0 { return Err(format!("{o}{e}")) }
    let _ = fs::remove_file(snap());
    store::put(&tool().join("mark"), mark.as_bytes()).map_err(|e| e.to_string())
}
/// Nạp Mathlib một lần ngay sau khi tải: lần đầu máy phải đọc và quét hàng nghìn tệp nên lâu gấp nhiều lần những lần sau.
pub fn warm(stop: &dyn Fn() -> bool) -> Result<(), String> {
    ready()?;
    let room = Room::new()?;
    fs::write(room.0.join("Warm.lean"), header()).map_err(|e| e.to_string())?;
    run(&room.0, &["Warm.lean"], LIMIT * 6, stop)?;
    index()?;
    save_snap()
}
/// Bản lưu của Lean ngay sau khi nạp Mathlib. Mở từ bản lưu mất khoảng 5 giây thay vì hơn 20, mà vẫn đủ cả Mathlib.
fn snap() -> PathBuf { tool().join("serve.snap") }
fn serve() -> String { format!("{}import GaloaExport\nrun_cmd Lean.Elab.Command.liftCoreM GaloaExport.serve\n", if has_mathlib() { "import Mathlib\n" } else { "" }) }
pub fn save_snap() -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    ready()?;
    if snap().is_file() || !has_mathlib() { return Ok(()) }
    let (room, from) = (Room::new()?, Instant::now());
    fs::write(room.0.join("Serve.lean"), serve()).map_err(|e| e.to_string())?;
    let (code, o, e) = run(&room.0, &["--incr-header-save=serve.snap", "Serve.lean"], LIMIT, &|| false)?;
    if code != 0 { return Err(format!("{o}{e}")) }
    for n in ["serve.snap.deps", "serve.snap"] { fs::rename(room.0.join(n), tool().join(n)).map_err(|e| e.to_string())?; }
    super::log::time("lean lưu", from, "");
    Ok(())
}
/// Tiến trình Lean chờ sẵn. Nạp Mathlib mất gần nửa phút, nên chỉ nạp một lần rồi thử bao nhiêu đoạn cũng được; để không vài phút thì tắt cho nhẹ máy.
struct Server { quick: bool, talk: Talk, _room: Room, id: usize, used: Instant }
/// Hai chỗ: chỗ đầu cho hội đồng, chỗ sau cho các cách tự động, để việc này không bắt việc kia xếp hàng.
static SERVERS: [Mutex<Option<Server>>; 2] = [Mutex::new(None), Mutex::new(None)];
const REST: Duration = Duration::from_secs(1800);
impl Server {
    fn open() -> Result<Server, String> {
        ready()?;
        let room = Room::new()?;
        fs::write(room.0.join("Serve.lean"), serve()).map_err(|e| e.to_string())?;
        let quick = snap().is_file();
        // Mất bản lưu thì lần này chịu chậm, và tạo lại ngay cho các lần sau.
        if !quick { std::thread::spawn(save_snap); }
        let load = format!("--incr-load={}", snap().display());
        let args = [&*load, "Serve.lean"];
        let talk = Talk::new(command(&room.0, &args[!quick as usize..])?)?;
        static TIDY: std::sync::Once = std::sync::Once::new();
        TIDY.call_once(|| { std::thread::spawn(|| loop { std::thread::sleep(REST / 10); for s in &SERVERS { if let Ok(mut s) = s.try_lock() { if s.as_ref().is_some_and(|s| s.used.elapsed() > REST) { *s = None } } } }); });
        Ok(Server { quick, talk, _room: room, id: 0, used: Instant::now() })
    }
    /// Bị dừng giữa chừng thì cứ để Lean làm nốt: câu trả lời cũ nhận ra nhờ số thứ tự và được bỏ qua.
    fn ask(&mut self, code: &str, out: &Path, stop: &dyn Fn() -> bool) -> Result<V, String> {
        self.id += 1;
        self.talk.say(&crate::obj! { "id" => self.id, "code" => code, "out" => out.to_string_lossy().into_owned() }.dump())?;
        let start = Instant::now();
        loop {
            self.used = Instant::now();
            match self.talk.hear(Duration::from_millis(40)) {
                Ok(Some(l)) => if let Some(v) = parse(&l).filter(|v| v.at("id").num() == Some(self.id as f64)) { return Ok(v) },
                Ok(None) => {}
                Err(()) => return Err("CRASH".into()),
            }
            if stop() { return Err("STOPPED".into()) }
            if start.elapsed() > LIMIT { return Err("TIMEOUT".into()) }
        }
    }
}
/// Tới lượt mình dùng Lean. `side` là việc phụ, chỉ dùng chỗ thứ hai.
fn server(side: bool, stop: &dyn Fn() -> bool) -> Result<std::sync::MutexGuard<'static, Option<Server>>, String> {
    use std::sync::TryLockError::Poisoned;
    loop {
        if stop() { return Err("STOPPED".into()) }
        for (i, s) in SERVERS.iter().enumerate() {
            if side && i == 0 { continue }
            match s.try_lock() { Ok(s) if i == 0 || side || s.is_some() => return Ok(s), Err(Poisoned(e)) => return Ok(e.into_inner()), _ => {} }
        }
        std::thread::sleep(Duration::from_millis(10))
    }
}
/// Mở sẵn tiến trình chờ, để lần thử đầu tiên không phải đợi nạp Mathlib.
pub fn open(side: bool, stop: &dyn Fn() -> bool) -> Result<(), String> { let mut s = server(side, stop)?; if s.is_none() { let mut n = Server::open()?; let from = Instant::now(); n.ask("", Path::new(""), &|| false)?; super::log::time("lean mở", from, if n.quick { "từ bản lưu" } else { "đầy đủ" }); *s = Some(n) } Ok(()) }
/// Thử `code` (không có dòng import) bằng tiến trình chờ sẵn. `full` thì xuất thêm cây biểu thức khi biên dịch được.
pub fn check(code: &str, full: bool, stop: &dyn Fn() -> bool) -> Result<Check, String> { check_on(false, code, full, stop) }
/// Như `check`, dành cho việc phụ chạy song song.
pub fn check_aside(code: &str, full: bool, stop: &dyn Fn() -> bool) -> Result<Check, String> { check_on(true, code, full, stop) }
fn check_on(side: bool, code: &str, full: bool, stop: &dyn Fn() -> bool) -> Result<Check, String> {
    guard(code)?;
    // Đoạn nào cũng biên dịch lại từ môi trường gốc nên cùng mã thì cùng kết quả: nhớ vài chục kết quả gần nhất.
    static SEEN: Mutex<std::collections::VecDeque<(String, Check)>> = Mutex::new(std::collections::VecDeque::new());
    if let Some(c) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, c)| k == code && (!full || !c.ok || c.raw.is_some())) { return Ok(c.1.clone()) }
    let room = Room::new()?;
    let out = if full { room.0.join("out.txt") } else { PathBuf::new() };
    let from = Instant::now();
    let v = {
        let mut s = server(side, stop)?;
        let wait = from.elapsed();
        if s.is_none() { *s = Some(Server::open()?) }
        let mut r = s.as_mut().unwrap().ask(code, &out, stop);
        // Vừa mở từ bản lưu đã sập: thường là máy thiếu bộ nhớ, nên mở lại một lần. Vẫn sập thì mới coi là bản lưu hỏng, tạo lại từ Mathlib.
        for last in [false, true] { if r.as_ref().is_err_and(|e| e == "CRASH") && s.as_ref().is_some_and(|s| s.quick && s.id == 1) {
            *s = None;
            if last { let _ = fs::remove_file(snap()); }
            *s = Some(Server::open()?); r = s.as_mut().unwrap().ask(code, &out, stop)
        } }
        // Lean treo hoặc sập thì bỏ tiến trình đó, lần sau mở cái mới.
        if r.as_ref().is_err_and(|e| e != "STOPPED") { *s = None }
        super::log::time(if side { "lean phụ" } else { "lean" }, from, &format!("chờ {:.1}", wait.as_secs_f32()));
        r?
    };
    if !v.s("error").is_empty() { return Err(v.s("error").chars().take(600).collect()) }
    let msgs: Vec<Msg> = v.get("msgs").list().iter().map(|m| Msg { line: m.at("line").num().unwrap_or(0.0) as usize, level: m.s("level").into(), text: m.s("text").into() }).collect();
    let mut c = Check { ok: !msgs.iter().any(|m| m.level == "error"), msgs, raw: None };
    if c.ok && full { c.raw = Some(fs::read_to_string(&out).ok().and_then(|s| Raw::read(&s)).ok_or("CRASH")?) }
    let mut l = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    l.push_back((code.into(), c.clone()));
    if l.len() > 32 { l.pop_front(); }
    Ok(c)
}
/// Lần kiểm cuối cho kết quả app giữ lại: tiến trình mới hoàn toàn, nạp Mathlib từ tệp gốc chứ không từ bản lưu, biên dịch ra tệp; rồi một tiến trình khác cho nhân Lean kiểm lại từng khai báo trong tệp đó.
pub fn check_fresh(code: &str, stop: &dyn Fn() -> bool) -> Result<Check, String> {
    // Mỗi Lean mở từ bản lưu giữ chỗ hơn 8 GB bộ nhớ ảo dù chỉ dùng chưa tới 1 GB. Thiếu chỗ thì đóng các Lean đang chờ rồi kiểm lại từ đầu.
    let short = |r: &Result<Check, String>| match r { Ok(c) => !c.ok && c.msgs.iter().any(|m| starved(&m.text)), Err(e) => starved(e) };
    let r = compile(code, stop);
    if !short(&r) || stop() { return r }
    for s in &SERVERS { *s.lock().unwrap_or_else(|e| e.into_inner()) = None }
    compile(code, stop)
}
/// Lean báo hỏng vì máy hết bộ nhớ, không phải vì chứng minh sai.
fn starved(s: &str) -> bool { ["failed to read file", "out of memory", "failed to create thread"].iter().any(|w| s.contains(w)) }
/// Đóng Lean phụ khi đã xong việc.
pub fn rest() { if let Ok(mut s) = SERVERS[1].try_lock() { *s = None } }
fn compile(code: &str, stop: &dyn Fn() -> bool) -> Result<Check, String> {
    guard(code)?;
    ready()?;
    let (room, head) = (Room::new()?, header());
    let skip = head.lines().count();
    fs::write(room.0.join("Sol.lean"), format!("{head}{code}\n")).map_err(|e| e.to_string())?;
    let from = Instant::now();
    let (exit, o, e) = run(&room.0, &["--json", "-o", "Sol.olean", "Sol.lean"], LIMIT, stop)?;
    super::log::time("lean kiểm cuối", from, "biên dịch");
    let mut c = Check { ok: exit == 0, ..Default::default() };
    for l in o.lines() {
        let Some(v) = parse(l).filter(|v| v.has("severity")) else { continue };
        let level = match v.s("severity") { "information" => "info", s => s };
        c.msgs.push(Msg { line: (v.at("pos.line").num().unwrap_or(0.0) as usize).saturating_sub(skip), level: level.into(), text: v.s("data").into() });
    }
    if c.msgs.iter().any(|m| m.level == "error") { c.ok = false }
    if !c.ok && c.msgs.is_empty() { return Err(if e.trim().is_empty() { format!("Lean: {exit}") } else { e.trim().chars().take(600).collect() }) }
    if c.ok {
        let from = Instant::now();
        fs::write(room.0.join("Serve.lean"), format!("{}import GaloaExport\nrun_meta GaloaExport.recheck \"Sol.olean\" \"out.txt\"\n", if has_mathlib() { "import Mathlib\n" } else { "" })).map_err(|e| e.to_string())?;
        let load = format!("--incr-load={}", snap().display());
        let args = [&*load, "Serve.lean"];
        let (_, o, e) = run(&room.0, &args[!snap().is_file() as usize..], LIMIT, stop)?;
        super::log::time("lean kiểm cuối", from, "nhân Lean kiểm lại");
        let mut r = fs::read_to_string(room.0.join("out.txt")).ok().and_then(|s| Raw::read(&s)).ok_or_else(|| format!("export: {}", format!("{o}{e}").chars().take(600).collect::<String>()))?;
        for d in &mut r.decls { d.from = d.from.saturating_sub(skip); d.to = d.to.saturating_sub(skip) }
        c.raw = Some(r);
    }
    Ok(c)
}

/// Thay chú thích và chuỗi bằng khoảng trắng, giữ nguyên số byte và dòng.
pub fn plain(s: &str) -> String {
    let b = s.as_bytes();
    let (mut o, mut i, mut deep) = (b.to_vec(), 0, 0);
    let blank = |o: &mut Vec<u8>, i: usize| if o[i] != b'\n' { o[i] = b' ' };
    while i < b.len() {
        if b[i..].starts_with(b"/-") { deep += 1; blank(&mut o, i); blank(&mut o, i + 1); i += 2 }
        else if deep > 0 { if b[i..].starts_with(b"-/") { deep -= 1; blank(&mut o, i); i += 1 } blank(&mut o, i); i += 1 }
        else if b[i..].starts_with(b"--") { while i < b.len() && b[i] != b'\n' { blank(&mut o, i); i += 1 } }
        else if b[i] == b'"' { i += 1; while i < b.len() && b[i] != b'"' { let two = b[i] == b'\\' && i + 1 < b.len(); blank(&mut o, i); i += 1; if two { blank(&mut o, i); i += 1 } } i += 1 }
        else { i += 1 }
    }
    String::from_utf8(o).unwrap_or_default()
}
fn wordy(c: char) -> bool { c.is_alphanumeric() || matches!(c, '_' | '\'' | '.' | '!' | '?' | '«' | '»') }
/// Các từ của mã, đã bỏ chú thích và chuỗi.
fn words(s: &str) -> Vec<String> { plain(s).split(|c| !wordy(c)).filter(|w| !w.is_empty()).map(Into::into).collect() }
/// Chặn những gì cho phép mã Lean chạy lệnh trên máy, thêm tiên đề hay lách qua bộ kiểm chứng.
pub fn guard(code: &str) -> Result<(), String> {
    const BAD: &[&str] = &["run_cmd", "run_elab", "run_meta", "run_tac", "by_elab", "elab", "elab_rules", "macro", "macro_rules", "syntax", "declare_syntax_cat", "initialize", "builtin_initialize", "unsafe", "extern", "export", "implemented_by", "csimp", "native_decide", "axiom", "constant", "opaque", "reduceBool", "ofReduceBool", "simproc", "simproc_decl", "dsimproc", "dsimproc_decl", "register_simp_attr", "register_option", "register_builtin_option", "import", "module", "public", "meta", "compile_inductive", "partial", "eval", "Elab", "MetaM", "TacticM", "CoreM", "CommandElabM", "TermElabM", "Syntax", "IO", "sorryAx", "lcProof", "add_decl_doc", "init_quot", "unseal", "include_str", "bv_decide", "polyrith", "tacticElab", "commandElab", "termElab", "unif_hint"];
    // Tên có kèm không gian tên thì xét từng phần: `Lean.Elab.Command` cũng bị chặn. Tên thường của Mathlib không có những phần này.
    for w in words(code) { for p in w.split('.') { if BAD.contains(&p) && !(p == "constant" && w.contains('.')) { return Err(format!("`{w}` is not allowed here")) } } if w.starts_with("Lean.") || w == "Lean" { return Err(format!("`{w}` is not allowed here")) } }
    let p = plain(code);
    for k in ["set_option debug", "set_option warn", "set_option maxRecDepth 1000000", "open private", "decide +native", "+native", "#exit", "#eval", "#reduce", "#synth_out"] { if p.contains(k) { return Err(format!("`{k}` is not allowed here")) } }
    if code.len() > 400_000 { return Err("The file is too long".into()) }
    Ok(())
}
/// Bỏ hàng rào ``` và các dòng import mà AI hay tự thêm; app tự ghi phần đầu.
pub fn body(code: &str) -> String {
    let l: Vec<&str> = code.lines().filter(|l| !l.trim_start().starts_with("```") && !l.starts_with("import ") && l.trim() != "set_option autoImplicit false").collect();
    l.join("\n").trim_matches('\n').to_string()
}
/// Độ dài theo cách tính của các bài rút gọn chứng minh: chú thích, khoảng trắng, xuống dòng và độ dài tên không tính.
pub fn tokens(code: &str) -> usize {
    let (mut n, mut was) = (0, 0u8);
    for c in plain(&body(code)).chars() {
        let k = if c.is_whitespace() { 0 } else if wordy(c) { 1 } else if "()[]{}⟨⟩,;".contains(c) { 3 } else { 2 };
        if k == 3 || k != 0 && k != was { n += 1 }
        was = k;
    }
    n
}

/// Mọi khai báo của Lean và Mathlib, mỗi dòng một phát biểu. Lập một lần rồi cất, vì đọc lại hàng nghìn tệp nguồn rất chậm.
fn index() -> Result<String, String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let at = home().join(format!("index-{}.txt", super::setup::VERSION));
    if let Ok(s) = fs::read_to_string(&at) { return Ok(s) }
    fn walk(d: &Path, o: &mut Vec<PathBuf>) { for e in fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, o) } else if p.extension().is_some_and(|x| x == "lean") { o.push(p) } } }
    let mut files = vec![];
    for d in ["mathlib/Mathlib", "lean/src/lean/Init", "lean/src/lean/Std"] { walk(&home().join(d), &mut files) }
    let (next, found) = (AtomicUsize::new(0), Mutex::new(String::new()));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get().min(8)) { s.spawn(|| while let Some(f) = files.get(next.fetch_add(1, SeqCst)) {
        let Ok(t) = fs::read_to_string(f) else { continue };
        let (l, mut o) = (t.lines().collect::<Vec<&str>>(), String::new());
        for (i, x) in l.iter().enumerate() {
            let at = x.trim_start_matches("@[simp] ").trim_start_matches("protected ").trim_start_matches("noncomputable ");
            if !["theorem ", "lemma ", "def ", "structure ", "class ", "abbrev "].iter().any(|k| at.starts_with(k)) { continue }
            for (k, y) in l[i..].iter().take(8).enumerate() { let y = if k == 0 { at } else { *y }; let end = y.find(":=").or_else(|| y.find(" where")); o += y[..end.unwrap_or(y.len())].trim(); o.push(' '); if end.is_some() { break } }
            o += &format!(" [{}]\n", f.file_stem().unwrap_or_default().to_string_lossy());
        }
        found.lock().unwrap_or_else(|e| e.into_inner()).push_str(&o);
    }); });
    let s = found.into_inner().unwrap_or_default();
    if has_mathlib() { store::put(&at, s.as_bytes()).map_err(|e| e.to_string())? }
    Ok(s)
}
/// Tìm khai báo có các từ của `q` trong tên hoặc phát biểu. Không dòng nào đủ mọi từ thì đưa những dòng gần nhất.
pub fn search(q: &str, most: usize) -> Vec<String> {
    let keys: Vec<String> = q.split(|c: char| c.is_whitespace() || c == ',').filter(|w| w.len() > 1).map(|w| w.to_lowercase()).collect();
    if keys.is_empty() { return vec![] }
    let all = index().unwrap_or_default();
    let mut v: Vec<(usize, &str)> = all.lines().filter_map(|l| {
        let low = l.to_lowercase();
        let miss = keys.iter().filter(|k| !low.contains(&***k)).count();
        if miss * 2 > keys.len() { return None }
        let name = low.split_whitespace().nth(1).unwrap_or("");
        // Thiếu ít từ nhất đứng trước, rồi tới tên khớp nhiều từ, rồi tới dòng ngắn.
        Some((miss * 1_000_000 + keys.iter().filter(|k| !name.contains(&***k)).count() * 1000 + l.len().min(999), l))
    }).collect();
    v.sort();
    let best = v.first().map_or(0, |x| x.0 / 1_000_000);
    v.retain(|x| x.0 / 1_000_000 == best);
    v.into_iter().take(most).map(|x| x.1.into()).collect()
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn blocks_dangerous_code() {
        for c in ["#eval IO.println 1", "run_cmd x", "open Lean Elab in\ntheorem a : 1 = 1 := rfl", "axiom x : False", "theorem a : False := by native_decide", "@[implemented_by f] def g := 1", "elab \"x\" : tactic => pure ()", "import Foo", "set_option debug.skipKernelTC true in\ntheorem a : False := sorry", "theorem a : 1=1 := by run_tac foo", "macro \"x\" : term => `(1)", "theorem a : p := by decide +native", "initialize foo : Nat ← pure 1", "theorem a : False := sorryAx _", "def a := Lean.Json.null", "unsafe def x := 1", "@[extern \"system\"] opaque f : Nat", "syntax \"a\" : term"] { assert!(guard(c).is_err(), "{c}") }
        for c in ["-- axiom #eval\ntheorem a : \"IO unsafe\" = \"IO unsafe\" := rfl", "theorem evaluate (h : Function.const Nat 1 0 = 1) : True := by simp", "/- nested /- axiom -/ elab -/ example : 1 = 1 := rfl", "open Polynomial in\ntheorem t (p : ℝ[X]) : p.eval₂ x = p := by ring_nf"] { assert_eq!(guard(c), Ok(()), "{c}") }
    }
    #[test] fn counts_tokens() {
        assert_eq!(tokens("theorem a : 1 = 1 := rfl"), 8);
        assert_eq!(tokens("import Mathlib\n-- x\ntheorem averylongname :  1 = 1 :=\n  rfl /- y -/"), 8);
        assert_eq!(tokens("f (x, y)"), 6);
        assert_eq!(body("```lean\nimport Mathlib\n\ntheorem x : a := b\n```"), "theorem x : a := b");
    }
    /// Cần có Lean trên máy: `cargo test real_lean -- --ignored --nocapture`
    #[test] #[ignore] fn real_lean() {
        let t = Instant::now(); save_snap().unwrap(); println!("bản lưu: {:?}", t.elapsed());
        let go = |what: &str, code: &str, full: bool| { let t = Instant::now(); let c = check(code, full, &|| false).unwrap(); println!("{what}: {:?}", t.elapsed()); c };
        let sum = "theorem goal (a b : Nat) : a + b = b + a := by omega";
        let c = go("lần đầu", sum, true);
        let near = c.raw.unwrap();
        assert!(c.ok && near.find("goal").unwrap().from == 1, "{:?}", c.msgs);
        let c = go("lần sau", "\ntheorem goal (a b : Nat) : a = b := by\n  omega", true);
        assert!(!c.ok && c.msgs[0].line == 3, "{:?}", c.msgs);
        // Đoạn trước không để lại gì cho đoạn sau.
        assert!(go("khai báo", "theorem cu : 1 = 1 := rfl", false).ok && !go("đoạn sau", "theorem moi : 1 = 1 := cu", false).ok && go("trùng tên", "theorem cu : 2 = 2 := rfl", false).ok);
        // Bị dừng giữa chừng: trả lời ngay, và lần sau không nhận nhầm câu trả lời cũ.
        let t = Instant::now();
        assert_eq!(check("theorem lau : 1 = 1 := by\n  first | (have : (List.range 3000).foldl (· + ·) 0 = 1 := by decide) | rfl", false, &|| t.elapsed().as_millis() > 60).err().as_deref().unwrap_or("STOPPED"), "STOPPED");
        assert!(!go("sau khi dừng", "theorem x : 1 = 2 := rfl", false).ok);
        // Hai đường kiểm cho cùng một kết quả (đường sau đọc từ tệp đã biên dịch nên không có số dòng).
        let t = Instant::now();
        let far = check_fresh(sum, &|| false).unwrap().raw.unwrap();
        println!("kiểm sạch: {:?}", t.elapsed());
        let g = |r: &Raw| { let d = r.find("goal").unwrap(); (d.sig.clone(), d.axioms.clone()) };
        assert_eq!(g(&near), g(&far));
        if has_mathlib() {
            let c = go("với Mathlib", "theorem goal (x : ℝ) (h : 0 < x) : 2 ≤ x + 1 / x := by\n  have : 0 ≤ (x - 1)^2 / x := by positivity\n  have h2 : (x - 1)^2 / x = x + 1 / x - 2 := by field_simp; ring\n  linarith", true);
            assert!(c.ok, "{}", c.say(900));
            let t = Instant::now();
            let r = search("prime infinite", 5);
            println!("tìm {:?}\n{}", t.elapsed(), r.join("\n"));
            assert!(!r.is_empty());
        }
    }
}
