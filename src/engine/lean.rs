use super::{graph::Raw, json::{parse, V}, proc::{self, Talk}, store};
use std::{fs, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Mutex}, time::{Duration, Instant}};

const EXPORT: &str = include_str!("../../assets/Export.lean");
const LIMIT: Duration = Duration::from_secs(300);

pub fn home() -> PathBuf { std::env::home_dir().unwrap_or_default().join(".galoa-app") }
pub fn wipe() { let _ = fs::remove_dir_all(home()); }
pub fn exe(name: &str) -> Option<PathBuf> { proc::which(&home().join("lean/bin").join(name).to_string_lossy()).or_else(|| if name == "lean" { proc::which("lean") } else { None }) }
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
#[derive(Clone, Debug, Default)] pub struct Check { pub ok: bool, pub msgs: Vec<Msg>, pub raw: Option<Raw> }
impl Check {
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
pub fn warm(stop: &dyn Fn() -> bool) -> Result<(), String> {
    ready()?;
    let room = Room::new()?;
    fs::write(room.0.join("Warm.lean"), header()).map_err(|e| e.to_string())?;
    run(&room.0, &["Warm.lean"], LIMIT * 6, stop)?;
    index()?;
    save_snap()
}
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
    super::log::time("lean save", from, "");
    Ok(())
}
struct Server { quick: bool, talk: Talk, _room: Room, id: usize, used: Instant }
static SERVERS: [Mutex<Option<Server>>; 2] = [Mutex::new(None), Mutex::new(None)];
const REST: Duration = Duration::from_secs(1800);
impl Server {
    fn open() -> Result<Server, String> {
        ready()?;
        let room = Room::new()?;
        fs::write(room.0.join("Serve.lean"), serve()).map_err(|e| e.to_string())?;
        let quick = snap().is_file();
        if !quick { std::thread::spawn(save_snap); }
        let load = format!("--incr-load={}", snap().display());
        let args = [&*load, "Serve.lean"];
        let talk = Talk::new(command(&room.0, &args[!quick as usize..])?)?;
        static TIDY: std::sync::Once = std::sync::Once::new();
        TIDY.call_once(|| { std::thread::spawn(|| loop { std::thread::sleep(REST / 10); for s in &SERVERS { if let Ok(mut s) = s.try_lock() { if s.as_ref().is_some_and(|s| s.used.elapsed() > REST) { *s = None } } } }); });
        Ok(Server { quick, talk, _room: room, id: 0, used: Instant::now() })
    }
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
pub fn open(side: bool, stop: &dyn Fn() -> bool) -> Result<(), String> { let mut s = server(side, stop)?; if s.is_none() { let mut n = Server::open()?; let from = Instant::now(); n.ask("", Path::new(""), &|| false)?; super::log::time("lean open", from, if n.quick { "from the snapshot" } else { "full" }); *s = Some(n) } Ok(()) }
pub fn check(code: &str, full: bool, stop: &dyn Fn() -> bool) -> Result<Check, String> { check_on(false, code, full, stop) }
pub fn check_aside(code: &str, full: bool, stop: &dyn Fn() -> bool) -> Result<Check, String> { check_on(true, code, full, stop) }
fn check_on(side: bool, code: &str, full: bool, stop: &dyn Fn() -> bool) -> Result<Check, String> {
    guard(code)?;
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
        for last in [false, true] { if r.as_ref().is_err_and(|e| e == "CRASH") && s.as_ref().is_some_and(|s| s.quick && s.id == 1) {
            *s = None;
            if last { let _ = fs::remove_file(snap()); }
            *s = Some(Server::open()?); r = s.as_mut().unwrap().ask(code, &out, stop)
        } }
        if r.as_ref().is_err_and(|e| e != "STOPPED") { *s = None }
        super::log::time(if side { "lean side" } else { "lean" }, from, &format!("waited {:.1}", wait.as_secs_f32()));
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
pub fn check_fresh(code: &str, stop: &dyn Fn() -> bool) -> Result<Check, String> {
    let short = |r: &Result<Check, String>| match r { Ok(c) => !c.ok && c.msgs.iter().any(|m| starved(&m.text)), Err(e) => starved(e) };
    let r = compile(code, stop);
    if !short(&r) || stop() { return r }
    for s in &SERVERS { *s.lock().unwrap_or_else(|e| e.into_inner()) = None }
    compile(code, stop)
}
fn starved(s: &str) -> bool { ["failed to read file", "out of memory", "failed to create thread"].iter().any(|w| s.contains(w)) }
pub fn rest() { if let Ok(mut s) = SERVERS[1].try_lock() { *s = None } }
fn compile(code: &str, stop: &dyn Fn() -> bool) -> Result<Check, String> {
    guard(code)?;
    ready()?;
    let (room, head) = (Room::new()?, header());
    let skip = head.lines().count();
    fs::write(room.0.join("Sol.lean"), format!("{head}{code}\n")).map_err(|e| e.to_string())?;
    let from = Instant::now();
    let (exit, o, e) = run(&room.0, &["--json", "-o", "Sol.olean", "Sol.lean"], LIMIT, stop)?;
    super::log::time("lean final check", from, "compile");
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
        super::log::time("lean final check", from, "kernel recheck");
        let mut r = fs::read_to_string(room.0.join("out.txt")).ok().and_then(|s| Raw::read(&s)).ok_or_else(|| format!("export: {}", format!("{o}{e}").chars().take(600).collect::<String>()))?;
        for d in &mut r.decls { d.from = d.from.saturating_sub(skip); d.to = d.to.saturating_sub(skip) }
        c.raw = Some(r);
    }
    Ok(c)
}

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
fn words(s: &str) -> Vec<String> { plain(s).split(|c| !wordy(c)).filter(|w| !w.is_empty()).map(Into::into).collect() }
pub fn guard(code: &str) -> Result<(), String> {
    const BAD: &[&str] = &["run_cmd", "run_elab", "run_meta", "run_tac", "by_elab", "elab", "elab_rules", "macro", "macro_rules", "syntax", "declare_syntax_cat", "initialize", "builtin_initialize", "unsafe", "extern", "export", "implemented_by", "csimp", "native_decide", "axiom", "constant", "opaque", "reduceBool", "ofReduceBool", "simproc", "simproc_decl", "dsimproc", "dsimproc_decl", "register_simp_attr", "register_option", "register_builtin_option", "import", "module", "public", "meta", "compile_inductive", "partial", "eval", "Elab", "MetaM", "TacticM", "CoreM", "CommandElabM", "TermElabM", "Syntax", "IO", "sorryAx", "lcProof", "add_decl_doc", "init_quot", "unseal", "include_str", "bv_decide", "polyrith", "tacticElab", "commandElab", "termElab", "unif_hint"];
    for w in words(code) { for p in w.split('.') { if BAD.contains(&p) && !(p == "constant" && w.contains('.')) { return Err(format!("`{w}` is not allowed here")) } } if w.starts_with("Lean.") || w == "Lean" { return Err(format!("`{w}` is not allowed here")) } }
    let p = plain(code);
    for k in ["set_option debug", "set_option warn", "set_option maxRecDepth 1000000", "open private", "decide +native", "+native", "#exit", "#eval", "#reduce", "#synth_out"] { if p.contains(k) { return Err(format!("`{k}` is not allowed here")) } }
    if code.len() > 400_000 { return Err("The file is too long".into()) }
    Ok(())
}
pub fn body(code: &str) -> String {
    let l: Vec<&str> = code.lines().filter(|l| !l.trim_start().starts_with("```") && !l.starts_with("import ") && l.trim() != "set_option autoImplicit false").collect();
    l.join("\n").trim_matches('\n').to_string()
}
pub fn tokens(code: &str) -> usize {
    let (mut n, mut was) = (0, 0u8);
    for c in plain(&body(code)).chars() {
        let k = if c.is_whitespace() { 0 } else if wordy(c) { 1 } else if "()[]{}⟨⟩,;".contains(c) { 3 } else { 2 };
        if k == 3 || k != 0 && k != was { n += 1 }
        was = k;
    }
    n
}

fn bare(line: &str) -> &str {
    let mut s = line.trim_start();
    loop {
        let next = if s.starts_with("@[") { s.find(']').map(|i| s[i + 1..].trim_start()) } else { ["protected ", "noncomputable ", "public ", "nonrec ", "scoped "].iter().find_map(|k| s.strip_prefix(k)) };
        match next { Some(r) => s = r, None => return s }
    }
}
fn declared(text: &str, file: &str) -> String {
    let (l, mut o) = (text.lines().collect::<Vec<&str>>(), String::new());
    let mut scopes: Vec<(bool, &str)> = vec![];
    for (i, x) in l.iter().enumerate() {
        let at = bare(x);
        let mut w = at.split_whitespace();
        let (key, name) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
        if !x.starts_with(char::is_whitespace) {
            match key {
                "namespace" => scopes.push((true, name)),
                "section" | "mutual" => scopes.push((false, name)),
                "end" => if let Some(n) = scopes.iter().rposition(|s| s.1 == name) { scopes.truncate(n) },
                _ => {}
            }
        }
        if name.is_empty() || !["theorem", "lemma", "def", "structure", "class", "abbrev"].contains(&key) { continue }
        let (short, full) = (name.trim_end_matches(':'), name.strip_prefix("_root_."));
        let space: String = if full.is_some() { String::new() } else { scopes.iter().filter(|s| s.0).map(|s| format!("{}.", s.1)).collect() };
        let head = format!("{key} {space}{}", full.map_or(short, |f| f.trim_end_matches(':')));
        let mut said = String::new();
        for (k, y) in l[i..].iter().take(8).enumerate() { let y = if k == 0 { at } else { *y }; let end = y.find(":=").or_else(|| y.find(" where")); said += y[..end.unwrap_or(y.len())].trim(); said.push(' '); if end.is_some() { break } }
        let rest = said.find(short).map_or("", |n| said[n + short.len()..].trim());
        o += &format!("{head} {rest} [{file}]\n");
    }
    o
}
fn index() -> Result<String, String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let at = home().join(format!("index-names-{}.txt", super::setup::VERSION));
    if let Ok(s) = fs::read_to_string(&at) { return Ok(s) }
    fn walk(d: &Path, o: &mut Vec<PathBuf>) { for e in fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.is_dir() { walk(&p, o) } else if p.extension().is_some_and(|x| x == "lean") { o.push(p) } } }
    let mut files = vec![];
    for d in ["mathlib/Mathlib", "lean/src/lean/Init", "lean/src/lean/Std"] { walk(&home().join(d), &mut files) }
    let (next, found) = (AtomicUsize::new(0), Mutex::new(String::new()));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get().min(8)) { s.spawn(|| while let Some(f) = files.get(next.fetch_add(1, SeqCst)) {
        let Ok(t) = fs::read_to_string(f) else { continue };
        let o = declared(&t, &f.file_stem().unwrap_or_default().to_string_lossy());
        found.lock().unwrap_or_else(|e| e.into_inner()).push_str(&o);
    }); });
    let s = found.into_inner().unwrap_or_default();
    if has_mathlib() { store::put(&at, s.as_bytes()).map_err(|e| e.to_string())? }
    Ok(s)
}
pub fn search(q: &str, most: usize) -> Vec<String> { pick(&index().unwrap_or_default(), q, most) }
fn pick(all: &str, q: &str, most: usize) -> Vec<String> {
    let keys: Vec<String> = q.split(|c: char| c.is_whitespace() || c == ',').filter(|w| w.len() > 1).map(|w| w.to_lowercase()).collect();
    if keys.is_empty() { return vec![] }
    let mut v: Vec<(usize, &str)> = all.lines().filter_map(|l| {
        let low = l.to_lowercase();
        let miss = keys.iter().filter(|k| !low.contains(&***k)).count();
        if miss * 2 > keys.len() { return None }
        let name = low.split_whitespace().nth(1).unwrap_or("");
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
    #[test] fn indexes_full_names() {
        let t = "@[expose] public section\nnamespace Nat\nsection Prime\n@[simp, norm_cast] protected theorem add_comm (a b : ℕ) :\n    a + b = b + a := by\n  simp\nend Prime\nnamespace Sub.Deep\nlemma one : 1 = 1 := rfl\ntheorem _root_.List.two : 2 = 2 := rfl\nend Sub.Deep\ndef three : ℕ := 3\nend Nat\ntheorem four : 4 = 4 := rfl\n";
        let o = declared(t, "F");
        assert_eq!(o.lines().collect::<Vec<_>>(), ["theorem Nat.add_comm (a b : ℕ) : a + b = b + a [F]", "lemma Nat.Sub.Deep.one : 1 = 1 [F]", "theorem List.two : 2 = 2 [F]", "def Nat.three : ℕ [F]", "theorem four : 4 = 4 [F]"]);
        assert_eq!(pick(&o, "nat add", 5), ["theorem Nat.add_comm (a b : ℕ) : a + b = b + a [F]"]);
    }
    #[test] fn counts_tokens() {
        assert_eq!(tokens("theorem a : 1 = 1 := rfl"), 8);
        assert_eq!(tokens("import Mathlib\n-- x\ntheorem averylongname :  1 = 1 :=\n  rfl /- y -/"), 8);
        assert_eq!(tokens("f (x, y)"), 6);
        assert_eq!(body("```lean\nimport Mathlib\n\ntheorem x : a := b\n```"), "theorem x : a := b");
    }
    #[test] #[ignore] fn real_lean() {
        let t = Instant::now(); save_snap().unwrap(); println!("snapshot: {:?}", t.elapsed());
        let go = |what: &str, code: &str, full: bool| { let t = Instant::now(); let c = check(code, full, &|| false).unwrap(); println!("{what}: {:?}", t.elapsed()); c };
        let sum = "theorem goal (a b : Nat) : a + b = b + a := by omega";
        let c = go("first time", sum, true);
        let near = c.raw.unwrap();
        assert!(c.ok && near.find("goal").unwrap().from == 1, "{:?}", c.msgs);
        let c = go("next time", "\ntheorem goal (a b : Nat) : a = b := by\n  omega", true);
        assert!(!c.ok && c.msgs[0].line == 3, "{:?}", c.msgs);
        assert!(go("declare", "theorem old : 1 = 1 := rfl", false).ok && !go("later part", "theorem new : 1 = 1 := old", false).ok && go("same name", "theorem old : 2 = 2 := rfl", false).ok);
        let t = Instant::now();
        assert_eq!(check("theorem lau : 1 = 1 := by\n  first | (have : (List.range 3000).foldl (· + ·) 0 = 1 := by decide) | rfl", false, &|| t.elapsed().as_millis() > 60).err().as_deref().unwrap_or("STOPPED"), "STOPPED");
        assert!(!go("after stopping", "theorem x : 1 = 2 := rfl", false).ok);
        let t = Instant::now();
        let far = check_fresh(sum, &|| false).unwrap().raw.unwrap();
        println!("clean check: {:?}", t.elapsed());
        let g = |r: &Raw| { let d = r.find("goal").unwrap(); (d.sig.clone(), d.axioms.clone()) };
        assert_eq!(g(&near), g(&far));
        if has_mathlib() {
            let c = go("with Mathlib", "theorem goal (x : ℝ) (h : 0 < x) : 2 ≤ x + 1 / x := by\n  have : 0 ≤ (x - 1)^2 / x := by positivity\n  have h2 : (x - 1)^2 / x = x + 1 / x - 2 := by field_simp; ring\n  linarith", true);
            assert!(c.ok, "{}", c.say(900));
            let t = Instant::now();
            let r = search("prime infinite", 5);
            println!("search {:?}\n{}", t.elapsed(), r.join("\n"));
            assert!(!r.is_empty());
        }
    }
}
