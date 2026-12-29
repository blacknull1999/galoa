use crate::{engine::{self, ai::{self, Link, Tweak, TOOL_NAMES}, ear, json::{parse, V}, lean, mathlib, log, paper::{tex, Block, Kind}, flow, project::{Project, STAGES, STEPS}, say, setup, store::{self, Secret}, tools, Cmd, Event}, ui::{font::Fonts, lang, paper, tex::pages}, ID, NAME};
use std::{io::{BufRead, Read, Write}, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, mpsc::{channel, Sender}, Arc, Mutex}, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq)] enum Is { S, N, B, L }
use Is::*;
type Arg = (&'static str, Is, bool, &'static str);
const LIST: &[(&str, &str, &[Arg])] = &[
    ("guide", "How to use this service: first-time setup, the workflow, and every limit. Read it first.", &[]),
    ("status", "What is installed and ready (Lean, Mathlib, agents, voice), downloads in progress, and `next`: the exact steps still missing.", &[]),
    ("install_lean", "Download Lean 4 and Mathlib (about 10 GB, needs Git, can take an hour). Resumes where it stopped. Ask the user before calling. Poll `status` for the percentage.", &[]),
    ("cancel_install", "Pause the Lean and Mathlib download; `install_lean` continues it.", &[]),
    ("agents", "List the 1 to 4 agents that do the work: CLI, model, API address, whether a key is stored, and whether each CLI is installed and signed in.", &[]),
    ("agent_add", "Add an agent (4 at most). Set it up afterwards with `agent_set`.", &[]),
    ("agent_set", "Change one agent. Leave out what should stay. Without a stored key and address the agent uses the account signed in on this computer.", &[("agent", N, true, "agent number, from 1"), ("cli", S, false, "claude, codex or hermes"), ("model", S, false, "model name; see `models`"), ("base", S, false, "API address; empty text means the vendor's own")]),
    ("agent_remove", "Remove one agent; the last one cannot be removed.", &[("agent", N, true, "agent number, from 1")]),
    ("agent_login", "Open a window where the USER installs the CLI or signs in to it. Returns at once.", &[("cli", S, true, "claude, codex or hermes")]),
    ("models", "Models that can be chosen for each agent.", &[]),
    ("solve", "Start a new problem in plain language or Lean code: state it in Lean, solve and cut into lemmas, prove them, shorten, explain. Returns its `id` at once; follow with `wait`.", &[("problem", S, true, "the full problem, with every hypothesis"), ("lang", S, false, "language the AI talks to you in: en, zh, ru or vi; the explanation is in English, `translate` gives the others"), ("files", L, false, "absolute paths of pictures, PDF or text files to attach"), ("until", S, false, "stop after this step: state, solve, lemmas, split, shorten or explain; `resume` goes on")]),
    ("feed", "Put your own input into any step and go on from there; the steps before it are skipped, and Lean checks the input at once. Input by step: state = the problem in words; solve = the Lean statement ending in `sorry`; lemmas or split = a Lean file whose lemmas may end in `sorry` and whose main theorem follows from them; shorten or explain = a finished Lean proof. Without `input`, an existing problem goes back to that step with the file it has.", &[("step", S, true, "state, solve, lemmas, split, shorten or explain"), ("input", S, false, "the input of that step, or - for standard input in a terminal"), ("id", S, false, "an existing problem; its statement must stay the same unless step is state or solve. Leave out to begin a new one"), ("problem", S, false, "the problem in words, for a new problem fed with Lean; a reviewer compares the statement with it"), ("words", S, false, "your own solution in words, so that no AI has to write it: plain text, or the tags <title> <abstract> <problem> <theorem> <proof>"), ("lang", S, false, "language of `words`, and the one the AI talks to you in: en, zh, ru or vi"), ("until", S, false, "stop after this step: state, solve, lemmas, split, shorten or explain; `resume` goes on")]),
    ("chat", "Talk with the AI about a problem as in the app; it asks when something is missing and starts solving by itself when the problem is clear. While solving, the message is passed on as a hint.", &[("message", S, true, "what to say"), ("id", S, false, "problem id; leave out to begin a new one"), ("lang", S, false, "en, zh, ru or vi, for a new problem"), ("files", L, false, "absolute paths of files to attach")]),
    ("wait", "Wait until the problem is finished, stopped or needs an answer, or until the time is up, then return its state. Call it again while `running` is true.", &[("id", S, true, "problem id"), ("seconds", N, false, "how long to wait, 1 to 50; default 45")]),
    ("list", "All problems, newest first, with their state.", &[]),
    ("show", "Read one problem.", &[("id", S, true, "problem id"), ("part", S, false, "state (default), text (the explanation), lean (the checked file), chat, council (what the agents and Lean did) or graph (lemmas and links)"), ("lang", S, false, "a translated text: en, zh, ru or vi")]),
    ("resume", "Continue a stopped, failed or unfinished problem from its last finished step.", &[("id", S, true, "problem id"), ("until", S, false, "stop after this step: state, solve, lemmas, split, shorten or explain; `resume` goes on")]),
    ("stop", "Stop a running problem; `resume` continues it.", &[("id", S, true, "problem id")]),
    ("translate", "Translate the prose of a finished solution. Only the words go to an AI; a program keeps the formulas and checks the result, which is kept. `show` part text and `export` then take its `lang`.", &[("id", S, true, "problem id"), ("lang", S, true, "en, zh, ru or vi")]),
    ("export", "Save the finished solution as a file. Existing files are not overwritten.", &[("id", S, true, "problem id"), ("path", S, true, "absolute path ending in .pdf, .tex or .lean"), ("lang", S, false, "a translated version: en, zh, ru or vi; default the original, in English")]),
    ("delete", "Delete a problem for good. Ask the user first.", &[("id", S, true, "problem id")]),
    ("lean_check", "Compile Lean 4 code (Mathlib is imported for you) and return errors and goals.", &[("code", S, true, "Lean code without import lines")]),
    ("lean_search", "Find Mathlib declarations containing all the words.", &[("words", S, true, "words separated by spaces")]),
    ("voices", "Languages of voice input and voices of live chat.", &[]),
    ("voice_input", "Choose the language of voice input in the app window; its model (about 35 MB) downloads now. `no` turns it off.", &[("language", S, true, "language tag from `voices`, such as vi or en, or no")]),
    ("live_chat", "Turn spoken conversation in the app window on or off; turning it on downloads the voice (about 225 MB). Vietnamese speech only.", &[("on", B, true, "true or false"), ("voice", S, false, "voice name from `voices`")]),
    ("config", "Read the app's settings, or change them when a value is given. An open app window keeps its own until it is closed.", &[("language", S, false, "en, zh, ru or vi"), ("dark", B, false, "dark appearance"), ("online", B, false, "let the AI search the internet for a known solution before it plans; off by default"), ("polish", B, false, "after the program has shortened a proof, let Claude Haiku rewrite the long proofs that are left; costs tokens, off by default")]),
    ("log", "The last lines of the app's log.", &[("lines", N, false, "how many, default 50")]),
];
const ONLY: &str = "  agent_key <agent>          store an API key; it is read from standard input, empty removes it\n  mcp                        MCP server on standard input and output\n  serve [--port 8710]        HTTP API and MCP on this computer only\n";

