use super::{files::Media, json::{parse, V}, net, proc, store::{self, Secret}};
use std::{sync::{atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}, Arc, Mutex}, time::Duration};

pub const BASE: &str = "https://1gw.gwai.cloud";
pub const MODEL: &str = "gpt-6.3-astra";
pub const MOST: usize = 4;
const LINES: usize = 8;
const WAITS: [u64; 7] = [2, 5, 15, 30, 60, 120, 240];
pub fn passing(e: &str) -> bool { let e = e.to_lowercase(); ["overloaded", "rate limit", "rate_limit", "too many requests", " 429", " 500", " 502", " 503", " 504", " 529", "internal server error", "connection", "network", "socket", "econnreset", "fetch failed", "stream disconnected", "no answer"].iter().any(|w| e.contains(w)) }
pub fn pause(e: &str, n: usize, stop: &Stop) -> bool {
    let Some(s) = WAITS.get(n).filter(|_| passing(e)) else { return false };
    super::log::add("AI", &format!("{e} · again in {s} s"));
    let until = std::time::Instant::now() + Duration::from_secs(if cfg!(test) { 0 } else { *s });
    while std::time::Instant::now() < until { if stop.on() { return false } std::thread::sleep(Duration::from_millis(100)) }
    !stop.on()
}

#[derive(Clone, Default)] pub struct Stop(Arc<(AtomicBool, Mutex<Vec<Stop>>)>);
impl Stop {
    pub fn on(&self) -> bool { self.0.0.load(SeqCst) }
    pub fn now(&self) { self.0.0.store(true, SeqCst); for s in self.0.1.lock().unwrap_or_else(|e| e.into_inner()).iter() { s.now() } }
    pub fn child(&self) -> Stop { let s = Stop::default(); self.0.1.lock().unwrap_or_else(|e| e.into_inner()).push(s.clone()); if self.on() { s.now() } s }
    pub fn nap(&self, ms: u64) { let t = std::time::Instant::now(); while !self.on() && t.elapsed() < Duration::from_millis(ms) { std::thread::sleep(Duration::from_millis(50)) } }
}
#[derive(Clone, Debug, PartialEq)] pub struct Turn { pub user: bool, pub text: String }
const DRAFT: usize = 40_000;
thread_local! { static NOTES: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }
pub fn draft() -> String { let s = NOTES.take(); let n = s.chars().count(); s.chars().skip(n.saturating_sub(DRAFT)).collect::<String>().trim().into() }
fn jot(v: &V) { let d = v.at("event.delta"); let s = match d.s("type") { "text_delta" => d.s("text"), "thinking_delta" => d.s("thinking"), _ => return }; NOTES.with_borrow_mut(|n| n.push_str(s)) }
thread_local! { static USED: std::cell::Cell<(Used, Used)> = const { std::cell::Cell::new((Used::NONE, Used::NONE)) }; }
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Used { pub fresh: u64, pub wrote: u64, pub cached: u64, pub out: u64 }
impl Used {
    const NONE: Used = Used { fresh: 0, wrote: 0, cached: 0, out: 0 };
    pub fn all(&self) -> u64 { self.fresh + self.wrote + self.cached + self.out }
    pub fn plus(self, b: Used) -> Used { Used { fresh: self.fresh + b.fresh, wrote: self.wrote + b.wrote, cached: self.cached + b.cached, out: self.out + b.out } }
    pub fn say(&self) -> String { if self.all() == 0 { "0 tokens".into() } else { format!("{} tokens ({} input, {} cache write, {} cache read, {} output)", self.all(), self.fresh, self.wrote, self.cached, self.out) } }
    pub fn dump(&self) -> V { crate::obj! { "input" => self.fresh as f64, "cache_write" => self.wrote as f64, "cache_read" => self.cached as f64, "output" => self.out as f64 } }
    pub fn load(v: &V) -> Used { let n = |k: &str| v.n(k).unwrap_or(0.0).max(0.0) as u64; Used { fresh: n("input"), wrote: n("cache_write"), cached: n("cache_read"), out: n("output") } }
}
fn usage(u: &V) -> Used {
    let n = |k: &str| u.n(k).unwrap_or(0.0).max(0.0) as u64;
    let part = n("cached_input_tokens").min(n("input_tokens"));
    Used { fresh: n("input_tokens") - part, wrote: n("cache_creation_input_tokens"), cached: n("cache_read_input_tokens") + part, out: n("output_tokens") }
}
fn meter(v: &V) {
    let (all, now) = USED.get();
    match v.at("event.type").str() {
        "message_start" => USED.set((all.plus(now), usage(v.at("event.message.usage")))),
        "message_delta" => { let u = v.at("event.usage"); USED.set((all.plus(if u.has("input_tokens") { usage(u) } else { now.plus(usage(u)) }), Used::NONE)) }
        _ => {}
    }
}
#[derive(Default)] struct Parts { kept: String, now: String }
impl Parts {
    fn hear(&mut self, v: &V) {
        match v.at("event.type").str() {
            "message_start" => self.now.clear(),
            "content_block_delta" if v.at("event.delta.type").str() == "text_delta" => self.now.push_str(v.at("event.delta.text").str()),
            "message_delta" if v.at("event.delta.stop_reason").str() == "max_tokens" => self.kept += &std::mem::take(&mut self.now),
            "message_delta" if v.at("event.delta.stop_reason").str() == "tool_use" => self.kept.clear(),
            _ => {}
        }
    }
    fn whole(&self, last: &str) -> String { if self.kept.is_empty() { last.trim().into() } else { format!("{}{}", self.kept, if self.now.is_empty() { last } else { &self.now }).trim().into() } }
}
fn patience(effort: &str, door: bool) -> Duration { Duration::from_secs(match effort { _ if door => 2400, "high" => 2700, "medium" => 1800, _ => 900 }) }
const WEB: &str = "web";
fn claude_tools(door: &str) -> Vec<String> {
    let l: Vec<String> = match door {
        "" => vec!["--tools".into(), "".into(), "--safe-mode".into()],
        WEB => vec!["--tools".into(), "WebSearch,WebFetch".into(), "--allowedTools".into(), "WebSearch,WebFetch".into(), "--safe-mode".into()],
        _ => vec!["--tools".into(), "".into(), "--mcp-config".into(), crate::obj! { "mcpServers" => crate::obj! { "lean" => crate::obj! { "type" => "http", "url" => door } } }.dump(), "--allowedTools".into(), "mcp__lean".into()],
    };
    l
}
pub fn user(s: impl Into<String>) -> Turn { Turn { user: true, text: s.into() } }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Reply { pub text: String, pub model: String, pub used: Used, pub cost: Option<f64> }
#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Bill { pub tokens: u64, pub used: Used, pub cost: f64, pub unpriced: u64 }
impl Bill {
    fn of(used: Used, cost: Option<f64>) -> Bill { let n = used.all(); Bill { tokens: n, used, cost: cost.unwrap_or(0.0), unpriced: if cost.is_some() { 0 } else { n } } }
    pub fn add(&mut self, b: Bill) { self.tokens += b.tokens; self.used = self.used.plus(b.used); self.cost += b.cost; self.unpriced += b.unpriced }
    pub fn say(&self) -> String {
        if self.tokens == 0 { return "0 tokens".into() }
        let part = if self.unpriced > 0 && self.cost > 0.0 { format!(" · no price for {} of them", self.unpriced) } else { String::new() };
        format!("{} · {}{part}", if self.used.all() == self.tokens { self.used.say() } else { format!("{} tokens", self.tokens) }, if self.cost > 0.0 { format!("about ${:.4}", self.cost) } else { "price unknown".into() })
    }
}
pub const TOOLS: [&str; 3] = ["claude", "codex", "hermes"];
pub const TOOL_NAMES: [&str; 3] = ["Claude Code", "Codex", "Hermes"];
pub const CLAUDE: usize = 0; const CODEX: usize = 1; const HERMES: usize = 2;
struct Line { talk: proc::Talk, who: String, seen: Vec<String>, paid: f64 }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Link { Ready, Missing, Out }
#[derive(Clone, Debug, Default, PartialEq)] pub struct Pick { pub cli: usize, pub model: String, pub base: String, pub key: bool }
#[derive(Clone, Debug, PartialEq)] pub enum Tweak { Cli(usize), Model(String), Base(String), Key(String), More, Less }
pub struct Ai { base: String, key: Option<Secret>, mine: bool, pub model: String, pub tool: usize, lines: Mutex<Vec<Line>>, bill: Mutex<Bill> }

