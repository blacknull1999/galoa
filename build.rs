use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src");
    no_keys("src".as_ref());
    no_keys("assets".as_ref());
    println!("cargo:rerun-if-changed=porism/src");
    no_keys("porism/src".as_ref());
    for d in ["src/ui", "src/engine", "porism/src"] { one_code(d.as_ref()) }
    if env::var("CARGO_CFG_TARGET_ARCH").is_ok_and(|a| a == "wasm32") { return }
    page();
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|o| o != "windows") { return }
    if env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "gnu") { return println!("cargo:warning=The GNU build is for testing only, do not distribute it") }
    assert!(env::var("CARGO_CFG_TARGET_FEATURE").is_ok_and(|f| f.contains("crt-static")), "Run cargo inside the app folder");
    let (out, v) = (PathBuf::from(env::var("OUT_DIR").unwrap()), env::var("CARGO_PKG_VERSION").unwrap());
    let name = env::var("CARGO_PKG_DESCRIPTION").unwrap();
    assert!(!name.is_empty(), "Cargo.toml has no description: it is the app name shown to users");
    let (n, a) = (v.replace('.', ","), env::current_dir().unwrap().join("assets").display().to_string().replace('\\', "\\\\"));
    let (src, res) = (out.join("app.rc"), out.join("app.res"));
    fs::write(&src, format!("1 ICON \"{a}\\\\icon.ico\"\n1 24 \"{a}\\\\app.manifest\"\n1 VERSIONINFO\nFILEVERSION {n},0\nPRODUCTVERSION {n},0\nFILEOS 0x40004\nFILETYPE 1\nBEGIN\nBLOCK \"StringFileInfo\"\nBEGIN\nBLOCK \"040904B0\"\nBEGIN\nVALUE \"FileDescription\", \"{name}\"\nVALUE \"ProductName\", \"{name}\"\nVALUE \"CompanyName\", \"{name}\"\nVALUE \"FileVersion\", \"{v}\"\nVALUE \"ProductVersion\", \"{v}\"\nEND\nEND\nBLOCK \"VarFileInfo\"\nBEGIN\nVALUE \"Translation\", 0x409, 1200\nEND\nEND\n")).unwrap();
    let mut kits: Vec<PathBuf> = fs::read_dir(r"C:\Program Files (x86)\Windows Kits\10\bin").expect("Windows SDK not found").flatten().map(|e| e.path().join(r"x64\rc.exe")).filter(|p| p.exists()).collect();
    kits.sort();
    assert!(Command::new(kits.pop().expect("rc.exe not found")).args(["/nologo", "/c65001", "/fo"]).arg(&res).arg(&src).status().unwrap().success());
    println!("cargo:rustc-link-arg-bins={}", res.display());
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
}
fn page() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let dir = out.join("web");
    let mut c = Command::new(env::var("CARGO").unwrap());
    for (k, _) in env::vars() { if k.starts_with("CARGO_") && k != "CARGO_HOME" || matches!(&*k, "RUSTFLAGS" | "TARGET" | "HOST" | "OUT_DIR" | "PROFILE" | "OPT_LEVEL" | "DEBUG" | "NUM_JOBS" | "RUSTC_WORKSPACE_WRAPPER") { c.env_remove(k); } }
    let rust = Command::new(env::var("RUSTC").unwrap()).args(["--print", "sysroot"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    c.env("CARGO_ENCODED_RUSTFLAGS", format!("--remap-path-prefix={rust}=rust"));
    let ok = c.args(["build", "--release", "--target", "wasm32-unknown-unknown", "--target-dir"]).arg(&dir).status().is_ok_and(|s| s.success());
    assert!(ok, "Could not build the web page. If the target is missing, run: rustup target add wasm32-unknown-unknown");
    fs::copy(dir.join("wasm32-unknown-unknown/release").join(format!("{}.wasm", env::var("CARGO_PKG_NAME").unwrap())), out.join("page.wasm")).unwrap();
}
fn one_code(d: &std::path::Path) {
    for e in fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { one_code(&p); continue }
        let s = fs::read_to_string(&p).unwrap_or_default();
        let code = s.lines().position(|l| l.trim() == "#[cfg(test)]").unwrap_or(usize::MAX);
        for (i, l) in s.lines().enumerate() { for k in ["#[cfg(windows", "#[cfg(unix", "target_os", "std::os::", "os::windows", "os::unix", "extern \"", "C:\\"] { assert!(!l.contains(k) || k == "C:\\" && i > code, "{}:{}: `{k}` is only allowed in src/os/", p.display(), i + 1) } }
    }
}
fn no_keys(d: &std::path::Path) {
    for e in fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { no_keys(&p); continue }
        let b = fs::read(&p).unwrap_or_default();
        for k in ["sk-", "ghp_", "gho_", "github_pat_", "AKIA", "AIza", "xoxb-", "hf_"] {
            for i in b.windows(k.len()).enumerate().filter(|w| w.1 == k.as_bytes()).map(|w| w.0) {
                let free = i == 0 || !b[i - 1].is_ascii_alphanumeric();
                let n = b[i + k.len()..].iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')).count();
                assert!(!(free && n >= 16), "Secret key in {}: remove it from the code and revoke it", p.display());
            }
        }
        assert!(!b.windows(16).any(|w| w == b"PRIVATE KEY-----"), "Private key in {}", p.display());
    }
}