fn guide() -> String {
    let me = std::env::current_exe().map_or(ID.into(), |p| p.display().to_string());
    format!("{NAME} turns a mathematics problem in plain language into a Lean 4 statement, proves it with AI agents that share the work, shortens the proof, and explains it in words. The Lean kernel alone decides whether a proof is right.

FIRST TIME
A fresh install holds only the program. Nothing else is downloaded until asked for. Call `status`; its `next` list names what is missing, in order:
1. `install_lean` (plane geometry works without it): Lean 4 and Mathlib, about 10 GB, needs Git, 16 GB of memory recommended. Ask the user first. Poll `status` until `lean.ready` is true. Keep this server running meanwhile; if it stops, call it again and the download continues.
2. Agents: they do the reasoning, each through a CLI on this computer (Claude Code, Codex or Hermes). One is enough; two of different makers are better, because one can take over from the other and the grader is then not the author. `agent_add`, `agent_set`, `agent_remove`.
   - Account on this computer: set only `cli` and `model`. If the CLI is `missing` or `signed out`, call `agent_login`; the USER finishes in the window that opens.
   - API key: set `cli`, `model` and `base`, then the USER runs this in their own terminal and pastes the key there: \"{me}\" agent_key <number>
   Never ask for a key, password or login code in chat, and never pass one as an argument.
3. Optional, for the app window only: `voice_input`, `live_chat`.

SOLVING
`solve` returns an id, then call `wait` again and again until `running` is false. A problem takes from 1 to 30 minutes and uses the agents' own tokens or plan. Run one or two at a time.
Steps, and who does them:
1. state: one agent writes the statement in Lean. A condition it had to add, because the problem is false or unclear without it, is listed in `issues`: show it to the user. A Lean statement you `feed` together with a problem is compared with it by a second agent.
2. solve: Lean's own automation first; otherwise one agent writes the whole solution and cuts it into small lemmas.
3. lemmas: Lean proves what it can by itself; the lead agent (Claude Code when there is one) proves the easy ones of the rest, in one session that remembers the whole problem.
4. split: the lead hands over only what is hard, to be proved by another agent with Lean at hand or cut into smaller lemmas, and reads a report after every round, until nothing is left. All agents share the notes of the problem, which survive a restart.
5. shorten: by program only: it removes unused and repeated lemmas, deletes every step, argument and type that Lean can do without, joins steps and closes blocks with one tactic, again and again until nothing gives. With `polish` on in `config`, Claude Haiku rewrites the long proofs after the first round, one answer at a time and only what Lean accepts counts, then the program finishes; without Claude Code this part is skipped.
6. explain: a fresh Lean process and the kernel check everything again; then one agent explains the finished proof, lemma by lemma, and a program compares the lemmas it cites with those that Lean used.
Plane geometry (points, lines, circles) skips Lean: an agent translates the problem for a geometry prover, whose proof an independent checker verifies step by step; then `explain`. `show` part lean gives those steps. If the prover finds nothing, the problem goes through the steps above.
Any step can be used alone or as an entry: `feed` puts your own input into a step and goes on from there, `until` stops after a step. Examples: a finished proof into `shorten`; a file with `sorry` into `lemmas`; `solve` with until=state to get only the Lean statement.
`proven` is true only when the kernel, or the checker of the geometry prover, accepted the whole proof without gaps. If it is false when finished, say so: read `error`, `issues` and `show` part council, then `resume`, or `chat` with a hint.
Always compare `statement` with what the user meant: the kernel checks the proof, not whether the statement is the right one.
`show` part text is the explanation, part lean the checked file; `export` writes .pdf, .tex or .lean.
When this program ends, the problems it was running stop at their last finished step; `resume` continues them. An open app window shows them all live.

CONNECT
Claude Code: claude mcp add galoa -- \"{me}\" mcp
Codex: codex mcp add galoa -- \"{me}\" mcp
Others: {}
HTTP: \"{me}\" serve prints an address and a token. POST /v1/<command> with a JSON body of arguments, GET /v1 for the list of commands, POST /mcp for MCP. Header: Authorization: Bearer <token>. Set GALOA_TOKEN to choose the token (16 characters or more; a shorter one is ignored). It listens on this computer only.
Command line: \"{me}\" <command> [arguments]; add --json for JSON. There `solve`, `feed`, `chat`, `resume`, `translate` and downloads stay until finished.",
        crate::obj! { "mcpServers" => crate::obj! { "galoa" => crate::obj! { "command" => me.clone(), "args" => crate::arr!["mcp"] } } }.dump())
}

