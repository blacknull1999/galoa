//! Hỏi AI qua những agent có sẵn harness trên máy: Claude Code, Codex, Hermes. App không tự gọi API: cổng riêng của người dùng cũng đi qua Codex.
use super::{files::Media, json::{parse, V}, net, proc, store::{self, Secret}};
use std::{sync::{atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}, Arc, Mutex}, time::Duration};

pub const BASE: &str = "https://1gw.gwai.cloud";
pub const MODEL: &str = "gpt-6.3-astra";
/// Số agent nhiều nhất trong một bài.
pub const MOST: usize = 4;

/// Nút dừng dùng chung: dừng cha là dừng mọi con.
#[derive(Clone, Default)] pub struct Stop(Arc<(AtomicBool, Mutex<Vec<Stop>>)>);
impl Stop {
    pub fn on(&self) -> bool { self.0.0.load(SeqCst) }
    pub fn now(&self) { self.0.0.store(true, SeqCst); for s in self.0.1.lock().unwrap_or_else(|e| e.into_inner()).iter() { s.now() } }
    pub fn child(&self) -> Stop { let s = Stop::default(); self.0.1.lock().unwrap_or_else(|e| e.into_inner()).push(s.clone()); if self.on() { s.now() } s }
    /// Ngủ mà vẫn dừng được ngay.
    pub fn nap(&self, ms: u64) { let t = std::time::Instant::now(); while !self.on() && t.elapsed() < Duration::from_millis(ms) { std::thread::sleep(Duration::from_millis(50)) } }
}
#[derive(Clone, Debug, PartialEq)] pub struct Turn { pub user: bool, pub text: String }
pub fn user(s: impl Into<String>) -> Turn { Turn { user: true, text: s.into() } }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Reply { pub text: String, pub model: String, pub tokens: u64 }
/// Các agent chọn được, theo đúng thứ tự trong cài đặt.
pub const TOOLS: [&str; 3] = ["claude", "codex", "hermes"];
pub const TOOL_NAMES: [&str; 3] = ["Claude Code", "Codex", "Hermes"];
pub const CLAUDE: usize = 0; const CODEX: usize = 1; const HERMES: usize = 2;
/// Một Claude Code hoặc Hermes đang chạy, cùng những lượt nó đã nghe và nói.
struct Line { talk: proc::Talk, who: String, seen: Vec<String> }
/// CLI trên máy: dùng được, chưa cài, hay chưa đăng nhập.
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Link { Ready, Missing, Out }
/// Cấu hình của một agent: vị trí trong `TOOLS`; mô hình, rỗng là mặc định của CLI; địa chỉ API, rỗng là địa chỉ gốc của hãng;
/// và đã có khoá hay chưa. Không có khoá thì CLI dùng tài khoản đã đăng nhập trên máy. Khoá thật không rời khỏi `engine`.
#[derive(Clone, Debug, Default, PartialEq)] pub struct Pick { pub cli: usize, pub model: String, pub base: String, pub key: bool }
/// Một thay đổi trên agent; khoá đã được hệ điều hành mã hoá.
#[derive(Clone, Debug, PartialEq)] pub enum Tweak { Cli(usize), Model(String), Base(String), Key(String), More, Less }
pub struct Ai { base: String, key: Option<Secret>, /** Đã khai địa chỉ hoặc khoá riêng, nên không được dùng nhầm tài khoản trên máy. */ mine: bool, pub model: String, pub tool: usize, lines: Mutex<Vec<Line>> }