fn rows(cfg: &V) -> Vec<(Pick, String)> {
    let at = |s: &str| TOOLS.iter().position(|t| *t == s);
    let row = |cli, model: String, base: &str, key: &str| (Pick { cli, model, base: base.trim().into(), key: !key.is_empty() }, key.to_string());
    let old = |cli, model: String| if cli == CODEX && !model.is_empty() && !plan().contains(&model) { let b = cfg.s("base").trim(); row(cli, model, if b.is_empty() { BASE } else { b }, cfg.s("key")) } else { row(cli, model, "", "") };
    let l: Vec<_> = cfg.get("agents").list().iter().filter_map(|a| { let (t, m) = (at(a.s("cli"))?, a.s("model").trim().to_string()); Some(if a.has("key") { row(t, m, a.s("base"), a.s("key")) } else { old(t, m) }) }).take(MOST).collect();
    if !l.is_empty() { return l }
    if !["key", "base", "tool", "seats"].iter().any(|k| cfg.has(k)) { return vec![row(CLAUDE, "opus".into(), "", "")] }
    let or = |k: &str, d: &str| { let s = cfg.s(k).trim(); if s.is_empty() { d.to_string() } else { s.to_string() } };
    let seat = |s: &str| match at(s) { Some(CODEX) => (CODEX, or("codex", "")), Some(t) => (t, or("own", "opus")), None => (CODEX, or("model", MODEL)) };
    let two = [seat(cfg.s("tool")), seat(cfg.s(if cfg.has("tool2") { "tool2" } else { "tool" }))];
    let n = match cfg.i("seats") { n @ 1..=4 => n as usize, _ => 2 };
    (0..n).map(|i| { let (t, m) = two[i % 2].clone(); old(t, m) }).collect()
}
pub fn picks(cfg: &V) -> Vec<Pick> { rows(cfg).into_iter().map(|r| r.0).collect() }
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
                Tweak::Key(k) => { let had = p.key; (p.key, *key) = (!k.is_empty(), k); if had != p.key && p.cli == CODEX { p.model = usual(CODEX, p.key) } }
                _ => {}
            }
        }
        _ => {}
    }
    cfg.set("agents", l.iter().map(|(p, k)| crate::obj! { "cli" => TOOLS[p.cli], "model" => &p.model, "base" => &p.base, "key" => k }).collect::<Vec<_>>());
    if cfg.has("key") { cfg.set("key", ""); }
}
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
        let odd = ["embed", "image", "whisper", "tts", "audio", "realtime", "moderation", "dall-e", "sora", "video", "rerank"];
        let l = &asked.iter().find(|x| x.0 == a.base && x.1 == *k).unwrap().2;
        if p.cli == CODEX && a.base == BASE { o.push(MODEL.into()) }
        o.extend(l.iter().filter(|m| (p.cli == HERMES || m.contains("claude") == (p.cli == CLAUDE)) && !odd.iter().any(|w| m.contains(w))).take(60).cloned());
        let mut seen = vec![]; o.retain(|m| !seen.contains(m) && { seen.push(m.clone()); true });
        o
    }).collect()
}
fn plan() -> Vec<String> {
    let home = std::env::var_os("CODEX_HOME").or_else(|| std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| std::path::Path::new(&h).join(".codex").into()));
    home.and_then(|h| std::fs::read_to_string(std::path::Path::new(&h).join("models_cache.json")).ok()).and_then(|s| parse(&s)).map_or(vec![], |v| v.get("models").list().iter().filter(|m| m.s("visibility") == "list").map(|m| m.s("slug").to_string()).take(12).collect())
}
fn exact(m: &str) -> &str { match m { "haiku" => "claude-haiku-5-5", "sonnet" => "claude-sonnet-5-6", "opus" => "claude-opus-5-6", "fable" => "claude-fable-5-2", m => m } }
fn claude(m: &str) -> bool { m.contains("claude") || ["haiku", "sonnet", "opus", "fable"].contains(&m) }
pub fn polish() -> bool { store::load("ai.json").b("polish") }
pub fn online() -> bool { store::load("ai.json").b("online") }
pub fn lead(l: &[Arc<Ai>]) -> usize { let find = |f: &dyn Fn(&Ai) -> bool| l.iter().position(|a| f(a)); find(&|a| a.tool == CLAUDE && !a.small()).or_else(|| find(&|a| !a.small())).unwrap_or(0) }
impl Ai {
    pub fn small(&self) -> bool { self.model.contains("haiku") }
    fn new(p: &Pick, key: &str) -> Ai {
        let b = if p.base.is_empty() { if p.cli == CODEX || p.cli == HERMES && !claude(&p.model) { "https://api.openai.com" } else { "https://api.anthropic.com" } } else { &p.base };
        Ai { mine: !p.base.is_empty() || !key.is_empty(), tool: p.cli, model: p.model.clone(), lines: Mutex::default(), bill: Mutex::default(), base: b.trim_end_matches('/').trim_end_matches("/v1").into(), key: Some(key).filter(|k| !k.is_empty()).and_then(Secret::unlock) }
    }
    fn little(&self) -> Option<Ai> {
        if self.tool != CLAUDE || self.small() || !self.base.contains("anthropic.com") { return None }
        Some(Ai { mine: self.mine, tool: self.tool, model: "haiku".into(), lines: Mutex::default(), bill: Mutex::default(), base: self.base.clone(), key: self.key.as_ref().map(|k| Secret::new(k.open().into())) })
    }
    pub fn clerks(mut l: Vec<Arc<Ai>>) -> Vec<Arc<Ai>> { if !l.iter().any(|a| a.small()) { if let Some(a) = l.iter().find_map(|a| a.little()) { l.insert(0, Arc::new(a)) } } l }
    pub fn all(cfg: &V) -> Vec<Arc<Ai>> { rows(cfg).iter().map(|(p, k)| Arc::new(Ai::new(p, k))).collect() }
    fn own(&self) -> Result<Option<(&Secret, &str)>, String> { match &self.key { _ if !self.mine => Ok(None), Some(k) if net::safe(&self.base) => Ok(Some((k, &self.base))), _ => Err("NO_KEY".into()) } }
    pub fn title(&self) -> String { if self.model.is_empty() || self.tool == HERMES && !self.mine && brain() == CODEX { TOOL_NAMES[self.tool].into() } else { self.model.clone() } }
    pub fn looks(&self) -> bool { self.tool != HERMES }
    pub fn look(&self, system: &str, q: &str, stop: &Stop) -> Result<Reply, String> { if !self.looks() { return Err("NO_WEB".into()) } self.send(system, &[user(q)], &[], "medium", WEB, stop, &mut || ()) }
    pub fn settled(&self) -> Bill { std::mem::take(&mut *self.bill.lock().unwrap_or_else(|e| e.into_inner())) }
    pub fn settle(l: &[Arc<Ai>]) -> Bill { let mut b = Bill::default(); for a in l { b.add(a.settled()) } b }
    pub fn hands(&self) -> bool { self.tool != HERMES }
    pub fn ask(&self, system: &str, turns: &[Turn], effort: &str, stop: &Stop) -> Result<Reply, String> { self.send(system, turns, &[], effort, "", stop, &mut || ()) }
    pub fn work(&self, system: &str, turns: &[Turn], effort: &str, door: &str, stop: &Stop, serve: &mut dyn FnMut()) -> Result<Reply, String> { self.send(system, turns, &[], effort, door, stop, serve) }
    pub fn read(&self, files: &[String], stop: &Stop) -> Result<Reply, String> {
        let m = files.iter().map(|f| Media::open(f)).collect::<Result<Vec<_>, _>>()?;
        self.send(super::prompts::READER, &[user("Transcribe the attached files.")], &m, "low", "", stop, &mut || ())
    }
    #[allow(clippy::too_many_arguments)]
    fn send(&self, system: &str, turns: &[Turn], files: &[Media], effort: &str, door: &str, stop: &Stop, serve: &mut dyn FnMut()) -> Result<Reply, String> {
        let from = std::time::Instant::now();
        let mut go = || {
            USED.take();
            let r = self.through(system, turns, files, effort, door, stop, serve);
            let lost = USED.take();
            let b = match &r { Ok(r) => Bill::of(r.used, r.cost), Err(_) => Bill::of(lost.0.plus(lost.1), None) };
            self.bill.lock().unwrap_or_else(|e| e.into_inner()).add(b);
            r
        };
        let mut r = go();
        for n in 0..WAITS.len() {
            let Err(e) = &r else { break };
            if !door.is_empty() || !pause(e, n, stop) { break }
            r = go();
        }
        let what = system.chars().take(60).collect::<String>();
        super::log::time(TOOL_NAMES[self.tool], from, &match &r { Ok(r) => format!("{} · {effort} · {}{} · {what}", self.title(), r.used.say(), r.cost.map_or(String::new(), |c| format!(" · ${c:.4}"))), Err(e) => format!("{} · {e} · {what}", self.title()) });
        r
    }
    #[allow(clippy::too_many_arguments)]
    fn through(&self, system: &str, turns: &[Turn], files: &[Media], effort: &str, door: &str, stop: &Stop, serve: &mut dyn FnMut()) -> Result<Reply, String> {
        let title = TOOL_NAMES[self.tool];
        let mut c = proc::quiet(&proc::which(TOOLS[self.tool]).ok_or_else(|| format!("NO_TOOL|{title}"))?);
        clean(&mut c);
        let flat = || match turns { [t] => t.text.clone(), _ => turns.iter().map(|t| format!("<{0}>\n{1}\n</{0}>\n\n", if t.user { "user" } else { "you" }, t.text)).collect::<String>() + "The conversation so far is above. Write your next message only, without the tags." };
        c.current_dir(std::env::temp_dir());
        let limit = patience(effort, !door.is_empty());
        let say = |e: String| if e == "STOPPED" || e == "TIMEOUT" { e } else { format!("{title}: {e}") };
        if self.tool == CODEX {
            if files.iter().any(|f| f.pdf()) { return Err("NO_PDF".into()) }
            self.codex(&mut c, effort, door)?;
            for f in files { c.arg(format!("--image={}", f.path)); }
            c.arg("-");
            let mut talk = proc::Talk::new(c).map_err(say)?;
            talk.say(&format!("{system}\n\n{}\n\n---\n\n{}", if door.is_empty() { "Answer with text only; do not run commands or edit files." } else if door == WEB { "Use only web search; do not run commands or edit files." } else { "Use only the tools of the server `lean`; do not run commands or edit files." }, flat()))?;
            talk.shut();
            let (text, used, _) = hear(&talk, limit, stop, serve).map_err(say)?;
            return Ok(Reply { text, model: self.title(), used, cost: None })
        }
        let who = format!("{effort}\0{door}\0{system}");
        let old = turns.len().checked_sub(1).filter(|n| *n > 0).and_then(|n| {
            let mut l = self.lines.lock().unwrap_or_else(|e| e.into_inner());
            let i = l.iter().position(|l| l.who == who && l.seen.len() == n && l.seen.iter().zip(turns).all(|(a, b)| a == b.text.trim()))?;
            Some(l.remove(i))
        });
        let (mut line, text, tell) = match old {
            Some(l) => (l, turns[turns.len() - 1].text.clone(), None),
            None if self.tool == HERMES => (Line { talk: proc::Talk::new(self.hermes(c, system, effort)?)?, who, seen: vec![], paid: 0.0 }, flat(), None),
            None => {
                static N: AtomicUsize = AtomicUsize::new(0);
                let tell = store::dir().join("work").join(format!("ai-{}-{}.md", std::process::id(), N.fetch_add(1, SeqCst)));
                store::put(&tell, system.as_bytes()).map_err(|e| e.to_string())?;
                c.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--no-session-persistence", "--strict-mcp-config", "--disable-slash-commands", "--effort", effort, "--system-prompt-file"]).arg(&tell);
                c.args(claude_tools(door)).env("MCP_TOOL_TIMEOUT", "900000");
                for k in ["CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "DISABLE_TELEMETRY", "DISABLE_AUTOUPDATER", "CLAUDE_CODE_DISABLE_CLAUDE_MDS", "CLAUDE_CODE_DISABLE_AUTO_MEMORY"] { c.env(k, "1"); }
                c.env("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "128000");
                c.args(PLAN);
                if !self.model.is_empty() { c.args(["--model", exact(&self.model)]); }
                if let Some((key, base)) = self.own()? { c.env("ANTHROPIC_API_KEY", key.open()).env("ANTHROPIC_BASE_URL", base); }
                (Line { talk: proc::Talk::new(c)?, who, seen: vec![], paid: 0.0 }, flat(), Some(tell))
            }
        };
        let r = line.ask(self.tool == HERMES, &text, files, limit, stop, serve).map_err(say);
        if let Some(t) = tell { let _ = std::fs::remove_file(t); }
        let (text, used, total) = r?;
        let cost = total.map(|t| (t - std::mem::replace(&mut line.paid, t)).max(0.0));
        if files.is_empty() && door.is_empty() {
            line.seen = turns.iter().map(|t| t.text.trim().to_string()).chain([text.clone()]).collect();
            let mut l = self.lines.lock().unwrap_or_else(|e| e.into_inner());
            l.push(line);
            if l.len() > LINES { l.remove(0); }
        }
        Ok(Reply { text, model: self.title(), used, cost })
    }
    fn codex(&self, c: &mut std::process::Command, effort: &str, door: &str) -> Result<(), String> {
        c.args(["exec", "--json", "--ephemeral", "--ignore-user-config", "--skip-git-repo-check", "--sandbox", "read-only", "-c", "approval_policy=\"never\"", "-c", if door == WEB { "web_search=\"live\"" } else { "web_search=\"disabled\"" }, "-c", &format!("model_reasoning_effort=\"{effort}\"")]);
        for k in ["shell_tool", "apps", "multi_agent"] { c.args(["--disable", k]); }
        if !self.model.is_empty() { c.args(["-m", &self.model]); }
        if let Some((key, base)) = self.own()? {
            c.args(["-c", "model_provider=\"galoa\"", "-c", &format!("model_providers.galoa={{name=\"Galoa\",base_url={},env_key=\"GALOA_KEY\",wire_api=\"responses\"}}", V::from(format!("{base}/v1")).dump())]).env("GALOA_KEY", key.open());
        }
        if !door.is_empty() && door != WEB { c.args(["-c", &format!("mcp_servers.lean={{url={},tool_timeout_sec=900,default_tools_approval_mode=\"approve\"}}", V::from(door).dump())]); }
        Ok(())
    }
    fn hermes(&self, mut c: std::process::Command, system: &str, effort: &str) -> Result<std::process::Command, String> {
        let own = self.own()?;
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
    fn ask(&mut self, soft: bool, text: &str, files: &[Media], limit: Duration, stop: &Stop, serve: &mut dyn FnMut()) -> Result<(String, Used, Option<f64>), String> {
        let msg = if soft {
            crate::obj! { "type" => "user", "files" => files.iter().map(|f| V::from(&f.path)).collect::<Vec<_>>(), "message" => crate::obj! { "role" => "user", "content" => if text.trim_start().starts_with('/') { format!("Message:\n{text}") } else { text.into() } } }
        } else { crate::obj! { "type" => "user", "message" => crate::obj! { "role" => "user", "content" => content(text, files) } } };
        self.talk.say(&msg.dump())?;
        hear(&self.talk, limit, stop, serve)
    }
}
fn hear(talk: &proc::Talk, limit: Duration, stop: &Stop, serve: &mut dyn FnMut()) -> Result<(String, Used, Option<f64>), String> {
    let (start, mut text, mut why) = (std::time::Instant::now(), String::new(), String::new());
    NOTES.take();
    USED.take();
    let mut parts = Parts::default();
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
        match v.s("type") {
            "result" => {
                let whole = parts.whole(v.s("result"));
                let t = whole.as_str();
                if v.b("is_error") || t.is_empty() { return Err(if !t.is_empty() { t } else if v.s("subtype") == "success" { "no answer" } else { v.s("subtype") }.chars().take(300).collect()) }
                return Ok((t.into(), usage(v.get("usage")), v.n("total_cost_usd")))
            }
            "stream_event" => { jot(&v); meter(&v); parts.hear(&v) }
            "item.completed" if v.at("item.type").str() == "reasoning" => NOTES.with_borrow_mut(|n| { n.push_str(v.at("item.text").str()); n.push('\n') }),
            "item.completed" if v.at("item.type").str() == "agent_message" => text = v.at("item.text").str().trim().into(),
            "error" => why = v.s("message").chars().take(300).collect(),
            "turn.failed" => return Err(Some(v.at("error.message").str()).filter(|s| !s.is_empty()).unwrap_or(&why).chars().take(300).collect()),
            "turn.completed" => return if text.is_empty() { Err("no answer".into()) } else { Ok((text, usage(v.get("usage")), None)) },
            _ => {}
        }
    }
}
const PLAN: [&str; 2] = ["--setting-sources", "project"];
fn clean(c: &mut std::process::Command) { for (k, _) in std::env::vars_os() { let n = k.to_string_lossy(); if n.starts_with("CLAUDE") && n != "CLAUDE_CONFIG_DIR" || n.starts_with("ANTHROPIC") || n.starts_with("OPENAI") || n.starts_with("CODEX_") && n != "CODEX_HOME" { c.env_remove(&k); } } }
pub fn link(tool: usize) -> Link {
    let Some(p) = proc::which(TOOLS[tool]) else { return Link::Missing };
    if tool == HERMES { return if link(brain()) == Link::Ready { Link::Ready } else { Link::Out } }
    let mut c = proc::quiet(&p);
    clean(&mut c);
    if tool == CLAUDE { c.args(PLAN); }
    c.args(if tool == CLAUDE { ["auth", "status"] } else { ["login", "status"] }).current_dir(std::env::temp_dir());
    match proc::ask(c, "", Duration::from_secs(20), &|| false) { Ok((_, o, e)) if signed_out(&format!("{o}{e}")) => Link::Out, _ => Link::Ready }
}
static BRAIN: AtomicUsize = AtomicUsize::new(9);
fn brain() -> usize {
    let n = BRAIN.load(SeqCst);
    if n < 9 { return n }
    let n = if link(CLAUDE) != Link::Ready && link(CODEX) == Link::Ready { CODEX } else { CLAUDE };
    BRAIN.store(n, SeqCst);
    n
}
fn signed_out(o: &str) -> bool { o.to_lowercase().contains("not logged in") || o.replace(' ', "").contains("\"loggedIn\":false") }
pub fn repair(tool: usize) -> Result<(), String> {
    BRAIN.store(9, SeqCst);
    let tool = if tool == HERMES && proc::which("hermes").is_some() { CLAUDE } else { tool };
    let mut c = match proc::which(TOOLS[tool]) { Some(p) => crate::os::shown(&p, if tool == CLAUDE { &[PLAN[0], PLAN[1], "auth", "login", "--claudeai"] } else { &["login"] }), None => crate::os::get_cli(TOOLS[tool]) };
    clean(&mut c);
    c.status().map(|_| ()).map_err(|e| e.to_string())
}
fn last(e: &str) -> String { e.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no answer").trim().chars().take(300).collect() }
fn content(text: &str, files: &[Media]) -> V {
    if files.is_empty() { return V::from(text) }
    let mut l: Vec<V> = files.iter().map(|f| f.block()).collect();
    l.push(crate::obj! { "type" => "text", "text" => text });
    V::from(l)
}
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
    #[test] fn keeps_a_draft() {
        for s in [r#"{"type":"stream_event","event":{"delta":{"type":"thinking_delta","thinking":"idea "}}}"#, r#"{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"<lean>"}}}"#, r#"{"type":"stream_event","event":{"type":"message_stop"}}"#] { jot(&parse(s).unwrap()) }
        assert_eq!((draft(), draft()), ("idea <lean>".into(), String::new()));
        NOTES.with_borrow_mut(|n| n.push_str(&"é".repeat(DRAFT + 9)));
        assert_eq!(draft().chars().count(), DRAFT);
        assert!(patience("high", false) > patience("medium", false) && patience("medium", false) > patience("low", false));
    }
    #[test] fn gives_easy_work_to_haiku() {
        let ai = |cli, model: &str, base: &str| Arc::new(Ai::new(&Pick { cli, model: model.into(), base: base.into(), ..Pick::default() }, ""));
        let names = |l: Vec<Arc<Ai>>| Ai::clerks(l).iter().map(|a| a.model.clone()).collect::<Vec<_>>();
        assert_eq!(names(vec![ai(CODEX, "x", ""), ai(CLAUDE, "opus", "")]), ["haiku", "x", "opus"]);
        assert_eq!(names(vec![ai(CLAUDE, "opus", ""), ai(CLAUDE, "haiku", "")]), ["opus", "haiku"]);
        assert!(names(vec![ai(CODEX, "x", "")]).len() == 1 && names(vec![ai(CLAUDE, "opus", "https://c.d")]).len() == 1);
    }
    #[test] fn exact_names() { assert_eq!((exact("opus"), exact("haiku"), exact("gpt-x")), ("claude-opus-5-6", "claude-haiku-5-5", "gpt-x")) }
    #[test] #[ignore] fn real_cli() {
        std::thread::scope(|s| for tool in 0..3 { s.spawn(move || {
            println!("{}: {:?}", TOOL_NAMES[tool], link(tool));
            if link(tool) != Link::Ready { return }
            real(&Ai::new(&Pick { cli: tool, model: if tool == CODEX { "" } else { "opus" }.into(), ..Pick::default() }, ""));
        }); });
    }
    #[test] #[ignore] fn real_gate() {
        let (p, k) = rows(&store::load("ai.json")).into_iter().find(|r| r.0.key).expect("no agent has a key");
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
        let (d, mut seen) = (super::super::tools::Door::open().unwrap(), vec![]);
        let r = a.work("You check Lean code with your tools.", &[user("Compile `theorem a : 1 = 1 := rfl` with the tool lean, then repeat the code word it returns.")], "low", &d.url(), &Stop::default(), &mut || d.serve(&mut |n, x| { seen.push((n.to_string(), x.to_string())); "The code word is MANGO-71.".into() }));
        println!("{} · tool · {seen:?} · {r:?}", TOOL_NAMES[a.tool]);
        assert!(r.unwrap().text.contains("MANGO-71") && seen.iter().any(|x| x.0 == "lean" && x.1.contains("theorem a")));
    }
    #[test] fn old_seats_become_agents() {
        let mut c = crate::obj! { "tool" => "", "tool2" => "claude", "seats" => 2, "key" => "KHOA" };
        let (one, two) = (Pick { cli: CODEX, model: MODEL.into(), base: BASE.into(), key: true }, Pick { cli: CLAUDE, model: "opus".into(), ..Pick::default() });
        assert_eq!(picks(&c), [one.clone(), two.clone()]);
        assert_eq!(picks(&V::Null).iter().map(|p| (p.cli, p.key)).collect::<Vec<_>>(), [(CLAUDE, false)]);
        assert_eq!(picks(&V::Null)[0].model, "opus");
        change(&mut c, 1, Tweak::Key("KHAC".into())); change(&mut c, 1, Tweak::Base(" https://a.b/v1 ".into())); change(&mut c, 0, Tweak::More);
        assert_eq!(rows(&c).iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), ["KHOA", "KHAC", ""]);
        assert!(c.s("key").is_empty() && picks(&c)[0] == one && picks(&c)[1].base == "https://a.b/v1");
        change(&mut c, 0, Tweak::Less); change(&mut c, 0, Tweak::Cli(CODEX));
        assert_eq!((picks(&c).len(), rows(&c)[0].1.as_str(), picks(&c)[0].model.as_str()), (2, "KHAC", MODEL));
        change(&mut c, 0, Tweak::Key(String::new())); assert!(!picks(&c)[0].key);
        for _ in 0..9 { change(&mut c, 0, Tweak::More) } assert_eq!(picks(&c).len(), MOST);
        for _ in 0..9 { change(&mut c, 0, Tweak::Less) } assert_eq!(picks(&c).len(), 1);
    }
    #[test] fn waits_only_for_faults_that_pass() {
        assert!(passing("Claude Code: API Error: 529 Overloaded") && passing("no answer") && passing("Connection reset by peer"));
        assert!(!passing("NO_KEY") && !passing("STOPPED") && !passing("TIMEOUT") && !passing("Invalid API key"));
        let s = Stop::default();
        assert!(!pause("NO_KEY", 0, &s) && !pause("overloaded", WAITS.len(), &s));
        s.now();
        assert!(!pause("overloaded", 5, &s));
    }
    #[test] fn counts_the_tokens_of_a_call_that_was_stopped() {
        USED.take();
        let hear = |s: &str| meter(&parse(s).unwrap());
        hear(r#"{"event":{"type":"message_start","message":{"usage":{"input_tokens":2,"cache_read_input_tokens":100,"output_tokens":1}}}}"#);
        assert_eq!(USED.get().1, Used { fresh: 2, wrote: 0, cached: 100, out: 1 });
        hear(r#"{"event":{"type":"message_delta","usage":{"input_tokens":2,"cache_read_input_tokens":100,"output_tokens":40}}}"#);
        assert_eq!(USED.get(), (Used { fresh: 2, wrote: 0, cached: 100, out: 40 }, Used::NONE));
        hear(r#"{"event":{"type":"message_start","message":{"usage":{"input_tokens":5}}}}"#);
        hear(r#"{"event":{"type":"message_delta","usage":{"output_tokens":7}}}"#);
        assert_eq!(USED.take(), (Used { fresh: 7, wrote: 0, cached: 100, out: 47 }, Used::NONE));
        assert_eq!(usage(&parse(r#"{"input_tokens":90,"cached_input_tokens":60,"output_tokens":5}"#).unwrap()), Used { fresh: 30, wrote: 0, cached: 60, out: 5 });
    }
    #[test] fn joins_an_answer_sent_in_parts() {
        let start = r#"{"event":{"type":"message_start"}}"#;
        let text = |s: &str| format!(r#"{{"event":{{"type":"content_block_delta","delta":{{"type":"text_delta","text":"{s}"}}}}}}"#);
        let end = |s: &str| format!(r#"{{"event":{{"type":"message_delta","delta":{{"stop_reason":"{s}"}}}}}}"#);
        let run = |l: &[String], last: &str| { let mut p = Parts::default(); for x in l { p.hear(&parse(x).unwrap()) } p.whole(last) };
        assert_eq!(run(&[start.into(), text("<lean> a "), end("max_tokens"), start.into(), text("b </lean>"), end("end_turn")], "b </lean>"), "<lean> a b </lean>");
        assert_eq!(run(&[start.into(), text("let me look"), end("tool_use"), start.into(), text("done"), end("end_turn")], "done"), "done");
        assert_eq!(run(&[start.into(), text("cut"), end("max_tokens"), start.into(), text("off"), end("tool_use"), start.into(), text("done"), end("end_turn")], "done"), "done");
        assert_eq!(run(&[], " plain "), "plain");
    }
    #[test] fn adds_up_what_a_problem_costs() {
        let mut b = Bill::default();
        assert_eq!(b.say(), "0 tokens");
        b.add(Bill::of(Used { fresh: 100, wrote: 200, cached: 800, out: 100 }, Some(0.03)));
        assert_eq!(b.say(), "1200 tokens (100 input, 200 cache write, 800 cache read, 100 output) · about $0.0300");
        b.add(Bill::of(Used { fresh: 300, ..Used::NONE }, None));
        assert_eq!(b.say(), "1500 tokens (400 input, 200 cache write, 800 cache read, 100 output) · about $0.0300 · no price for 300 of them");
        assert_eq!(Bill { tokens: 7, unpriced: 7, ..Bill::default() }.say(), "7 tokens · price unknown");
        let mut p = super::super::project::Project::default();
        p.spent = b;
        assert_eq!(super::super::project::Project::load(&p.dump()).spent, b);
    }
    #[test] fn searches_the_internet_only_when_asked() {
        let a = Ai::new(&Pick { cli: CODEX, ..Pick::default() }, "");
        let codex = |door: &str| { let mut c = std::process::Command::new("x"); a.codex(&mut c, "low", door).unwrap(); c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ") };
        assert!(codex("").contains("web_search=\"disabled\"") && codex("http://h").contains("web_search=\"disabled\""));
        assert!(codex(WEB).contains("web_search=\"live\"") && !codex(WEB).contains("mcp_servers"));
        for door in ["", "http://h"] { let l = claude_tools(door); assert!(l[..2] == ["--tools", ""] && !l.join(" ").contains("Web")) }
        assert!(claude_tools(WEB).contains(&"WebSearch,WebFetch".to_string()));
        assert!(Ai::new(&Pick { cli: HERMES, ..Pick::default() }, "").look("s", "q", &Stop::default()).is_err());
    }
    #[test] fn keys_stay_out_of_the_command() {
        let k = Secret::new("secret-key".into()).lock().unwrap();
        let a = Ai::new(&Pick { cli: CODEX, model: "m".into(), key: true, ..Pick::default() }, &k);
        let mut c = std::process::Command::new("x"); a.codex(&mut c, "low", "").unwrap();
        let s = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        assert!(s.contains("https://api.openai.com/v1") && !s.contains("secret-key") && c.get_envs().any(|e| e.0 == "GALOA_KEY"));
        assert!(Ai::new(&Pick { cli: CODEX, base: "http://a.b".into(), key: true, ..Pick::default() }, &k).own().is_err());
        assert!(Ai::new(&Pick { cli: CLAUDE, ..Pick::default() }, "").own().unwrap().is_none());
    }
    #[test] fn knows_who_is_signed_out() { assert!(signed_out("Not logged in") && signed_out("{\n  \"loggedIn\": false,") && !signed_out("Logged in using ChatGPT") && !signed_out("{\"loggedIn\": true}") && !signed_out("error: unknown command")) }
    #[test] fn finds_json() { assert_eq!(json("Here: ```json\n{\"a\":\"}{\",\"b\":[1]}\n``` {x").unwrap().dump(), "{\"a\":\"}{\",\"b\":[1]}"); assert!(json("{no}").is_none()) }
    #[test] fn stops_children() { let s = Stop::default(); let c = s.child(); s.now(); assert!(c.on() && s.child().on()) }
}