#[derive(Default)] struct Seen { lean: Option<u32>, voice: Option<u32>, live: Option<u32>, models: Option<Vec<Vec<String>>>, fault: String }
struct Desk { tx: Mutex<Sender<Cmd>>, seen: Arc<Mutex<Seen>> }
type Res = Result<V, String>;
fn words(e: String) -> String { let (code, s) = (e.split('|').next().unwrap_or("").to_string(), lang::error(&e)); if s == e { e } else { format!("{code}: {s}") } }
fn tongue(s: &str) -> Result<usize, String> { if s.is_empty() { return Ok(lang::now()) } lang::CODES.iter().position(|c| *c == s).ok_or(format!("lang must be one of {}", lang::CODES.join(", "))) }
fn tool(s: &str) -> Result<usize, String> { ["claude", "codex", "hermes"].iter().position(|t| *t == s.to_lowercase()).ok_or("cli must be claude, codex or hermes".into()) }
fn step(s: &str) -> Result<usize, String> { STEPS.iter().position(|x| *x == s.trim()).ok_or(format!("the step must be one of {}", STEPS.join(", "))) }
fn until(a: &V) -> Result<usize, String> { if a.s("until").is_empty() { Ok(0) } else { step(a.s("until")).map(|i| if i + 1 == STAGES { 0 } else { i + 1 }) } }
fn open(id: &str) -> Result<Project, String> { if id.is_empty() || !id.chars().all(|c| c.is_ascii_hexdigit()) { return Err("bad id; see `list`".into()) } Project::open(id).ok_or("no such problem; see `list`".into()) }
fn state(p: &Project) -> V {
    let running = engine::busy(&p.id);
    let end = p.stage >= STAGES;
    let proven = p.solved() && p.stage > 1;
    crate::obj! { "id" => &p.id, "title" => crate::engine::paper::flat(&p.title), "running" => running, "finished" => end && !running, "proven" => proven,
        "step" => if end { "done" } else if !p.settled { "chat" } else { STEPS[p.stage] }, "steps_done" => p.stage, "error" => if p.error.is_empty() { String::new() } else { words(p.error.clone()) } }
}
fn version(p: Project, a: &V) -> Result<Project, String> { if a.s("lang").is_empty() { return Ok(p) } let l = tongue(a.s("lang"))?; p.version(l).ok_or(format!("there is no {} text yet; `translate` makes it", lang::CODES[l])) }
fn full(p: &Project) -> V {
    let mut v = state(p);
    let last = p.chat.last().filter(|l| l.who == "ai").map_or("", |l| &l.text);
    v.set("problem", &p.input).set("statement", &p.claim).set("reply", last).set("issues", p.issues.iter().chain(std::iter::once(&p.note.replace(crate::engine::flow::SURE, "Lean: ")).filter(|n| !n.is_empty())).map(V::from).collect::<Vec<_>>())
        .set("open_lemmas", p.graph.open().iter().map(|&i| V::from(&p.graph.nodes[i].name)).collect::<Vec<_>>()).set("agents", &p.model).set("ai_tokens", p.spent.tokens as f64).set("ai_tokens_by_kind", p.spent.used.dump()).set("ai_cost_usd", p.spent.cost).set("ai_tokens_without_price", p.spent.unpriced as f64)
        .set("proof_tokens", crate::obj! { "before" => p.before, "after" => p.after })
        .set("texts", if p.text.title.is_empty() { vec![] } else { std::iter::once(p.tongue).chain(p.told.iter().map(|t| t.0)).map(|l| V::from(lang::CODES[l])).collect() });
    let next = if engine::busy(&p.id) { "call `wait` again" } else if !p.settled { "answer with `chat`, or `resume` to solve it as it is" } else if p.stage < STAGES { "`resume` to continue" } else { "`show` part text or lean, or `export`" };
    v.set("next", next);
    v
}
fn prose(p: &Project) -> String {
    let at = |s: &str| s.lines().map(|l| l.trim().strip_prefix(":: ").map_or(l.to_string(), |m| format!("    {m}"))).collect::<Vec<_>>().join("\n");
    paper::blocks(p).iter().filter(|b| !matches!(b, Block::Figures(_))).map(|b| match b { Block::Proof(n, l) => format!("**{n}** {} ∎", l.iter().filter_map(|b| if let Block::Text(s) = b { Some(at(s)) } else { None }).collect::<Vec<_>>().join("\n\n")), Block::Side(_, l) => l.iter().map(|s| at(s)).collect::<Vec<_>>().join("\n\n"), Block::Title(s) => format!("# {s}"), Block::Head(s) => format!("## {s}"), Block::Text(s) => at(s), Block::Item(k, n, s) => format!("**{n}** {}{}", at(s), if *k == Kind::Proof { " ∎" } else { "" }), _ => String::new() }).collect::<Vec<_>>().join("\n\n")
}