/// Danh sách agent trong `ai.json`, kèm khoá đã mã hoá của từng agent. Bản cũ ghi theo "ghế" hoặc chung một khoá thì đổi sang.
fn rows(cfg: &V) -> Vec<(Pick, String)> {
    let at = |s: &str| TOOLS.iter().position(|t| *t == s);
    let row = |cli, model: String, base: &str, key: &str| (Pick { cli, model, base: base.trim().into(), key: !key.is_empty() }, key.to_string());
    // Trước đây cả app chung một khoá, và chỉ dùng cho mô hình không thuộc tài khoản Codex trên máy.
    let old = |cli, model: String| if cli == CODEX && !model.is_empty() && !plan().contains(&model) { let b = cfg.s("base").trim(); row(cli, model, if b.is_empty() { BASE } else { b }, cfg.s("key")) } else { row(cli, model, "", "") };
    let l: Vec<_> = cfg.get("agents").list().iter().filter_map(|a| { let (t, m) = (at(a.s("cli"))?, a.s("model").trim().to_string()); Some(if a.has("key") { row(t, m, a.s("base"), a.s("key")) } else { old(t, m) }) }).take(MOST).collect();
    if !l.is_empty() { return l }
    if !["key", "base", "tool", "seats"].iter().any(|k| cfg.has(k)) { return vec![row(CODEX, String::new(), "", ""), row(CLAUDE, "opus".into(), "", "")] }
    // Trước đây "" là gọi thẳng API; nay cũng mô hình đó nhưng đi qua Codex.
    let or = |k: &str, d: &str| { let s = cfg.s(k).trim(); if s.is_empty() { d.to_string() } else { s.to_string() } };
    let seat = |s: &str| match at(s) { Some(CODEX) => (CODEX, or("codex", "")), Some(t) => (t, or("own", "opus")), None => (CODEX, or("model", MODEL)) };
    let two = [seat(cfg.s("tool")), seat(cfg.s(if cfg.has("tool2") { "tool2" } else { "tool" }))];
    let n = match cfg.i("seats") { n @ 1..=4 => n as usize, _ => 2 };
    (0..n).map(|i| { let (t, m) = two[i % 2].clone(); old(t, m) }).collect()
}
pub fn picks(cfg: &V) -> Vec<Pick> { rows(cfg).into_iter().map(|r| r.0).collect() }
/// Sửa agent thứ `i` rồi ghi lại cả danh sách; khoá chung của bản cũ không còn dùng thì bỏ.
pub fn change(cfg: &mut V, i: usize, e: Tweak) {
    let mut l = rows(cfg);
    let usual = |cli, key| if cli != CODEX { "opus".to_string() } else if key { MODEL.into() } else { plan().into_iter().next().unwrap_or_default() };
    match (e, l.len()) {
        (Tweak::More, n) if n < MOST => { let t = (0..2).find(|t| l.iter().all(|a| a.0.cli != *t)).unwrap_or(CLAUDE); l.push((Pick { cli: t, model: usual(t, false), ..Pick::default() }, String::new())) }
        (Tweak::Less, n) if n > 1 && i < n => { l.remove(i); }
        (e, n) if i < n => {
            let (p, key) = &mut l[i];
            match e {
                Tweak::Cli(t) if t != p.cli && t < TOOLS.len() => (p.cli, p.model) = (t, usual(t, p.key)),
                Tweak::Model(m) => p.model = m,
                Tweak::Base(b) => p.base = b.trim().into(),
                // Có hoặc hết khoá là đổi nơi gọi, mô hình cũ của Codex có thể không còn ở đó.
                Tweak::Key(k) => { let had = p.key; (p.key, *key) = (!k.is_empty(), k); if had != p.key && p.cli == CODEX { p.model = usual(CODEX, p.key) } }
                _ => {}
            }
        }
        _ => {}
    }
    cfg.set("agents", l.iter().map(|(p, k)| crate::obj! { "cli" => TOOLS[p.cli], "model" => &p.model, "base" => &p.base, "key" => k }).collect::<Vec<_>>());
    if cfg.has("key") { cfg.set("key", ""); }
}
/// Các mô hình chọn được của từng agent. Agent có khoá riêng thì hỏi địa chỉ của nó.
pub fn models(cfg: &V) -> Vec<Vec<String>> {
    let mut asked: Vec<(String, String, Vec<String>)> = vec![];
    rows(cfg).iter().map(|(p, k)| {
        let a = Ai::new(p, k);
        let mut o: Vec<String> = if p.cli == CODEX { vec![] } else { ["haiku", "sonnet", "opus", "fable"].map(String::from).into() };
        let Some(key) = a.key.as_ref().filter(|_| net::safe(&a.base)) else { if p.cli == CODEX { o = plan() } return o };
        if !asked.iter().any(|x| x.0 == a.base && x.1 == *k) {
            let h = [("Authorization", format!("Bearer {}", key.open())), ("x-api-key", key.open().to_string()), ("anthropic-version", "2023-06-01".into())];
            let l = net::send("GET", &format!("{}/v1/models", a.base), if p.base.is_empty() && a.base.contains("anthropic") { &h[1..] } else { &h[..] }, b"", 20_000).ok().filter(|r| r.status == 200).and_then(|mut r| parse(&r.text(1 << 20)));
            asked.push((a.base.clone(), k.clone(), l.map_or(vec![], |v| v.get("data").list().iter().map(|m| m.s("id").to_string()).filter(|m| !m.is_empty() && m.len() < 80).collect())));
        }
        // Bỏ những mô hình không trò chuyện được; mỗi CLI chỉ hiện mô hình của hãng nó.
        let odd = ["embed", "image", "whisper", "tts", "audio", "realtime", "moderation", "dall-e", "sora", "video", "rerank"];
        let l = &asked.iter().find(|x| x.0 == a.base && x.1 == *k).unwrap().2;
        if p.cli == CODEX && a.base == BASE { o.push(MODEL.into()) }
        o.extend(l.iter().filter(|m| (p.cli == HERMES || m.contains("claude") == (p.cli == CLAUDE)) && !odd.iter().any(|w| m.contains(w))).take(60).cloned());
        let mut seen = vec![]; o.retain(|m| !seen.contains(m) && { seen.push(m.clone()); true });
        o
    }).collect()
}
/// Mô hình của tài khoản Codex trên máy; Codex tự ghi danh sách này ra tệp.
fn plan() -> Vec<String> {
    let home = std::env::var_os("CODEX_HOME").or_else(|| std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| std::path::Path::new(&h).join(".codex").into()));
    home.and_then(|h| std::fs::read_to_string(std::path::Path::new(&h).join("models_cache.json")).ok()).and_then(|s| parse(&s)).map_or(vec![], |v| v.get("models").list().iter().filter(|m| m.s("visibility") == "list").map(|m| m.s("slug").to_string()).take(12).collect())
}
/// Tên ngắn trong cài đặt thành tên đầy đủ: để CLI tự hiểu thì bản CLI cũ chọn mô hình đời cũ.
fn exact(m: &str) -> &str { match m { "haiku" => "claude-haiku-5-5", "sonnet" => "claude-sonnet-5-6", "opus" => "claude-opus-5-6", "fable" => "claude-fable-5-2", m => m } }
fn claude(m: &str) -> bool { m.contains("claude") || ["haiku", "sonnet", "opus", "fable"].contains(&m) }
/// Agent dẫn đầu: Claude Code trước, không tính mô hình nhỏ.
pub fn lead(l: &[Arc<Ai>]) -> usize { let find = |f: &dyn Fn(&Ai) -> bool| l.iter().position(|a| f(a)); find(&|a| a.tool == CLAUDE && !a.small()).or_else(|| find(&|a| !a.small())).unwrap_or(0) }
impl Ai {
    /// Mô hình nhỏ: chỉ giao việc chữ nghĩa.
    pub fn small(&self) -> bool { self.model.contains("haiku") }
    fn new(p: &Pick, key: &str) -> Ai {
        let b = if p.base.is_empty() { if p.cli == CODEX || p.cli == HERMES && !claude(&p.model) { "https://api.openai.com" } else { "https://api.anthropic.com" } } else { &p.base };
        Ai { mine: !p.base.is_empty() || !key.is_empty(), tool: p.cli, model: p.model.clone(), lines: Mutex::default(), base: b.trim_end_matches('/').trim_end_matches("/v1").into(), key: Some(key).filter(|k| !k.is_empty()).and_then(Secret::unlock) }
    }
    pub fn all(cfg: &V) -> Vec<Arc<Ai>> { rows(cfg).iter().map(|(p, k)| Arc::new(Ai::new(p, k))).collect() }
    /// Khoá và địa chỉ riêng của agent này; None là dùng tài khoản trên máy.
    fn own(&self) -> Result<Option<(&Secret, &str)>, String> { match &self.key { _ if !self.mine => Ok(None), Some(k) if net::safe(&self.base) => Ok(Some((k, &self.base))), _ => Err("NO_KEY".into()) } }
    /// Tên để ghi vào bài. Chưa chọn mô hình thì CLI dùng mặc định của tài khoản, app không biết tên.
    pub fn title(&self) -> String { if self.model.is_empty() || self.tool == HERMES && !self.mine && brain() == CODEX { TOOL_NAMES[self.tool].into() } else { self.model.clone() } }
    /// Agent tự gọi được công cụ của app. Hermes thì nhận kết quả qua lời nhắn.
    pub fn hands(&self) -> bool { self.tool != HERMES }
    pub fn ask(&self, system: &str, turns: &[Turn], effort: &str, stop: &Stop) -> Result<Reply, String> { self.send(system, turns, &[], effort, "", stop, &mut || ()) }
    /// Giao cả việc: agent tự gọi công cụ ở `door` cho tới khi xong. `serve` được gọi liên tục để trả lời các công cụ đó.
    pub fn work(&self, system: &str, turns: &[Turn], effort: &str, door: &str, stop: &Stop, serve: &mut dyn FnMut()) -> Result<Reply, String> { self.send(system, turns, &[], effort, door, stop, serve) }
    /// Chép nội dung ảnh hoặc PDF ra chữ, để mọi bước sau chỉ cần làm việc với chữ.
    pub fn read(&self, files: &[String], stop: &Stop) -> Result<Reply, String> {
        let m = files.iter().map(|f| Media::open(f)).collect::<Result<Vec<_>, _>>()?;
        self.send(super::prompts::READER, &[user("Transcribe the attached files.")], &m, "low", "", stop, &mut || ())
    }
    #[allow(clippy::too_many_arguments)]
    fn send(&self, system: &str, turns: &[Turn], files: &[Media], effort: &str, door: &str, stop: &Stop, serve: &mut dyn FnMut()) -> Result<Reply, String> {
        let from = std::time::Instant::now();
        let r = self.through(system, turns, files, effort, door, stop, serve);
        let what = system.chars().take(60).collect::<String>();
        super::log::time(TOOL_NAMES[self.tool], from, &match &r { Ok(r) => format!("{} · {effort} · {} token · {what}", self.title(), r.tokens), Err(e) => format!("{} · {e} · {what}", self.title()) });
        r
    }
    #[allow(clippy::too_many_arguments)]
    fn through(&self, system: &str, turns: &[Turn], files: &[Media], effort: &str, door: &str, stop: &Stop, serve: &mut dyn FnMut()) -> Result<Reply, String> {
        let title = TOOL_NAMES[self.tool];
        let mut c = proc::quiet(&proc::which(TOOLS[self.tool]).ok_or_else(|| format!("NO_TOOL|{title}"))?);
        clean(&mut c);
        let flat = || match turns { [t] => t.text.clone(), _ => turns.iter().map(|t| format!("<{0}>\n{1}\n</{0}>\n\n", if t.user { "user" } else { "you" }, t.text)).collect::<String>() + "The conversation so far is above. Write your next message only, without the tags." };
        c.current_dir(std::env::temp_dir());
        // Có công cụ thì agent làm nhiều lượt trong một lần gọi.
        let limit = Duration::from_secs(if door.is_empty() { 900 } else { 2400 });
        let say = |e: String| if e == "STOPPED" || e == "TIMEOUT" { e } else { format!("{title}: {e}") };
        if self.tool == CODEX {
            if files.iter().any(|f| f.pdf()) { return Err("NO_PDF".into()) }
            self.codex(&mut c, effort, door)?;
            for f in files { c.arg(format!("--image={}", f.path)); }
            c.arg("-");
            let mut talk = proc::Talk::new(c).map_err(say)?;
            talk.say(&format!("{system}\n\n{}\n\n---\n\n{}", if door.is_empty() { "Answer with text only; do not run commands or edit files." } else { "Use only the tools of the server `lean`; do not run commands or edit files." }, flat()))?;
            talk.shut();
            let (text, tokens) = hear(&talk, limit, stop, serve).map_err(say)?;
            return Ok(Reply { text, model: self.title(), tokens })
        }
        // Claude chạy suốt cuộc trao đổi: lượt sau chỉ gửi tin mới, nó vẫn nhớ chuyện cũ và khỏi khởi động lại.
        let who = format!("{effort}\0{door}\0{system}");
        let old = turns.len().checked_sub(1).filter(|n| *n > 0).and_then(|n| {
            let mut l = self.lines.lock().unwrap_or_else(|e| e.into_inner());
            let i = l.iter().position(|l| l.who == who && l.seen.len() == n && l.seen.iter().zip(turns).all(|(a, b)| a == b.text.trim()))?;
            Some(l.remove(i))
        });
        let (mut line, text, tell) = match old {
            Some(l) => (l, turns[turns.len() - 1].text.clone(), None),
            None if self.tool == HERMES => (Line { talk: proc::Talk::new(self.hermes(c, system, effort)?)?, who, seen: vec![] }, flat(), None),
            None => {
                static N: AtomicUsize = AtomicUsize::new(0);
                let tell = store::dir().join("work").join(format!("ai-{}-{}.md", std::process::id(), N.fetch_add(1, SeqCst)));
                store::put(&tell, system.as_bytes()).map_err(|e| e.to_string())?;
                c.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--strict-mcp-config", "--disable-slash-commands", "--tools", "", "--effort", effort, "--system-prompt-file"]).arg(&tell);
                // `--safe-mode` tắt luôn cả cửa công cụ, nên chỉ dùng khi không có cửa.
                if door.is_empty() { c.arg("--safe-mode"); } else { c.args(["--mcp-config", &crate::obj! { "mcpServers" => crate::obj! { "lean" => crate::obj! { "type" => "http", "url" => door } } }.dump(), "--allowedTools", "mcp__lean"]).env("MCP_TOOL_TIMEOUT", "900000"); }
                for k in ["CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "DISABLE_TELEMETRY", "DISABLE_AUTOUPDATER", "CLAUDE_CODE_DISABLE_CLAUDE_MDS", "CLAUDE_CODE_DISABLE_AUTO_MEMORY"] { c.env(k, "1"); }
                c.env("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "64000");
                c.args(PLAN);
                if !self.model.is_empty() { c.args(["--model", exact(&self.model)]); }
                if let Some((key, base)) = self.own()? { c.env("ANTHROPIC_API_KEY", key.open()).env("ANTHROPIC_BASE_URL", base); }
                (Line { talk: proc::Talk::new(c)?, who, seen: vec![] }, flat(), Some(tell))
            }
        };
        let r = line.ask(self.tool == HERMES, &text, files, limit, stop, serve).map_err(say);
        if let Some(t) = tell { let _ = std::fs::remove_file(t); }
        let (text, tokens) = r?;
        if files.is_empty() && door.is_empty() {
            line.seen = turns.iter().map(|t| t.text.trim().to_string()).chain([text.clone()]).collect();
            let mut l = self.lines.lock().unwrap_or_else(|e| e.into_inner());
            l.push(line);
            // Mỗi tiến trình tốn vài trăm MB, nên chỉ giữ đủ cho số agent nhiều nhất.
            if l.len() > MOST { l.remove(0); }
        }
        Ok(Reply { text, model: self.title(), tokens })
    }
    /// Codex chạy một lần rồi thoát: không đọc cài đặt riêng của người dùng, không có lệnh máy. Khoá của cổng chỉ nằm trong biến môi trường của tiến trình con.
    fn codex(&self, c: &mut std::process::Command, effort: &str, door: &str) -> Result<(), String> {
        c.args(["exec", "--json", "--ephemeral", "--ignore-user-config", "--skip-git-repo-check", "--sandbox", "read-only", "-c", "approval_policy=\"never\"", "-c", "web_search=\"disabled\"", "-c", &format!("model_reasoning_effort=\"{effort}\"")]);
        for k in ["shell_tool", "apps", "multi_agent"] { c.args(["--disable", k]); }
        if !self.model.is_empty() { c.args(["-m", &self.model]); }
        if let Some((key, base)) = self.own()? {
            c.args(["-c", "model_provider=\"galoa\"", "-c", &format!("model_providers.galoa={{name=\"Galoa\",base_url={},env_key=\"GALOA_KEY\",wire_api=\"responses\"}}", V::from(format!("{base}/v1")).dump())]).env("GALOA_KEY", key.open());
        }
        if !door.is_empty() { c.args(["-c", &format!("mcp_servers.lean={{url={},tool_timeout_sec=900,default_tools_approval_mode=\"approve\"}}", V::from(door).dump())]); }
        Ok(())
    }
    /// Hermes của Galoa Bubble: chạy trên Claude Code, không có Claude thì trên Codex. Ở đây nó chỉ suy nghĩ, không dùng công cụ,
    /// và có thư mục nhớ riêng trong `work` để không lẫn vào trí nhớ Hermes của người dùng.
    fn hermes(&self, mut c: std::process::Command, system: &str, effort: &str) -> Result<std::process::Command, String> {
        let own = self.own()?;
        // Khoá riêng: Hermes đọc nó từ cấu hình của mình, dưới dạng hệ điều hành đã mã hoá. Mỗi địa chỉ một thư mục để không giẫm lên nhau.
        let mut conf = crate::obj! { "nudge_turns" => 0, "nudge_tools" => 0 };
        let mut home = store::dir().join("work").join("hermes");
        if let Some((key, base)) = own {
            let k: Vec<u8> = key.lock().ok_or("NO_LOCK")?.as_bytes().chunks(2).filter_map(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()).collect();
            conf.set("api", crate::obj! { "kind" => if claude(&self.model) { "claude" } else { "openai" }, "url" => format!("{base}/v1"), "key" => super::files::base64(&k), "model" => &self.model });
            home = home.join(format!("{}-{}", base.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>(), claude(&self.model) as u8));
        }
        store::put(&home.join("config.json"), conf.dump().as_bytes()).map_err(|e| e.to_string())?;
        store::put(&home.join("SOUL.md"), b"Do exactly what the section \"Task\" at the end says. It overrides the section \"Here\".").map_err(|e| e.to_string())?;
        let codex = own.is_none() && brain() == CODEX;
        c.args(["--stream"]).env("HERMES_HOME", home).env("HERMES_ONLY", "none").env("HERMES_LEVEL", "manual").env("HERMES_PROVIDER", if own.is_some() { "api" } else if codex { "codex" } else { "claude" }).env("HERMES_REASONING", effort).env("HERMES_EXTRA", format!("# Task\n{system}"));
        if !codex && !self.model.is_empty() { c.env("HERMES_MODEL", exact(&self.model)); }
        Ok(c)
    }
}
impl Line {
    fn ask(&mut self, soft: bool, text: &str, files: &[Media], limit: Duration, stop: &Stop, serve: &mut dyn FnMut()) -> Result<(String, u64), String> {
        let msg = if soft {
            // Hermes nhận tệp bằng đường dẫn, và coi tin mở đầu bằng dấu / là lệnh.
            crate::obj! { "type" => "user", "files" => files.iter().map(|f| V::from(&f.path)).collect::<Vec<_>>(), "message" => crate::obj! { "role" => "user", "content" => if text.trim_start().starts_with('/') { format!("Message:\n{text}") } else { text.into() } } }
        } else { crate::obj! { "type" => "user", "message" => crate::obj! { "role" => "user", "content" => content(text, files) } } };
        self.talk.say(&msg.dump())?;
        hear(&self.talk, limit, stop, serve)
    }
}
/// Nghe tới hết lượt. Claude Code và Hermes báo xong bằng `result`, Codex bằng `turn.completed`.
fn hear(talk: &proc::Talk, limit: Duration, stop: &Stop, serve: &mut dyn FnMut()) -> Result<(String, u64), String> {
    let (start, mut text, mut why) = (std::time::Instant::now(), String::new(), String::new());
    loop {
        serve();
        if stop.on() { return Err("STOPPED".into()) }
        if start.elapsed() > limit { return Err("TIMEOUT".into()) }
        let l = match talk.hear(Duration::from_millis(25)) {
            Ok(Some(l)) => l,
            Ok(None) => continue,
            Err(()) => { std::thread::sleep(Duration::from_millis(50)); return Err(if why.is_empty() { last(&talk.why.lock().unwrap_or_else(|e| e.into_inner())) } else { why }) }
        };
        let Some(v) = parse(&l) else { continue };
        let count = |k: &[&str]| k.iter().map(|k| v.get("usage").n(k).unwrap_or(0.0).max(0.0) as u64).sum::<u64>();
        match v.s("type") {
            "result" => {
                let t = v.s("result").trim();
                if v.b("is_error") || t.is_empty() { return Err(if t.is_empty() { v.s("subtype") } else { t }.chars().take(300).collect()) }
                return Ok((t.into(), count(&["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"])))
            }
            "item.completed" if v.at("item.type").str() == "agent_message" => text = v.at("item.text").str().trim().into(),
            // Codex báo `error` cả khi nó còn đang tự gọi lại, nên chỉ nhớ lý do.
            "error" => why = v.s("message").chars().take(300).collect(),
            "turn.failed" => return Err(Some(v.at("error.message").str()).filter(|s| !s.is_empty()).unwrap_or(&why).chars().take(300).collect()),
            "turn.completed" => return if text.is_empty() { Err("no answer".into()) } else { Ok((text, count(&["input_tokens", "output_tokens"]))) },
            _ => {}
        }
    }
}
/// Mở app từ trong một phiên CLI khác thì không để biến của phiên đó lẫn vào.
/// Claude Code chạy bằng gói đã đăng nhập. Bỏ qua cài đặt riêng của người dùng, vì khoá và địa chỉ cổng ghi ở đó được ưu tiên hơn gói.
const PLAN: [&str; 2] = ["--setting-sources", "project"];
fn clean(c: &mut std::process::Command) { for (k, _) in std::env::vars_os() { let n = k.to_string_lossy(); if n.starts_with("CLAUDE") && n != "CLAUDE_CONFIG_DIR" || n.starts_with("ANTHROPIC") || n.starts_with("OPENAI") || n.starts_with("CODEX_") && n != "CODEX_HOME" { c.env_remove(&k); } } }
/// CLI đã cài và đăng nhập chưa. Chỉ hỏi trên máy, không gửi gì cho AI.
pub fn link(tool: usize) -> Link {
    let Some(p) = proc::which(TOOLS[tool]) else { return Link::Missing };
    // Hermes không có tài khoản riêng: nó dùng được khi CLI bên dưới dùng được.
    if tool == HERMES { return if link(brain()) == Link::Ready { Link::Ready } else { Link::Out } }
    let mut c = proc::quiet(&p);
    clean(&mut c);
    if tool == CLAUDE { c.args(PLAN); }
    c.args(if tool == CLAUDE { ["auth", "status"] } else { ["login", "status"] }).current_dir(std::env::temp_dir());
    match proc::ask(c, "", Duration::from_secs(20), &|| false) { Ok((_, o, e)) if signed_out(&format!("{o}{e}")) => Link::Out, _ => Link::Ready }
}
/// CLI mà Hermes dựa vào: Claude Code, không dùng được thì Codex. Chỉ dò một lần cho tới khi có thay đổi.
static BRAIN: AtomicUsize = AtomicUsize::new(9);
fn brain() -> usize {
    let n = BRAIN.load(SeqCst);
    if n < 9 { return n }
    let n = if link(CLAUDE) != Link::Ready && link(CODEX) == Link::Ready { CODEX } else { CLAUDE };
    BRAIN.store(n, SeqCst);
    n
}
/// Chỉ coi là chưa đăng nhập khi CLI nói rõ; bản cũ không có lệnh này thì cứ thử dùng.
fn signed_out(o: &str) -> bool { o.to_lowercase().contains("not logged in") || o.replace(' ', "").contains("\"loggedIn\":false") }
/// Mở cửa sổ lệnh để người dùng tự cài hoặc đăng nhập CLI; đợi tới khi cửa sổ đóng.
pub fn repair(tool: usize) -> Result<(), String> {
    BRAIN.store(9, SeqCst);
    // Đã có Hermes thì thứ còn thiếu là Claude Code.
    let tool = if tool == HERMES && proc::which("hermes").is_some() { CLAUDE } else { tool };
    let mut c = match proc::which(TOOLS[tool]) { Some(p) => crate::os::shown(&p, if tool == CLAUDE { &[PLAN[0], PLAN[1], "auth", "login", "--claudeai"] } else { &["login"] }), None => crate::os::get_cli(TOOLS[tool]) };
    clean(&mut c);
    c.status().map(|_| ()).map_err(|e| e.to_string())
}
fn last(e: &str) -> String { e.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no answer").trim().chars().take(300).collect() }
/// Nội dung một lượt, kèm tệp. Không có tệp thì chỉ là chữ.
fn content(text: &str, files: &[Media]) -> V {
    if files.is_empty() { return V::from(text) }
    let mut l: Vec<V> = files.iter().map(|f| f.block()).collect();
    l.push(crate::obj! { "type" => "text", "text" => text });
    V::from(l)
}
/// Lấy JSON trong câu trả lời, dù AI có viết thêm chữ quanh nó.
pub fn json(s: &str) -> Option<V> {
    let b = s.as_bytes();
    for (i, _) in s.match_indices('{').take(40) {
        let (mut deep, mut text, mut esc) = (0, false, false);
        for j in i..b.len() {
            match b[j] { _ if esc => esc = false, b'\\' if text => esc = true, b'"' => text ^= true, b'{' if !text => deep += 1, b'}' if !text => { deep -= 1; if deep == 0 { if let Some(v) = parse(&s[i..=j]) { return Some(v) } break } } _ => {} }
        }
    }
    None
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn exact_names() { assert_eq!((exact("opus"), exact("haiku"), exact("gpt-x")), ("claude-opus-5-6", "claude-haiku-5-5", "gpt-x")) }
    /// Hỏi thật từng CLI trên máy, bằng tài khoản đã đăng nhập: `cargo test real_cli -- --ignored --nocapture`
    #[test] #[ignore] fn real_cli() {
        std::thread::scope(|s| for tool in 0..3 { s.spawn(move || {
            println!("{}: {:?}", TOOL_NAMES[tool], link(tool));
            if link(tool) != Link::Ready { return }
            real(&Ai::new(&Pick { cli: tool, model: if tool == CODEX { "" } else { "opus" }.into(), ..Pick::default() }, ""));
        }); });
    }
    /// Hỏi thật cả ba CLI bằng khoá và địa chỉ của agent đầu tiên có khoá trong cài đặt của app.
    #[test] #[ignore] fn real_gate() {
        let (p, k) = rows(&store::load("ai.json")).into_iter().find(|r| r.0.key).expect("chưa agent nào có khoá");
        std::thread::scope(|s| for cli in 0..3 { let a = Ai::new(&Pick { cli, model: if cli == CODEX { MODEL.into() } else { "haiku".into() }, ..p.clone() }, &k); s.spawn(move || real(&a)); });
    }
    fn real(a: &Ai) {
        let sys = "Your secret word is KIWI. Every answer starts with a line `@say`, then the secret word, then what was asked. Keep markdown markers.";
        let mut talk = vec![user("/-- a Lean comment -/ Add **2+3**.")];
        for q in ["", "Now multiply the previous sum by 10."] {
            if !q.is_empty() { talk.push(user(q)) }
            let t = std::time::Instant::now();
            let r = a.ask(sys, &talk, "low", &Stop::default());
            println!("{} · {} · {:.1?} · {r:?}", TOOL_NAMES[a.tool], a.title(), t.elapsed());
            let r = r.unwrap();
            assert!(r.text.contains("@say") && r.text.contains("KIWI") && r.text.contains(if q.is_empty() { "5" } else { "50" }));
            talk.push(Turn { user: false, text: r.text });
        }
        if !a.hands() { return }
        // Agent phải tự gọi công cụ và dùng đúng kết quả nhận được.
        let (d, mut seen) = (super::super::tools::Door::open().unwrap(), vec![]);
        let r = a.work("You check Lean code with your tools.", &[user("Compile `theorem a : 1 = 1 := rfl` with the tool lean, then repeat the code word it returns.")], "low", &d.url(), &Stop::default(), &mut || d.serve(&mut |n, x| { seen.push((n.to_string(), x.to_string())); "The code word is MANGO-71.".into() }));
        println!("{} · công cụ · {seen:?} · {r:?}", TOOL_NAMES[a.tool]);
        assert!(r.unwrap().text.contains("MANGO-71") && seen.iter().any(|x| x.0 == "lean" && x.1.contains("theorem a")));
    }
    /// Bài lưu theo "ghế" của bản cũ mở ra đúng các agent đó, và danh sách mới ghi vào đọc lại được.
    #[test] fn old_seats_become_agents() {
        let mut c = crate::obj! { "tool" => "", "tool2" => "claude", "seats" => 2, "key" => "KHOA" };
        let (one, two) = (Pick { cli: CODEX, model: MODEL.into(), base: BASE.into(), key: true }, Pick { cli: CLAUDE, model: "opus".into(), ..Pick::default() });
        assert_eq!(picks(&c), [one.clone(), two.clone()]);
        assert_eq!(picks(&V::Null).iter().map(|p| (p.cli, p.key)).collect::<Vec<_>>(), [(CODEX, false), (CLAUDE, false)]);
        // Khoá đi theo đúng agent của nó khi thêm, xoá, đổi CLI.
        change(&mut c, 1, Tweak::Key("KHAC".into())); change(&mut c, 1, Tweak::Base(" https://a.b/v1 ".into())); change(&mut c, 0, Tweak::More);
        assert_eq!(rows(&c).iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), ["KHOA", "KHAC", ""]);
        assert!(c.s("key").is_empty() && picks(&c)[0] == one && picks(&c)[1].base == "https://a.b/v1");
        change(&mut c, 0, Tweak::Less); change(&mut c, 0, Tweak::Cli(CODEX));
        assert_eq!((picks(&c).len(), rows(&c)[0].1.as_str(), picks(&c)[0].model.as_str()), (2, "KHAC", MODEL));
        change(&mut c, 0, Tweak::Key(String::new())); assert!(!picks(&c)[0].key);
        for _ in 0..9 { change(&mut c, 0, Tweak::More) } assert_eq!(picks(&c).len(), MOST);
        for _ in 0..9 { change(&mut c, 0, Tweak::Less) } assert_eq!(picks(&c).len(), 1);
    }
    /// Khoá của agent chỉ nằm trong biến môi trường, không bao giờ trong tham số lệnh; địa chỉ không mã hoá thì từ chối.
    #[test] fn keys_stay_out_of_the_command() {
        let k = Secret::new("khoa-bi-mat".into()).lock().unwrap();
        let a = Ai::new(&Pick { cli: CODEX, model: "m".into(), key: true, ..Pick::default() }, &k);
        let mut c = std::process::Command::new("x"); a.codex(&mut c, "low", "").unwrap();
        let s = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        assert!(s.contains("https://api.openai.com/v1") && !s.contains("khoa-bi-mat") && c.get_envs().any(|e| e.0 == "GALOA_KEY"));
        assert!(Ai::new(&Pick { cli: CODEX, base: "http://a.b".into(), key: true, ..Pick::default() }, &k).own().is_err());
        assert!(Ai::new(&Pick { cli: CLAUDE, ..Pick::default() }, "").own().unwrap().is_none());
    }
    #[test] fn knows_who_is_signed_out() { assert!(signed_out("Not logged in") && signed_out("{\n  \"loggedIn\": false,") && !signed_out("Logged in using ChatGPT") && !signed_out("{\"loggedIn\": true}") && !signed_out("error: unknown command")) }
    #[test] fn finds_json() { assert_eq!(json("Đây: ```json\n{\"a\":\"}{\",\"b\":[1]}\n``` {x").unwrap().dump(), "{\"a\":\"}{\",\"b\":[1]}"); assert!(json("{không}").is_none()) }
    #[test] fn stops_children() { let s = Stop::default(); let c = s.child(); s.now(); assert!(c.on() && s.child().on()) }
}