impl Desk {
    fn open() -> Desk {
        let (tx, rx) = engine::start(|| ());
        let seen: Arc<Mutex<Seen>> = Arc::default();
        let s = seen.clone();
        std::thread::spawn(move || for e in rx {
            let mut s = s.lock().unwrap_or_else(|e| e.into_inner());
            match e {
                Event::Lean { loading, .. } => s.lean = loading,
                Event::Mic { loading, .. } => s.voice = loading,
                Event::Speech { loading, .. } => s.live = loading,
                Event::Models(l) => s.models = Some(l),
                Event::Failed(e) | Event::Note(e) => s.fault = e,
                _ => {}
            }
        });
        Desk { tx: Mutex::new(tx), seen }
    }
    fn seen(&self) -> std::sync::MutexGuard<'_, Seen> { self.seen.lock().unwrap_or_else(|e| e.into_inner()) }
    fn send(&self, c: Cmd) -> Result<(), String> {
        let (a, b) = channel();
        { let t = self.tx.lock().unwrap_or_else(|e| e.into_inner()); self.seen().fault.clear(); let _ = t.send(c); let _ = t.send(Cmd::Sync(a)); }
        b.recv_timeout(Duration::from_secs(60)).map_err(|_| "the engine did not answer")?;
        std::thread::sleep(Duration::from_millis(30));
        match std::mem::take(&mut self.seen().fault) { e if e.is_empty() => Ok(()), e => Err(words(e)) }
    }
    fn agents(&self) -> V {
        let l = ai::picks(&store::load("ai.json"));
        let links: Vec<Link> = std::thread::scope(|s| (0..3).map(|t| { let on = l.iter().any(|a| a.cli == t); s.spawn(move || if on { ai::link(t) } else { Link::Ready }) }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap_or(Link::Missing)).collect());
        l.iter().enumerate().map(|(i, a)| {
            let link = links[a.cli];
            let own = a.key || !a.base.is_empty();
            let ok = link == Link::Ready && (!own || a.key) || link == Link::Out && a.key;
            crate::obj! { "agent" => i + 1, "cli" => TOOL_NAMES[a.cli], "model" => &a.model, "base" => &a.base, "key" => a.key, "cli_state" => match link { Link::Ready => "ready", Link::Missing => "missing", Link::Out => "signed out" }, "ready" => ok }
        }).collect::<Vec<_>>().into()
    }
    fn status(&self) -> V {
        let (agents, have) = (self.agents(), engine::ready());
        let v = store::load("voice.json");
        let ear = ear::chosen();
        let s = self.seen();
        let mut next: Vec<V> = vec![];
        if !have { next.push(if s.lean.is_some() { "Lean and Mathlib are downloading; call `status` again later".into() } else { format!("install_lean ({}; ask the user first). Plane geometry works without it; everything else needs it", setup::SIZE).into() }) }
        for a in agents.list().iter().filter(|a| !a.b("ready")) {
            let (n, c) = (a.i("agent"), a.s("cli").split(' ').next().unwrap_or("").to_lowercase());
            next.push(match a.s("cli_state") { "ready" => format!("agent {n} has an API address but no key: the user runs `agent_key {n}` in their terminal"), st => format!("agent {n}: {} is {st}: `agent_login` with cli {c}, or another agent_set", a.s("cli")) }.into())
        }
        let some = agents.list().iter().any(|a| a.b("ready"));
        crate::obj! { "ready" => some, "next" => next, "version" => env!("CARGO_PKG_VERSION"),
            "lean" => crate::obj! { "ready" => have, "lean" => lean::exe("lean").is_some(), "mathlib" => lean::has_mathlib(), "downloading_percent" => s.lean.map(|n| n as f64) }, "agents" => agents,
            "voice_input" => crate::obj! { "language" => ear.map_or("no", |i| ear::TONGUES[i].1), "ready" => ear.is_some_and(ear::ready), "downloading_percent" => s.voice.map(|n| n as f64) },
            "live_chat" => crate::obj! { "on" => v.b("live"), "voice" => &say::names()[say::index(v.s("who"))].0, "ready" => say::ready(), "downloading_percent" => s.live.map(|n| n as f64) },
            "running" => Project::all().iter().filter(|p| engine::busy(&p.id)).map(|p| V::from(&p.id)).collect::<Vec<_>>(), "data" => store::dir().display().to_string() }
    }
    fn able(&self) -> Result<(), String> { if engine::ready() { Ok(()) } else { Err("Lean and Mathlib are not on this computer yet: `status` shows what to do".into()) } }
    fn call(&self, name: &str, a: &V) -> Res {
        let id = || open(a.s("id"));
        let files: Vec<String> = a.get("files").list().iter().map(|f| f.str().to_string()).collect();
        let agent = || -> Result<usize, String> { let n = ai::picks(&store::load("ai.json")).len(); let i = a.i("agent"); if i >= 1 && i as usize <= n { Ok(i as usize - 1) } else { Err(format!("agent must be from 1 to {n}")) } };
        Ok(match name {
            "guide" => crate::obj! { "text" => guide() },
            "status" => self.status(),
            "install_lean" => { if engine::ready() { return Ok(self.status()) } self.send(Cmd::Lean(true))?; self.seen().lean.get_or_insert(0); crate::obj! { "started" => true, "next" => "call `status` for the percentage" } }
            "cancel_install" => { self.send(Cmd::Lean(false))?; self.seen().lean = None; crate::obj! { "stopped" => true } }
            "agents" => crate::obj! { "agents" => self.agents() },
            "agent_add" => { if ai::picks(&store::load("ai.json")).len() >= ai::MOST { return Err(format!("{} agents at most", ai::MOST)) } self.send(Cmd::Agent(0, Tweak::More))?; crate::obj! { "agents" => self.agents() } }
            "agent_set" => {
                let i = agent()?;
                let base = a.s("base").trim();
                if !base.is_empty() && !base.starts_with("https://") && !base.starts_with("http://127.0.0.1") && !base.starts_with("http://localhost") { return Err("base must begin with https://".into()) }
                if a.has("cli") { let t = tool(a.s("cli"))?; if ai::picks(&store::load("ai.json"))[i].cli != t { self.send(Cmd::Agent(i, Tweak::Cli(t)))? } }
                if a.has("base") { self.send(Cmd::Agent(i, Tweak::Base(base.into())))? }
                if a.has("model") { self.send(Cmd::Agent(i, Tweak::Model(a.s("model").trim().into())))? }
                crate::obj! { "agents" => self.agents() }
            }
            "agent_remove" => { let i = agent()?; if ai::picks(&store::load("ai.json")).len() < 2 { return Err("the last agent cannot be removed".into()) } self.send(Cmd::Agent(i, Tweak::Less))?; crate::obj! { "agents" => self.agents() } }
            "agent_login" => { self.send(Cmd::Repair(tool(a.s("cli"))?))?; crate::obj! { "opened" => true, "next" => "the user finishes in the new window, then call `status`" } }
            "models" => {
                self.seen().models = None;
                self.send(Cmd::Agent(usize::MAX, Tweak::Less))?;
                let t = Instant::now();
                while self.seen().models.is_none() && t.elapsed().as_secs() < 40 { std::thread::sleep(Duration::from_millis(100)) }
                let l = self.seen().models.clone().ok_or("the list did not arrive; try again")?;
                crate::obj! { "models" => l.iter().enumerate().map(|(i, l)| crate::obj! { "agent" => i + 1, "models" => l.iter().map(V::from).collect::<Vec<_>>() }).collect::<Vec<_>>() }
            }
            "solve" => {
                let mut p = Project::with(a.s("problem"), tongue(a.s("lang"))?, &files).map_err(words)?;
                p.until = until(a)?;
                p.save().map_err(|e| e.to_string())?;
                self.send(Cmd::Go(p.id.clone()))?;
                full(&open(&p.id)?)
            }
            "feed" => {
                if a.s("step").trim() != STEPS[0] { self.able()? }
                let (at, end, input) = (step(a.s("step"))?, until(a)?, a.s("input"));
                if end > 0 && end <= at { return Err("until comes before step".into()) }
                let old = !a.s("id").is_empty();
                let mut p = if old { id()? } else if input.trim().is_empty() { return Err("feed needs input, or the id of a problem".into()) } else { let mut p = Project::new(if a.s("problem").trim().is_empty() { input } else { a.s("problem") }.trim().into(), tongue(a.s("lang"))?); (p.pasted, p.settled) = (at > 0 && a.s("problem").trim().is_empty(), true); p };
                self.free(&p.id)?;
                if engine::busy(&p.id) { return Err("this problem is running; `stop` it first".into()) }
                if old && a.has("lang") { p.lang = tongue(a.s("lang"))?; }
                if at == 0 { let s = if input.trim().is_empty() { p.input.clone() } else { input.trim().into() }; if old { p.restart(&s) } }
                else {
                    let code = if !input.trim().is_empty() { input.to_string() } else if at == 1 { p.claim.clone() } else { p.code.clone() };
                    flow::feed(&mut p, at, &code, a.s("words")).map_err(words)?;
                }
                p.until = end;
                let id = p.id.clone();
                p.save().map_err(|e| e.to_string())?;
                self.send(Cmd::Put(Box::new(p)))?;
                full(&open(&id)?)
            }
            "chat" if a.s("id").is_empty() => {
                let p = Project::with(a.s("message"), tongue(a.s("lang"))?, &files).map_err(words)?;
                p.save().map_err(|e| e.to_string())?;
                self.send(if p.settled { Cmd::Go(p.id.clone()) } else { Cmd::Answer(p.id.clone()) })?;
                full(&open(&p.id)?)
            }
            "chat" => { let p = id()?; self.free(&p.id)?; self.send(Cmd::Say(p.id.clone(), a.s("message").into(), files))?; full(&open(&p.id)?) }
            "wait" => { let p = id()?; let t = Instant::now(); let most = match a.i("seconds") { 0 => 45, n => n.clamp(1, 50) }; while engine::busy(&p.id) && (t.elapsed().as_secs() as i64) < most { std::thread::sleep(Duration::from_millis(250)) } full(&open(&p.id)?) }
            "list" => crate::obj! { "problems" => Project::all().iter().map(state).collect::<Vec<_>>() },
            "show" => {
                let p = id()?;
                let lines = |l: &[engine::project::Line]| l.iter().map(|l| format!("[{}{}] {}", l.who, if l.kind.is_empty() { String::new() } else { format!(" · {}", l.kind) }, l.text)).collect::<Vec<_>>().join("\n\n");
                match a.s("part") {
                    "" | "state" => full(&p),
                    "text" => { let p = version(p, a)?; if p.text.proof.is_empty() && p.text.cards.is_empty() { return Err("not explained yet".into()) } crate::obj! { "text" => lang::within(p.tongue, || prose(&p)) } }
                    "lean" => crate::obj! { "text" => if !p.geo.is_empty() { engine::geo::script(&p.geo) } else if p.code.is_empty() { p.claim.clone() } else { p.code.clone() }, "proven" => p.solved() },
                    "chat" => crate::obj! { "text" => lines(&p.chat) },
                    "council" => crate::obj! { "text" => lines(&p.log[p.log.len().saturating_sub(60)..]) },
                    "graph" => p.graph.dump(),
                    _ => return Err("part must be state, text, lean, chat, council or graph".into()),
                }
            }
            "resume" => { let mut p = id()?; self.free(&p.id)?; if a.has("until") && !engine::busy(&p.id) { p.until = until(a)?; self.send(Cmd::Put(Box::new(p.clone())))? } else { self.send(Cmd::Go(p.id.clone()))? } full(&open(&p.id)?) }
            "stop" => { let p = id()?; if !engine::busy(&p.id) { return Ok(full(&p)) } self.send(Cmd::Halt(p.id.clone()))?; let t = Instant::now(); while engine::busy(&p.id) && t.elapsed().as_secs() < 30 { std::thread::sleep(Duration::from_millis(200)) } full(&open(&p.id)?) }
            "translate" => { let p = id()?; if p.stage < STAGES { return Err("not finished yet".into()) } self.free(&p.id)?; let l = tongue(a.s("lang"))?; self.send(Cmd::Tell(p.id.clone(), l))?; let mut v = full(&open(&p.id)?); v.set("lang", lang::CODES[l]); v }
            "export" => {
                let (p, to) = (version(id()?, a)?, std::path::PathBuf::from(a.s("path")));
                if !to.is_absolute() { return Err("path must be absolute".into()) }
                let b = match to.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
                    "lean" if !p.code.is_empty() => format!("{}\n{}", lean::header(), p.code).into_bytes(),
                    "pdf" | "tex" | "lean" if engine::busy(&p.id) || !paper::ready(&p) => return Err("not finished yet".into()),
                    "lean" => return Err("solved by the geometry prover, so there is no Lean file; `show` part lean gives the checked steps".into()),
                    "pdf" => lang::within(p.tongue, || { let (mut f, l) = (Fonts::default(), paper::blocks(&p)); let (g, c) = pages(&mut f, &tex(&l, p.tongue))?; paper::file(&mut f, &l, &g, c) }).ok_or("the page could not be made")?,
                    "tex" => lang::within(p.tongue, || tex(&paper::blocks(&p), p.tongue)).into_bytes(),
                    _ => return Err("path must end in .pdf, .tex or .lean".into()),
                };
                std::fs::OpenOptions::new().write(true).create_new(true).open(&to).and_then(|mut f| f.write_all(&b)).map_err(|e| format!("{}: {e}", to.display()))?;
                crate::obj! { "saved" => to.display().to_string(), "bytes" => b.len(), "proven" => p.solved() }
            }
            "delete" => { let p = id()?; self.free(&p.id)?; self.send(Cmd::Delete(p.id.clone()))?; let t = Instant::now(); while Project::open(&p.id).is_some() { if t.elapsed().as_secs() > 60 { return Err("could not be deleted".into()) } std::thread::sleep(Duration::from_millis(50)) } crate::obj! { "deleted" => &p.id } }
            "lean_check" => { self.able()?; let c = lean::body(a.s("code")); lean::guard(&c).map_err(words)?; let r = lean::check(&c, false, &|| false).map_err(words)?; crate::obj! { "ok" => r.ok, "text" => r.say(6000) } }
            "lean_search" => { self.able()?; crate::obj! { "text" => mathlib::search(a.s("words"), 30).join("\n") } }
            "voices" => crate::obj! { "input" => ear::TONGUES.iter().map(|t| crate::obj! { "tag" => t.1, "name" => t.0 }).collect::<Vec<_>>(), "live" => say::names().iter().map(|n| crate::obj! { "name" => &n.0, "kind" => lang::reader(&n.1) }).collect::<Vec<_>>() },
            "voice_input" => { let s = a.s("language"); let i = if s == "no" { None } else { Some(ear::TONGUES.iter().position(|t| t.1 == s).ok_or("no such language; see `voices`")?) }; self.send(Cmd::Voice(i))?; if i.is_some_and(|i| !ear::ready(i)) { self.seen().voice.get_or_insert(0); } self.status().get("voice_input").clone() }
            "live_chat" => {
                if !a.s("voice").is_empty() { let i = say::names().iter().position(|n| n.0 == a.s("voice")).ok_or("no such voice; see `voices`")?; self.send(Cmd::Who(i))? }
                self.send(Cmd::Speech(a.b("on")))?;
                self.status().get("live_chat").clone()
            }
            "config" => {
                let mut v = store::load("config.json");
                if !matches!(v, V::Obj(_)) { v = crate::obj! {} }
                if a.has("language") { v.set("lang", lang::CODES[tongue(a.s("language"))?]); }
                if a.has("dark") { v.set("dark", a.b("dark")); }
                if a.has("language") || a.has("dark") { self.send(Cmd::Save(v.clone()))? }
                if a.has("online") { self.send(Cmd::Online(a.b("online")))? }
                if a.has("polish") { self.send(Cmd::Polish(a.b("polish")))? }
                crate::obj! { "online" => ai::online(), "polish" => ai::polish(), "language" => if v.s("lang").is_empty() { lang::CODES[lang::now()] } else { v.s("lang") }, "dark" => v.get("dark").clone() }
            }
            "log" => { let l = log::past(); let n = match a.i("lines") { n if n > 0 => n as usize, _ => 50 }; crate::obj! { "text" => l[l.len().saturating_sub(n)..].iter().map(|r| format!("{} {} {}", r.clock(), r.who, r.text)).collect::<Vec<_>>().join("\n") } }
            _ => return Err(format!("no such command: {name}")),
        })
    }
    fn free(&self, id: &str) -> Result<(), String> { if engine::elsewhere(id) { Err("this problem is running in another window of the app; `stop` it first".into()) } else { Ok(()) } }
}
fn run(d: &Desk, name: &str, a: &V) -> Res {
    let c = LIST.iter().find(|c| c.0 == name).ok_or(format!("no such command: {name}; see `guide`"))?;
    if let V::Obj(o) = a { for (k, v) in o {
        let p = c.2.iter().find(|p| p.0 == k).ok_or(format!("{name} has no argument {k}"))?;
        let ok = match p.1 { S => matches!(v, V::Str(_)), N => matches!(v, V::Num(_)), B => matches!(v, V::Bool(_)), L => matches!(v, V::Arr(_)) };
        if !ok { return Err(format!("{k} must be {}", kind(p.1))) }
    } }
    for p in c.2 { if p.2 && (!a.has(p.0) || p.1 == S && a.s(p.0).trim().is_empty()) { return Err(format!("{name} needs {}: {}", p.0, p.3)) } }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| d.call(name, a))).unwrap_or_else(|_| Err(words("CRASH".into())))
}
fn kind(k: Is) -> &'static str { match k { S => "string", N => "number", B => "boolean", L => "array" } }

fn list() -> V {
    LIST.iter().map(|(n, d, l)| {
        let mut p = crate::obj! {};
        for a in *l { let mut o = crate::obj! { "type" => kind(a.1), "description" => a.3 }; if a.1 == L { o.set("items", crate::obj! { "type" => "string" }); } p.set(a.0, o); }
        let read = matches!(*n, "guide" | "status" | "agents" | "models" | "wait" | "list" | "show" | "lean_check" | "lean_search" | "voices" | "log");
        crate::obj! { "name" => *n, "description" => *d, "inputSchema" => crate::obj! { "type" => "object", "properties" => p, "required" => l.iter().filter(|a| a.2).map(|a| V::from(a.0)).collect::<Vec<_>>(), "additionalProperties" => false }, "annotations" => crate::obj! { "readOnlyHint" => read, "destructiveHint" => *n == "delete" } }
    }).collect::<Vec<_>>().into()
}
fn rpc(d: &Desk, v: &V) -> Option<V> {
    if !v.has("id") { return None }
    let r = match v.s("method") {
        "initialize" => { let w = v.at("params.protocolVersion").str(); crate::obj! { "protocolVersion" => if w.is_empty() { "2025-06-18" } else { w }, "capabilities" => crate::obj! { "tools" => crate::obj! {} }, "serverInfo" => crate::obj! { "name" => ID, "title" => NAME, "version" => env!("CARGO_PKG_VERSION") }, "instructions" => guide() } }
        "ping" => crate::obj! {},
        "tools/list" => crate::obj! { "tools" => list() },
        "tools/call" => {
            let none = crate::obj! {};
            let a = v.at("params.arguments");
            let r = run(d, v.at("params.name").str(), if matches!(a, V::Obj(_)) { a } else { &none });
            let bad = r.is_err();
            crate::obj! { "content" => vec![crate::obj! { "type" => "text", "text" => match r { Ok(v) => plain(&v), Err(e) => e } }], "isError" => bad }
        }
        _ => return Some(crate::obj! { "jsonrpc" => "2.0", "id" => v.get("id").clone(), "error" => crate::obj! { "code" => -32601, "message" => "unknown method" } }),
    };
    Some(crate::obj! { "jsonrpc" => "2.0", "id" => v.get("id").clone(), "result" => r })
}
fn plain(v: &V) -> String { match v { V::Obj(o) if o.len() == 1 && o[0].0 == "text" => o[0].1.str().into(), _ => v.dump() } }
fn mcp() {
    let d = Arc::new(Desk::open());
    let mut l = vec![];
    for s in std::io::stdin().lock().lines() {
        let Ok(s) = s else { break };
        if s.trim().is_empty() { continue }
        let Some(v) = parse(&s) else { say_line(&crate::obj! { "jsonrpc" => "2.0", "id" => V::Null, "error" => crate::obj! { "code" => -32700, "message" => "not JSON" } }); continue };
        let d = d.clone();
        l.push(std::thread::spawn(move || if let Some(r) = rpc(&d, &v) { say_line(&r) }));
        l.retain(|h| !h.is_finished());
    }
    for h in l { let _ = h.join(); }
}
fn say_line(v: &V) { let mut o = std::io::stdout().lock(); let _ = writeln!(o, "{}", v.dump()); let _ = o.flush(); }

fn serve(port: u16) -> i32 {
    let l = match std::net::TcpListener::bind(("127.0.0.1", port)) { Ok(l) => l, Err(e) => { eprintln!("port {port}: {e}"); return 1 } };
    let token = std::env::var("GALOA_TOKEN").ok().filter(|t| t.len() >= 16).unwrap_or_else(tools::code);
    println!("http://127.0.0.1:{port}\nAuthorization: Bearer {token}");
    web(l, token, Arc::new(Desk::open()));
    0
}
fn web(l: std::net::TcpListener, token: String, d: Arc<Desk>) {
    static NOW: AtomicUsize = AtomicUsize::new(0);
    for s in l.incoming().flatten() {
        if NOW.fetch_add(1, SeqCst) >= 32 { NOW.fetch_sub(1, SeqCst); continue }
        let (d, token) = (d.clone(), token.clone());
        std::thread::spawn(move || {
            let mut s = s;
            let _ = one(&mut s, &token, &d);
            NOW.fetch_sub(1, SeqCst);
        });
    }
}
fn one(s: &mut std::net::TcpStream, token: &str, d: &Desk) -> Option<()> {
    let (head, body) = tools::request(s)?;
    let mut first = head.lines().next()?.split(' ');
    let (way, path) = (first.next()?, first.next()?);
    let auth = head.lines().filter_map(|l| l.split_once(':')).find(|h| h.0.eq_ignore_ascii_case("authorization")).map_or("", |h| h.1.trim());
    let want = format!("Bearer {token}");
    let good = auth.len() == want.len() && auth.bytes().zip(want.bytes()).fold(0, |a, (x, y)| a | (x ^ y)) == 0;
    let fail = |s: &str| crate::obj! { "error" => s };
    let (code, v) = if !good { ("401 Unauthorized", fail("missing or wrong token")) } else {
        match (way, path) {
            ("GET", "/v1") => ("200 OK", crate::obj! { "commands" => list() }),
            ("POST", "/mcp") => match parse(&String::from_utf8_lossy(&body)) { Some(v) => match rpc(d, &v) { Some(r) => ("200 OK", r), None => ("202 Accepted", V::Null) }, None => ("400 Bad Request", fail("not JSON")) },
            ("POST", p) if p.starts_with("/v1/") => {
                let n = &p[4..];
                let v = if body.iter().all(|b| b.is_ascii_whitespace()) { Some(crate::obj! {}) } else { parse(&String::from_utf8_lossy(&body)).filter(|v| matches!(v, V::Obj(_))) };
                match v { None => ("400 Bad Request", fail("the body must be a JSON object")), Some(_) if !LIST.iter().any(|c| c.0 == n) => ("404 Not Found", fail("no such command")), Some(v) => match run(d, n, &v) { Ok(v) => ("200 OK", v), Err(e) => ("422 Unprocessable Content", fail(&e)) } }
            }
            _ => ("404 Not Found", fail("use GET /v1, POST /v1/<command> or POST /mcp")),
        }
    };
    let o = if v == V::Null { String::new() } else { v.dump() };
    write!(s, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{o}", o.len()).ok()?;
    s.flush().ok()
}

fn help() -> String {
    let l: String = LIST.iter().map(|(n, d, a)| { let a: String = a.iter().map(|p| if p.2 { format!(" <{}>", p.0) } else { format!(" [--{} …]", p.0) }).collect(); format!("  {n}{a}\n      {d}\n") }).collect();
    format!("{NAME} {}\n\n  {ID} <command> [arguments] [--json]\n\n{l}{ONLY}\nA single - reads that argument from standard input.\n", env!("CARGO_PKG_VERSION"))
}
fn args(name: &str, l: &[String]) -> Res {
    let c = LIST.iter().find(|c| c.0 == name).ok_or(format!("no such command: {name}"))?;
    let (mut o, mut it) = (crate::obj! {}, l.iter());
    while let Some(s) = it.next() {
        let (p, v) = match s.strip_prefix("--") {
            Some(k) => { let (k, v) = k.split_once('=').map_or((k, None), |(k, v)| (k, Some(v.to_string()))); let p = c.2.iter().find(|p| p.0 == k).ok_or(format!("{name} has no --{k}"))?; (p, match v { Some(v) => v, None => it.next().ok_or(format!("--{k} needs a value"))?.clone() }) }
            None => (c.2.iter().find(|p| !o.has(p.0) || p.1 == L).ok_or(format!("too many arguments: {s}"))?, s.clone()),
        };
        let v = if v == "-" { let mut t = String::new(); std::io::stdin().read_to_string(&mut t).map_err(|e| e.to_string())?; t } else { v };
        let v = match p.1 {
            S => V::from(v), N => V::Num(v.parse().map_err(|_| format!("{} must be a number", p.0))?),
            B => V::Bool(match v.as_str() { "true" | "on" | "yes" => true, "false" | "off" | "no" => false, _ => return Err(format!("{} must be true or false", p.0)) }),
            L => { let mut l = o.get(p.0).list().to_vec(); l.push(std::path::absolute(&v).map_or(v, |p| p.display().to_string()).into()); l.into() }
        };
        o.set(p.0, v);
    }
    if name == "export" && !o.s("path").is_empty() { let p = std::path::absolute(o.s("path")).map_err(|e| e.to_string())?; o.set("path", p.display().to_string()); }
    Ok(o)
}
fn human(v: &V, pad: usize) -> String {
    let gap = " ".repeat(pad);
    match v {
        V::Obj(o) => o.iter().filter(|(_, v)| !matches!(v, V::Null)).map(|(k, v)| match v { V::Obj(_) => format!("{gap}{k}:\n{}", human(v, pad + 2)), V::Arr(a) if a.is_empty() => format!("{gap}{k}: -\n"), V::Arr(_) => format!("{gap}{k}:\n{}", human(v, pad + 2)), V::Str(s) if s.contains('\n') => format!("{gap}{k}:\n{}\n", s.lines().map(|l| format!("{gap}  {l}")).collect::<Vec<_>>().join("\n")), _ => format!("{gap}{k}: {}\n", v.as_text()) }).collect(),
        V::Arr(a) => a.iter().map(|v| match v { V::Obj(_) => { let s = human(v, pad + 2); format!("{gap}- {}", s.trim_start()) } _ => format!("{gap}- {}\n", v.as_text()) }).collect(),
        _ => format!("{gap}{}\n", v.as_text()),
    }
}
fn stay(d: &Desk, name: &str, v: V) -> Res {
    let mut was = String::new();
    let mut tell = |s: String| if s != was { eprintln!("{s}"); was = s };
    match name {
        "solve" | "feed" | "chat" | "resume" | "translate" => {
            let id = v.s("id").to_string();
            tell(format!("id {id}"));
            loop { let p = open(&id)?; if !engine::busy(&id) { if name == "translate" && !full(&p).get("texts").list().iter().any(|l| l.str() == v.s("lang")) { return Err(p.log.last().map_or("CRASH".into(), |l| words(l.text.clone()))) } return Ok(full(&p)) } tell(format!("{} ({}/{STAGES})", state(&p).s("step"), p.stage)); std::thread::sleep(Duration::from_secs(1)) }
        }
        "install_lean" | "voice_input" | "live_chat" => {
            loop { let n = { let s = d.seen(); if !s.fault.is_empty() { return Err(words(s.fault.clone())) } s.lean.or(s.voice).or(s.live) }; let Some(n) = n else { break }; tell(format!("{n}%")); std::thread::sleep(Duration::from_millis(500)) }
            Ok(d.status())
        }
        _ => Ok(v),
    }
}
pub fn main() -> Option<i32> {
    let mut l: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let name = l.first()?.trim_start_matches("--").replace('-', "_");
    let known = LIST.iter().any(|c| c.0 == name) || matches!(name.as_str(), "help" | "mcp" | "serve" | "agent_key" | "version");
    if !known && l[0].starts_with("--") { return None }
    crate::os::console();
    l.remove(0);
    let json = l.iter().position(|a| a == "--json").map(|i| l.remove(i)).is_some();
    let r = match name.as_str() {
        "help" => { print!("{}", help()); return Some(0) }
        "version" => { println!("{}", env!("CARGO_PKG_VERSION")); return Some(0) }
        "mcp" => { mcp(); return Some(0) }
        "serve" => { let p = l.iter().skip_while(|a| *a != "--port").nth(1).map_or(Ok(8710), |p| p.parse()); return Some(match p { Ok(p) => serve(p), Err(_) => { eprintln!("--port must be a number"); 2 } }) }
        "agent_key" => key(&l),
        _ if !known => { eprintln!("no such command: {name}\n"); eprint!("{}", help()); return Some(2) }
        _ => args(&name, &l).and_then(|a| { let d = Desk::open(); let v = run(&d, &name, &a)?; stay(&d, &name, v) }),
    };
    Some(match r { Ok(v) => { if json { println!("{}", v.dump()) } else { let s = plain(&v); println!("{}", if s.starts_with('{') { human(&v, 0) } else { s }.trim_end()) } 0 } Err(e) => { if json { println!("{}", crate::obj! { "error" => &e }.dump()) } else { eprintln!("{e}") } 1 } })
}
fn key(l: &[String]) -> Res {
    let n = ai::picks(&store::load("ai.json")).len();
    let i = l.first().and_then(|a| a.parse::<usize>().ok()).filter(|i| (1..=n).contains(i)).ok_or(format!("agent_key needs an agent number from 1 to {n}"))?;
    eprint!("API key for agent {i}, then Enter: ");
    let mut s = String::new();
    std::io::stdin().lock().read_line(&mut s).map_err(|e| e.to_string())?;
    let d = Desk::open();
    d.send(Cmd::Key(i - 1, Secret::new(s.trim().into())))?;
    Ok(crate::obj! { "agents" => d.agents() })
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn reads_arguments() {
        let go = |n: &str, l: &[&str]| args(n, &l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let v = go("solve", &["1+1=2", "--lang", "vi", "--files=a.png", "--files", "b.pdf"]).unwrap();
        assert!(v.s("problem") == "1+1=2" && v.s("lang") == "vi" && v.get("files").list().len() == 2);
        assert!(go("live_chat", &["on"]).unwrap().b("on") && go("wait", &["ab", "9"]).unwrap().i("seconds") == 9);
        for (n, l) in [("wait", &["a", "x"][..]), ("list", &["a"]), ("feed", &["--stop", "x"]), ("show", &["--no", "x"]), ("la", &[])] { assert!(go(n, l).is_err(), "{n}") }
        let mut names: Vec<_> = LIST.iter().map(|c| c.0).collect(); names.sort(); names.dedup(); assert_eq!(names.len(), LIST.len());
    }
    #[test] fn speaks_mcp_and_http() {
        let d = Arc::new(Desk::open());
        let ask = |s: &str| rpc(&d, &parse(s).unwrap());
        assert!(ask(r#"{"method":"notifications/initialized"}"#).is_none());
        let hi = ask(r#"{"id":1,"method":"initialize","params":{}}"#).unwrap();
        assert!(hi.at("result.instructions").str().contains("FIRST TIME") && hi.at("result.serverInfo.name").str() == ID);
        assert_eq!(ask(r#"{"id":2,"method":"tools/list"}"#).unwrap().at("result.tools").list().len(), LIST.len());
        let call = |n: &str, a: &str| { let r = ask(&format!(r#"{{"id":3,"method":"tools/call","params":{{"name":"{n}","arguments":{a}}}}}"#)).unwrap(); (r.at("result.isError") == &V::Bool(true), r.at("result.content").list()[0].s("text").to_string()) };
        for (n, a) in [("la", "{}"), ("wait", "{}"), ("wait", r#"{"id":"../../x"}"#), ("show", r#"{"id":"abc123def"}"#), ("wait", r#"{"id":7}"#), ("agent_set", r#"{"agent":99}"#), ("export", r#"{"id":"..","path":"x.pdf"}"#), ("list", r#"{"x":1}"#), ("feed", r#"{"step":"sort","input":"x"}"#), ("feed", r#"{"step":"lemmas"}"#), ("feed", r#"{"step":"shorten","input":"theorem a : 1 = 1 := rfl","until":"solve"}"#), ("solve", r#"{"problem":"x","until":"la"}"#)] { let r = call(n, a); assert!(r.0 && !r.1.is_empty(), "{n} {a}: {}", r.1) }
        assert!(!call("guide", "{}").0 && !call("voices", "{}").0);
        assert!(!format!("{}{}", guide(), list().dump()).contains("agent_key\"}"));
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let k = d.clone();
        std::thread::spawn(move || web(l, "test-code-one-two-three".into(), k));
        let get = |way: &str, path: &str, t: &str, b: &str| { let mut s = std::net::TcpStream::connect(at).unwrap(); write!(s, "{way} {path} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {t}\r\nContent-Length: {}\r\n\r\n{b}", b.len()).unwrap(); let mut o = String::new(); s.read_to_string(&mut o).unwrap(); o };
        let t = "test-code-one-two-three";
        assert!(get("GET", "/v1", "test-code-one-two-threx", "").starts_with("HTTP/1.1 401"));
        assert!(get("GET", "/v1", t, "").contains("install_lean"));
        assert!(get("POST", "/v1/voices", t, "").contains("vi") && get("POST", "/v1/wait", t, "{}").starts_with("HTTP/1.1 422") && get("POST", "/v1/missing", t, "{}").starts_with("HTTP/1.1 404") && get("POST", "/v1/list", t, "[").starts_with("HTTP/1.1 400"));
        assert!(get("POST", "/mcp", t, r#"{"id":1,"method":"ping"}"#).contains("result"));
    }
}
