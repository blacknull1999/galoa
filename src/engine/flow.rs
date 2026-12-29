use super::{hash, agent::{self, End, Job, Mail, Session}, ai::{self, Ai, Stop}, geo, memory::{Memory, Scene}, graph::{same_claim, short, Graph, Raw, State, SOUND}, json::V, lean, mathlib, project::{cut, links, Card, Project, Text, STAGES, STEPS}, prompts, chat::Room};
use std::{collections::{HashMap, HashSet}, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Arc, Mutex}};

pub struct Run { pub ais: Vec<Arc<Ai>>, pub down: AtomicUsize, pub room: Arc<Room>, pub stop: Stop, pub mail: Mail }
type Res<T> = Result<T, String>;
const GROUP: usize = 3;
const LANES: usize = 3;
fn born(block: &str, name: &str) -> Vec<String> { let code = lean::plain(block); let mut w = code.split_whitespace().peekable(); let mut o = vec![]; while let Some(x) = w.next() { if matches!(x, "theorem" | "lemma") { if let Some(n) = w.peek() { let n = n.trim_end_matches(':').to_string(); if n != short(name) && !o.contains(&n) { o.push(n) } } } } o }
fn led(s: &str, todo: &[String]) -> Vec<(String, bool, String)> { tags(s, "order").into_iter().filter_map(|(a, b)| { let n = attr(a, "name"); let by = match attr(a, "do") { "prove" => true, "split" => false, _ => return None }; todo.iter().find(|t| *t == n).map(|t| (t.clone(), by, b.trim().into())) }).collect() }
struct Slot { before: String, decl: String, after: String }
impl Slot {
    fn new(code: &str, raw: &Raw, name: &str) -> Res<Slot> {
        let d = raw.find(name).ok_or_else(|| format!("`{name}` not found"))?;
        let l: Vec<&str> = code.lines().collect();
        let (a, b) = (d.from.max(1) - 1, d.to.min(l.len()));
        if a >= b { return Err(format!("`{name}` not found")) }
        Ok(Slot { before: l[..a].join("\n"), decl: l[a..b].join("\n"), after: l[b..].join("\n") })
    }
    fn with(&self, block: &str) -> String { [&self.before, block, &self.after].into_iter().filter(|s| !s.trim().is_empty()).map(|s| s.trim_matches('\n')).collect::<Vec<_>>().join("\n\n") }
}
pub const SURE: &str = "LEAN|";
const FACTS: usize = 4_000;
const CHAIN: usize = 30_000;
fn denial(code: &str, name: &str, body: &str) -> String { format!("{}\n\ntheorem goal_is_false : ¬ (type_of% @{name}) := by\n{}\n", code.trim_end(), body.lines().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n")) }
fn denied(r: &Raw) -> Res<()> {
    let d = r.find("goal_is_false").ok_or("the theorem goal_is_false is missing")?;
    if d.axioms.iter().any(|a| !SOUND.contains(&&**a)) { return Err("the proof of the negation must be complete, without `sorry`".into()) }
    Ok(())
}
fn tag(name: &str) -> String { short(name).chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect() }
#[derive(Default)] struct Stall { last: String, times: usize }
impl Stall {
    fn hit(&mut self, e: &str) -> usize {
        let key: String = e.chars().filter(|c| !c.is_ascii_digit() && !c.is_whitespace()).take(600).collect();
        self.times = if key == self.last { self.times + 1 } else { 1 };
        self.last = key;
        self.times
    }
}
fn few(found: Vec<String>) -> Vec<String> {
    let mut size = 0;
    found.iter().map(|x| cut(x, 240)).take_while(|x| { size += x.len(); size <= FACTS }).collect()
}
fn cited(facts: &str) -> Vec<String> {
    facts.lines().filter_map(|l| l.strip_prefix("theorem ").or(l.strip_prefix("lemma "))?.split_whitespace().next()).filter(|n| lean::guard(n).is_ok()).map(String::from).collect()
}
fn starts(error: &str) -> String { error.lines().filter(|l| l.starts_with("- `")).map(|l| cut(l, 300)).collect::<Vec<_>>().join("\n") }
fn open(r: &Raw) -> Vec<String> { Graph::new(r, "", "goal").nodes.into_iter().filter(|n| n.state == State::Open).map(|n| n.name).collect() }
struct Head { pre: String, says: String, end: usize }
fn head(decl: &str) -> Option<Head> {
    let p = lean::plain(decl);
    let key = ["theorem", "lemma"].iter().filter_map(|k| p.match_indices(k).map(|x| (x.0, k.len())).find(|(i, n)| !p[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') && p[i + n..].starts_with(char::is_whitespace))).min()?;
    let from = key.0 + key.1 + p[key.0 + key.1..].find(|c: char| !c.is_whitespace())?;
    let name = from + p[from..].find(|c: char| c.is_whitespace() || "([{⦃:".contains(c))?;
    let mut deep = 0;
    let end = p[name..].char_indices().find(|(i, c)| { match c { '(' | '[' | '{' | '⟨' | '⦃' => deep += 1, ')' | ']' | '}' | '⟩' | '⦄' => deep -= 1, _ => {} } deep == 0 && p[name + i..].starts_with(":=") })?.0 + name;
    let pre = p[..key.0].trim();
    let pre = pre.rfind(" in").map_or(String::new(), |i| pre[..i + 3].to_string() + "\n");
    Some(Head { pre, says: decl[name..end].trim_end().into(), end })
}
fn fit(decl: &str, t: &str) -> Option<String> { Some(format!("{} := by\n{}", decl[..head(decl)?.end].trim_end(), indent(t))) }
fn indent(t: &str) -> String {
    let t = t.trim_matches('\n').trim_end();
    let s = t.trim_start();
    let t = match s.strip_prefix("by").filter(|r| r.starts_with(char::is_whitespace)) { Some(r) => r.trim_start_matches(' ').trim_matches('\n'), None => t };
    let l: Vec<&str> = t.lines().collect();
    let far = |s: &&str| s.len() - s.trim_start().len();
    let gap = l.iter().filter(|s| !s.trim().is_empty()).map(far).min().unwrap_or(0);
    let rest = l.iter().skip(1).filter(|s| !s.trim().is_empty()).map(far).min().unwrap_or(0);
    let gap = if gap == 0 && l.len() > 1 && s.starts_with("by") { rest } else { gap };
    l.iter().enumerate().map(|(i, s)| if s.trim().is_empty() { String::new() } else { format!("  {}", if i == 0 { s.trim_start() } else { &s[gap.min(far(s))..] }) }).collect::<Vec<_>>().join("\n")
}
fn tags<'a>(s: &'a str, k: &str) -> Vec<(&'a str, &'a str)> {
    let (a, b, mut o, mut r) = (format!("<{k}"), format!("</{k}>"), vec![], s);
    while let Some(i) = r.find(&a) {
        r = &r[i + a.len()..];
        if !r.starts_with(['>', ' ']) { continue }
        let (Some(j), Some(e)) = (r.find('>'), r.find(&b)) else { break };
        if j < e { o.push((&r[..j], r[j + 1..e].trim_matches('\n'))) }
        r = &r[e + b.len()..];
    }
    o
}
fn one<'a>(s: &'a str, k: &str) -> &'a str { tags(s, k).first().map_or("", |x| x.1.trim()) }
fn attr<'a>(s: &'a str, k: &str) -> &'a str { s.split_once(&format!("{k}=\"")).and_then(|x| x.1.split_once('"')).map_or("", |x| x.0) }
fn code_in(s: &str) -> Res<String> { let c = lean::body(tags(s, "lean").last().map_or("", |x| x.1)); if c.trim().is_empty() { Err("your answer has no <lean> part".into()) } else { Ok(c) } }
fn write(t: &Text, goal: &str) -> String {
    let mut o = format!("<title>{}</title>\n<abstract>{}</abstract>\n<problem>{}</problem>\n", t.title, t.subtitle, t.intro);
    for c in &t.cards { o += &if c.name == goal { format!("<theorem>{}</theorem>\n", c.text) } else { format!("<def name=\"{}\" title=\"{}\">\n{}\n</def>\n", c.name, c.title, c.text) } }
    for c in &t.proof { o += &if c.name == goal { format!("<proof>\n{}\n</proof>\n", c.text) } else { format!("<lemma name=\"{}\" title=\"{}\">\n{}\n</lemma>\n", c.name, c.title, c.text) } }
    o
}
pub fn read(s: &str, goal: &str) -> Text {
    let ok = |s: &str| s.trim().replace('$', "");
    let card = |name: &str, title: &str, text: &str| Card { name: name.into(), title: ok(title), text: ok(text) };
    let many = |k: &str| tags(s, k).into_iter().map(|(a, b)| card(attr(a, "name"), attr(a, "title"), b)).collect::<Vec<_>>();
    let main = |k: &str| Some(one(s, k)).filter(|x| !x.is_empty()).map(|x| card(goal, "", x));
    let all = if s.contains("</proof>") { main("proof") } else { Some(card(goal, "", s)).filter(|c| !c.text.is_empty()) };
    Text { title: ok(one(s, "title")), subtitle: ok(one(s, "abstract")), intro: ok(one(s, "problem")), cards: many("def").into_iter().chain(main("theorem")).collect(), proof: many("lemma").into_iter().chain(all).collect() }
}
fn brief(code: &str, r: &Raw, last: &str) -> String {
    let l: Vec<&str> = code.lines().collect();
    let end = r.find(last).map_or(l.len(), |d| d.to.min(l.len()));
    let mut o: Vec<String> = l[..end].iter().map(|s| s.to_string()).collect();
    for d in r.decls.iter().filter(|d| d.kind == "theorem" && d.from > 0 && d.to <= end && d.from <= d.to) {
        let s = l[d.from - 1..d.to].join("\n");
        let Some(h) = head(&s) else { continue };
        if s.trim_end().ends_with("sorry") || o[d.from - 1].is_empty() { continue }
        for x in &mut o[d.from - 1..d.to] { x.clear() }
        o[d.from - 1] = s[..h.end].trim_end().into();
    }
    let mut s = o.join("\n");
    while s.contains("\n\n\n") { s = s.replace("\n\n\n", "\n\n") }
    s.trim_matches('\n').into()
}
fn claim_of(code: &str, r: &Raw, goal: &str, stop: &Stop) -> String {
    let go = || -> Option<String> {
        let l: Vec<&str> = code.lines().collect();
        let cut = |d: &super::graph::Decl| l.get(d.from.max(1) - 1..d.to.min(l.len())).map(|x| x.join("\n"));
        let g = Graph::new(r, code, goal);
        let mut need = g.chain(g.goal?);
        need.sort_by_key(|&i| g.nodes[i].from);
        let mut o: Vec<String> = need.into_iter().filter(|&i| Some(i) != g.goal).map(|i| g.nodes[i].code.clone()).collect();
        let s = cut(r.find(goal)?)?;
        o.push(format!("{} := by sorry", s[..head(&s)?.end].trim_end()));
        let o = o.join("\n\n");
        let c = lean::check(&o, true, &|| stop.on()).ok().filter(|c| c.ok)?;
        same_claim(r, c.raw.as_ref()?, goal).ok().map(|_| o)
    };
    go().unwrap_or_else(|| code.into())
}
fn tactics(says: &str) -> Vec<String> {
    let mut o: Vec<String> = ["intros; first | omega | positivity | linarith | nlinarith", "grind", "simp_all", "norm_num at *", "aesop", "plausible"].map(String::from).into();
    let mut v: Vec<&str> = vec![];
    for (i, _) in says.match_indices(" : ℝ") { if let Some(j) = says[..i].rfind(['(', '{']) { v.extend(says[j + 1..i].split_whitespace().filter(|w| w.chars().all(char::is_alphanumeric))) } }
    v.truncate(4);
    let sq: Vec<String> = (0..v.len()).flat_map(|i| { let v = &v; std::iter::once(format!("sq_nonneg {}", v[i])).chain((i + 1..v.len()).map(move |j| format!("sq_nonneg ({} - {})", v[i], v[j]))) }).collect();
    if !sq.is_empty() { o.insert(1, format!("nlinarith [{}]", sq.join(", "))); }
    if !v.is_empty() && says.contains('/') { o.insert(2, "first | (rw [div_lt_iff₀ (by linarith)] at *; nlinarith) | (rw [lt_div_iff₀ (by linarith)] at *; nlinarith) | (field_simp; nlinarith)".into()) }
    o
}
enum Plan { Cut(String, String), False(String) }
#[derive(Clone, Copy, PartialEq)] enum Pass { Quick, Search, Chain }

fn need(lean: bool) -> Res<()> { if lean { Ok(()) } else { Err("NO_LEAN".into()) } }
impl Run {
    pub fn edit<T>(&self, f: impl FnOnce(&mut Project) -> T) -> T { self.room.edit(f) }
    fn get(&self) -> Project { self.room.get() }
    fn note(&self, who: &str, kind: &str, text: &str) {
        let text = text.split_once('\u{1f}').map_or(text, |(_, t)| t);
        let bill = Ai::settle(&self.ais);
        let id = self.edit(|p| { p.spent.add(bill); p.say(who, kind, text); p.id.clone() });
        super::log::add(&format!("{id} · {who}"), &format!("{kind} {text}"))
    }
    fn halt(&self) -> bool { self.stop.on() }
    fn with<'a, T>(&'a self, first: usize, go: &mut dyn FnMut(&'a Ai) -> Res<T>) -> Res<T> {
        let n = self.ais.len();
        let mut l: Vec<usize> = (0..n).map(|i| (first + i) % n).collect();
        l.sort_by_key(|&i| (self.down.load(SeqCst) >> i & 1, i != first % n && self.ais[i].small()));
        let mut why = Err("NO_KEY".into());
        for i in l {
            why = go(&self.ais[i]);
            match &why { Err(e) if !self.halt() && e != "STOPPED" => { self.down.fetch_or(1 << i, SeqCst); self.note(&self.ais[i].title(), "", e) } _ => return why }
        }
        why
    }
    fn brain(&self) -> usize { ai::lead(&self.ais) }
    fn deep(&self) -> usize { self.ais.iter().position(|a| a.tool == ai::CLAUDE && a.model.contains("opus")).unwrap_or(self.brain()) }
    fn team(&self) -> Vec<usize> { let b = self.brain(); std::iter::once(b).chain((0..self.ais.len()).filter(|&i| i != b && !self.ais[i].small())).collect() }
    fn seats(&self) -> Vec<usize> { let t = self.team(); t.iter().copied().cycle().take(t.len() * LANES).collect() }
    fn memory(&self) -> Memory { Memory::of(&self.get().dir()) }
    fn recall(&self, names: &[String]) -> String {
        let p = self.get();
        let pick = |open: bool| p.graph.nodes.iter().filter(|n| n.kind == "theorem" && (n.state == State::Open) == open).map(|n| n.name.clone()).collect::<Vec<_>>();
        let plan = std::iter::once(p.text.intro.clone()).chain(p.text.proof.iter().map(|c| c.text.clone())).filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join("\n\n");
        prompts::recalled(&self.memory().recall(&Scene { goal: &p.goal, plan, said: p.wishes(), done: pick(false), open: pick(true) }, names))
    }
    fn direct(&self, todo: &[String]) -> Res<(HashMap<String, bool>, String)> {
        let p = self.get();
        let base = self.raw(&p.code)?;
        let mut s = self.session("lead", &p.claim, &prompts::briefing(if p.pasted { "" } else { &p.input }, &p.claim));
        if s.owed().is_none() {
            let lemmas: String = todo.iter().filter_map(|n| Some(format!("```lean\n{}\n```\n", Slot::new(&p.code, &base, n).ok()?.decl.trim()))).collect();
            s.add("user", &prompts::report(&self.recall(todo), &lemmas));
        }
        let mut who = String::new();
        let r = match self.with(self.brain(), &mut |ai| { who = format!("Lead · {}", ai.title()); agent::talk(ai, &prompts::lead(prompts::LANGS[p.lang.min(3)]), &mut s, "medium", &self.stop) }) { Ok(r) => r, Err(_) if self.halt() => return Err("STOPPED".into()), Err(e) => return Err(e) };
        self.note(&who, "say", &format!("{}\u{1f}{}", r.tokens, r.text));
        s.add("result", "[orders given]");
        let m = self.memory();
        let orders = led(&r.text, todo);
        for (n, _, a) in &orders { if !a.is_empty() { m.add("advice", n, a, &[]) } }
        let (note, again) = (one(&r.text, "note"), one(&r.text, "replan"));
        m.add("lead", &p.goal, &format!("{note}\n{}{}", orders.iter().map(|(n, by, a)| format!("{} {n}: {a}\n", if *by { "prove" } else { "split" })).collect::<String>(), if again.is_empty() { String::new() } else { format!("new plan: {again}") }), &[]);
        if !note.is_empty() { self.edit(|p| p.tell("ai", "", note)) }
        Ok((orders.into_iter().map(|x| (x.0, x.1)).collect(), again.into()))
    }
    fn judge_seat(&self) -> usize { let b = self.brain(); self.team().get(1).copied().or((0..self.ais.len()).find(|&i| i != b)).unwrap_or(b) }
    fn clerk(&self) -> usize { self.ais.iter().position(|a| a.small()).unwrap_or(self.brain()) }
    #[allow(clippy::too_many_arguments)]
    fn session(&self, kind: &str, key: &str, first: &str) -> Session {
        let mut s = Session::open(self.get().dir().join(format!("{kind}-{}.jsonl", hash::sha256(key.as_bytes())[..8].iter().map(|b| format!("{b:02x}")).collect::<String>())));
        if s.list.is_empty() { s.add("user", first); }
        s
    }
    fn press<T>(&self, first: usize, who: &str, system: &str, q: &str, effort: &str, tries: usize, good: &dyn Fn(&str) -> Res<T>) -> Res<Option<T>> {
        self.with(first, &mut |ai| {
            let mut s = self.session("ask", &format!("{system}\0{q}"), q);
            let (mut stall, mut late) = (Stall::default(), false);
            for _ in 0..tries {
                if s.owed().is_none() { for m in self.mail.take() { self.note(who, "steer", &m); s.add("steer", &format!("[Message from the user]\n{m}")); } }
                let r = match agent::talk(ai, system, &mut s, effort, &self.stop) {
                    Ok(r) => r,
                    Err(e) => {
                        let d = ai::draft();
                        if !matches!(&*e, "TIMEOUT" | "STOPPED") || d.is_empty() { return Err(e) }
                        s.add("steer", prompts::resume(&d).trim());
                        if e == "STOPPED" || late { return Err(e) }
                        late = true;
                        self.note(&format!("{who} · {}", ai.title()), "", "LATE|");
                        continue
                    }
                };
                self.note(&format!("{who} · {}", ai.title()), "say", &format!("{}\u{1f}{}", r.tokens, r.text));
                match good(&r.text) {
                    Ok(x) => { s.close(); return Ok(Some(x)) }
                    Err(_) if self.halt() => return Err("STOPPED".into()),
                    Err(e) => { if [prompts::GEOMETRY, prompts::STEPS].contains(&system) { self.note("Geometry", "draw", &e) } else { self.note("Lean", "lean", &e) } let times = stall.hit(&e); if times > 2 { self.note(who, "", "STALLED|"); s.close(); return Ok(None) } s.add("result", &(format!("This was not accepted:\n{e}\n\n{}Send the corrected answer in full, in the same form.", if times > 1 { prompts::SAME } else { "" }))); }
                }
            }
            s.close();
            Ok(None)
        })
    }
    fn check(&self, code: &str, full: bool) -> Res<lean::Check> { lean::check(code, full, &|| self.halt()) }

    pub fn go(&self) {
        self.edit(|p| { p.running = true; p.error.clear(); if p.stage >= p.until { p.until = 0 } p.model = { let mut l: Vec<String> = self.ais.iter().map(|a| a.title()).collect(); l.dedup(); l.join(", ") } });
        if super::ready() && self.get().stage < STAGES - 1 && self.get().geometry != Some(true) { for side in [false, true] { let stop = self.stop.clone(); std::thread::spawn(move || { let _ = lean::open(side, &|| stop.on()); }); } }
        if let Some(o) = Some(self.get()).filter(|p| p.stage == 0 && p.claim.is_empty() && p.until == 0).and_then(|p| p.twin()) {
            let title = o.title.clone();
            self.edit(|p| p.adopt(o));
            self.note("Lean", "", &format!("REUSED|{title}"));
        }
        let r = (|| loop {
            let p = self.get();
            if self.halt() || p.stage >= STAGES || p.until > 0 && p.stage >= p.until { return Ok(()) }
            if p.geo.is_empty() && (p.pasted || p.stage > 0 || p.geometry == Some(false)) { need(super::ready())? }
            if p.note.is_empty() || p.stage == 5 { match p.stage { 0 => self.formal()?, 1 => self.solve()?, 2..=4 if !p.geo.is_empty() => {} 2 => self.lemmas()?, 3 => self.branch()?, 4 => self.shorten()?, _ => self.write()? } }
            if self.halt() { return Ok(()) }
            if self.get().stage >= p.stage { self.edit(|q| q.stage = p.stage + 1) }
        })();
        lean::rest();
        let stopped = self.halt();
        let bill = Ai::settle(&self.ais);
        let (id, title, spent) = self.edit(|p| { p.spent.add(bill); p.running = false; if let Err(e) = r { if !stopped { p.error = e } } (p.id.clone(), p.title.clone(), p.spent) });
        super::log::add(&format!("{id} · total"), &format!("{} · {title}", spent.say()));
    }

    fn sound(&self, base: &Raw, c: lean::Check, keep: &[&str]) -> Res<Raw> {
        let r = match (c.ok, c.raw.clone()) { (true, Some(r)) => r, _ => return Err(c.say(5000)) };
        for k in keep { same_claim(base, &r, k)? }
        if let Some(a) = r.decls.iter().flat_map(|d| &d.axioms).find(|a| !SOUND.contains(&&***a) && *a != "sorryAx") { return Err(format!("the axiom `{a}` is not allowed")) }
        Ok(r)
    }
    fn raw(&self, code: &str) -> Res<Raw> { let c = self.check(code, true)?; match (c.ok, c.raw.clone()) { (true, Some(r)) => Ok(r), _ => Err(c.say(1500)) } }
    fn holes(&self) -> Res<Vec<String>> { Ok(open(&self.raw(&self.get().code)?)) }
    fn keep(&self, code: &str) -> Res<()> { let r = self.raw(code)?; self.edit(|p| { p.graph = Graph::new(&r, code, &p.goal); p.code = code.into() }); Ok(()) }
    fn left(&self, name: &str) -> Option<String> { std::fs::read_to_string(self.get().dir().join(format!("{}.refuted", tag(name)))).ok() }
    fn doubted(&self, name: &str) -> bool { let p = self.get(); if name == p.goal { p.log.iter().any(|l| l.text == "DOUBT|") } else { p.dir().join(format!("{}.doubt", tag(name))).exists() } }
    fn refute(&self, name: &str, why: &str, sure: bool) {
        let (p, note) = (self.get(), |s: &str| self.note("Lean", "", s));
        self.note("Lean", if sure { "wrong" } else { "say" }, &format!("{}: {why}", short(name)));
        let top = name == p.goal;
        if self.doubted(name) && (top || !sure) { return }
        if top || !sure {
            match self.disprove(name, why) {
                Ok(true) => {}
                _ if self.halt() => return,
                Ok(false) if !top => { let _ = std::fs::write(p.dir().join(format!("{}.doubt", tag(name))), cut(why, 1500)); return note(&format!("DOUBT|{}", short(name))) }
                _ if !top => return,
                _ => return note("DOUBT|"),
            }
            if !top { self.note("Lean", "wrong", &format!("{}: {why}", short(name))) }
        }
        if top { self.edit(|p| p.note = format!("{SURE}{}", cut(why, 600))) } else { self.memory().add("false", name, &cut(why, 1500), &[]); let _ = std::fs::write(p.dir().join(format!("{}.refuted", tag(name))), cut(why, 1500)); }
    }

    fn disprove(&self, name: &str, why: &str) -> Res<bool> {
        let code = self.get().code;
        let good = |s: &str| {
            let body = tags(s, "lean").last().map_or("", |x| x.1).trim_matches(['\n', '\r']).to_string();
            if body.trim().is_empty() { return Err("your answer has no <lean> part".to_string()) }
            denied(&self.sound(&self.raw(&code)?, self.check(&denial(&code, name, &body), true)?, &[name])?)
        };
        Ok(self.press(self.brain(), "Prover", prompts::PROVE, &prompts::disprove(&code, name, why), "medium", 3, &good)?.is_some())
    }

    fn formal(&self) -> Res<()> {
        let p = self.get();
        if p.pasted {
            let code = lean::body(&p.input);
            let r = self.raw(&code)?;
            let g = Graph::new(&r, &code, "goal");
            let name = g.goal.map(|i| g.nodes[i].name.clone()).ok_or("NO_THEOREM")?;
            let claim = claim_of(&code, &r, &name, &self.stop);
            return Ok(self.edit(|p| { p.goal = name; p.claim = claim; p.code = code; p.graph = g }));
        }
        if !p.files.is_empty() {
            let r = self.with(self.clerk(), &mut |ai| ai.read(&p.files, &self.stop))?;
            self.note("Reader", "read", &format!("{}\u{1f}{}", r.tokens, r.text));
            self.edit(|p| {
                if p.input.is_empty() { p.title = cut(r.text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim(), 70) }
                p.input = format!("{}\n\n{}", p.input, r.text.trim()).trim().into();
                p.files.clear();
            });
        }
        if self.figure()? { return Ok(()) }
        need(super::ready())?;
        let ask = prompts::formal(&self.get().input);
        let good = |s: &str| -> Res<(String, Raw)> {
            let code = code_in(s)?;
            let c = self.check(&code, true)?;
            let r = c.raw.clone().filter(|_| c.ok).ok_or_else(|| c.say(5000))?;
            if r.find("goal").is_none_or(|d| d.kind != "theorem") { return Err("the file must end with `theorem goal`".into()) }
            if open(&r) != ["goal"] { return Err("exactly one `sorry` is expected, as the proof of `goal`".into()) }
            if r.decls.iter().flat_map(|d| &d.axioms).any(|a| !SOUND.contains(&&**a) && a != "sorryAx") { return Err("extra axioms are not allowed".into()) }
            Ok((code, r))
        };
        let mut got = None;
        for who in [self.brain(), self.judge_seat()] { if got.is_none() { got = self.press(who, "Statement", prompts::STATE, &ask, "medium", 6, &good)? } }
        let (code, r) = got.ok_or("NO_STATEMENT")?;
        let more = code.lines().filter_map(|l| l.trim().strip_prefix("-- added:")).map(|l| l.trim().to_string()).collect();
        Ok(self.edit(|p| { p.graph = Graph::new(&r, &code, "goal"); p.claim = code.clone(); p.code = code; p.issues = more; p.checked = true }))
    }
    fn figure(&self) -> Res<bool> {
        let p = self.get();
        if p.geometry == Some(false) { return Ok(false) }
        let l = self.press(self.brain(), "Statement", prompts::GEOMETRY, &prompts::geometry(&p.input, &geo::words()), "medium", 5, &|s| geo::read(s, &self.stop))?.unwrap_or_default();
        let on = !l.is_empty();
        self.edit(|p| { p.geometry = Some(on); if on { p.claim = l.iter().map(|g| &*g.state).collect::<Vec<_>>().join("\n"); p.checked = true } p.geo = l });
        Ok(on)
    }
    fn prove(&self) -> Res<()> {
        for (i, mut g) in self.get().geo.into_iter().enumerate() {
            if g.checked > 0 { continue }
            let t = std::time::Instant::now();
            let try_with = |g: &mut _, step| geo::prove(g, step, &self.stop).unwrap_or_else(|e| { self.note("Geometry", "", &e); false });
            let mut r = false;
            for step in geo::STEPS { if !r && !self.halt() { r = try_with(&mut g, step) } }
            if !r && !self.halt() {
                self.note("Geometry", "", &format!("NO_POINTS|{} ({} s)", g.goal, t.elapsed().as_secs()));
                let p = self.get();
                if let Some(q) = self.press(self.deep(), "Planner", prompts::STEPS, &prompts::steps(&p.input, &g.state, &g.place.join("\n"), &geo::words()), "medium", 3, &|s| geo::plan(s, &g, &self.stop)).unwrap_or_else(|e| { if !self.halt() { self.note("Geometry", "", &e) } None }) { (g, r) = (q, true) }
            }
            if self.halt() { return Ok(()) }
            if !r {
                self.note("Geometry", "", &format!("NO_PROOF|{} ({} s)", g.goal, t.elapsed().as_secs()));
                return Ok(self.edit(|p| { p.geo.clear(); p.claim.clear(); (p.geometry, p.checked, p.stage) = (Some(false), false, 0) }));
            }
            self.note("Geometry", "pass", &format!("{}: {:.1} s, {} + {} ✓{}", g.goal, t.elapsed().as_secs_f64(), g.rows.iter().filter(|r| matches!(&*r.rule, "given" | "made")).count(), g.rows.iter().filter(|r| !matches!(&*r.rule, "given" | "made")).count(), g.extra.iter().map(|e| format!("\n{}: {}", e.0, e.1)).collect::<String>()));
            self.edit(|p| p.geo[i] = g);
        }
        Ok(())
    }
    fn judge(&self) -> Res<Vec<String>> {
        let p = self.get();
        let good = |v: &V| if matches!(v.get("ok"), V::Bool(_)) { Ok(()) } else { Err("`ok` is missing".into()) };
        let (v, n) = self.with(self.judge_seat(), &mut |ai| agent::typed(ai, prompts::GRADER, &prompts::faithful(&p.input, &p.claim), "medium", &self.stop, &good))?;
        let mut bad: Vec<String> = if v.b("ok") { vec![] } else { v.get("issues").list().iter().map(|x| x.str().to_string()).collect() };
        if !v.b("ok") && bad.is_empty() { bad.push("?".into()) }
        self.note("Grader", if bad.is_empty() { "pass" } else { "grade" }, &format!("{n}\u{1f}{}\n{}", v.s("says"), bad.join("\n")));
        Ok(bad)
    }

    fn solve(&self) -> Res<()> {
        if !self.get().geo.is_empty() { return self.prove() }
        let goal = self.get().goal;
        if !self.holes()?.contains(&goal) { return Ok(()) }
        self.auto(false)?;
        if self.halt() || !self.get().note.is_empty() || !self.holes()?.contains(&goal) { return Ok(()) }
        self.survey(&goal)?;
        for who in self.team().into_iter().take(2) { if let Some(x) = self.plan(who, &goal, "", 6)? { return self.apply(vec![(goal, x)]) } }
        Ok(())
    }
    fn report(&self) -> std::path::PathBuf { self.get().dir().join("report.web") }
    fn survey(&self, goal: &str) -> Res<()> {
        if !ai::online() || self.report().is_file() { return Ok(()) }
        let Some(first) = self.team().into_iter().chain(0..self.ais.len()).find(|&i| self.ais[i].looks()) else { self.note("Scout", "", "NO_WEB"); return Ok(()) };
        let (p, ai) = (self.get(), &self.ais[first]);
        let claim = Slot::new(&p.code, &self.raw(&p.code)?, goal)?.decl;
        match ai.look(prompts::SCOUT, &prompts::scout(&p.input, &claim, prompts::LANGS[p.lang.min(3)]), &self.stop) {
            Ok(r) => {
                let said = one(&r.text, "report");
                let said = cut(if said.is_empty() { &r.text } else { said }, 9_000);
                if ai::online() { let _ = std::fs::write(self.report(), &said); self.note(&format!("Scout · {}", ai.title()), "say", &format!("{}\u{1f}{said}", r.tokens)) }
                Ok(())
            }
            Err(e) if e == "STOPPED" => Err(e),
            Err(e) => { self.note(&format!("Scout · {}", ai.title()), "", &e); Ok(()) }
        }
    }
    fn cuts(&self, name: &str) -> std::path::PathBuf { self.get().dir().join(format!("{}.cuts", tag(name))) }
    fn facts(&self, name: &str, decl: &str) -> String {
        let p = self.get();
        let problem = if name == p.goal && !p.pasted { &*p.input } else { "" };
        let at = self.get().dir().join(format!("{}.facts", hash::sha256(format!("{name}\0{decl}").as_bytes())[..8].iter().map(|b| format!("{b:02x}")).collect::<String>()));
        if let Ok(s) = std::fs::read_to_string(&at) { return s }
        let got = few(mathlib::related(problem, &lean::plain(&head(decl).map_or(String::new(), |h| h.says))));
        self.note("Planner", "search", &format!("{}: {}", short(name), got.len()));
        let s = got.join("\n");
        if !s.is_empty() { let _ = std::fs::write(&at, &s); }
        s
    }
    fn plan(&self, who: usize, name: &str, more: &str, tries: usize) -> Res<Option<Plan>> {
        let p = self.get();
        let base = self.raw(&p.code)?;
        let slot = Slot::new(&p.code, &base, name)?;
        let top = name == p.goal;
        let was = open(&base);
        let gone: Vec<&String> = was.iter().filter(|n| self.left(n).is_some()).collect();
        let good = |s: &str| -> Res<Plan> {
            let no = one(s, "false");
            if !no.is_empty() { return if self.doubted(name) { Err(prompts::UNCONFIRMED.into()) } else { Ok(Plan::False(no.into())) } }
            let b = code_in(s)?;
            let r = self.sound(&base, self.check(&slot.with(&b), true)?, &[&p.goal, name])?;
            if open(&r).iter().any(|n| n == name) { return Err(format!("`{name}` itself must be proved from the lemmas, without `sorry`")) }
            let says = |r: &Raw, n: &str| r.find(n).map(|d| d.sig.split_once(':').map_or("", |x| x.1.trim()).to_string());
            if let Some(n) = open(&r).iter().find(|n| !was.contains(n) && says(&r, n) == says(&base, name)) { return Err(format!("the lemma `{n}` only repeats `{name}`")) }
            let g = Graph::new(&r, "", name);
            if let Some(n) = g.goal.map(|i| g.reach(&[i], |j| g.next(j))).unwrap_or_default().into_iter().find(|&i| gone.iter().any(|n| **n == g.nodes[i].name)) { return Err(format!("`{}` is false and must not be used", g.nodes[n].name)) }
            Ok(Plan::Cut(b, s.into()))
        };
        let (problem, file) = (if top && !p.pasted { &*p.input } else { "" }, brief(&p.code, &base, name));
        let facts = self.facts(name, &slot.decl);
        let cuts = std::fs::read_to_string(self.cuts(name)).unwrap_or_default();
        let web = if top && ai::online() { std::fs::read_to_string(self.report()).unwrap_or_default() } else { String::new() };
        if self.halt() { return Err("STOPPED".into()) }
        let ask = prompts::outline(problem, &file, &facts, &cuts, &web, name, top.then(|| prompts::LANGS[p.lang.min(3)]), &if top && more.is_empty() { String::new() } else { self.recall(&[name.to_string()]) + more });
        self.press(who, &format!("{} · {}", if top { "Planner" } else { "Splitter" }, short(name)), prompts::PLAN, &ask, if top { "high" } else { "medium" }, tries, &good)
    }
    fn apply(&self, l: Vec<(String, Plan)>) -> Res<()> {
        let (mut put, mut ideas) = (vec![], vec![]);
        for (n, x) in l { match x { Plan::False(w) => self.refute(&n, &w, false), Plan::Cut(b, s) => { if n == self.get().goal { self.tell(read(&s, &n)) } ideas.push((n.clone(), one(&s, "idea").to_string(), born(&b, &n))); put.push((n, b)) } } }
        let bad = self.fill(put)?;
        let m = self.memory();
        for (n, e) in &bad { m.add("unsplit", n, e, &[]) }
        for (n, idea, made) in ideas { if !made.is_empty() && !bad.iter().any(|b| b.0 == n) { m.add("split", &n, &idea, &made) } }
        Ok(())
    }
    fn tell(&self, t: Text) { self.edit(|p| { if !t.title.is_empty() { p.title = t.title.clone() } p.text = t }) }

    fn fill(&self, mut put: Vec<(String, String)>) -> Res<Vec<(String, String)>> {
        let mut bad = vec![];
        let p = self.get();
        let base = self.raw(&p.code)?;
        let l: Vec<&str> = p.code.lines().collect();
        put.retain(|x| base.find(&x.0).is_some_and(|d| d.from > 0 && d.to <= l.len()));
        while !put.is_empty() {
            put.sort_by_key(|x| base.find(&x.0).map(|d| d.from));
            let (mut out, mut at, mut from): (Vec<&str>, Vec<(usize, usize)>, usize) = (vec![], vec![], 0);
            for (n, b) in &put { let d = base.find(n).unwrap(); out.extend(&l[from..d.from - 1]); let a = out.len() + 1; out.extend(b.trim_matches('\n').lines()); at.push((a, out.len())); from = d.to; }
            out.extend(&l[from..]);
            let new = out.join("\n");
            let keep: Vec<&str> = std::iter::once(&*p.goal).chain(put.iter().map(|x| &*x.0)).collect();
            let err = match self.check(&new, true) {
                Err(e) if self.halt() => return Err(e),
                Err(e) => vec![(None, e)],
                Ok(c) if c.ok => match self.sound(&base, c, &keep).and_then(|r| match open(&r).into_iter().find(|n| put.iter().any(|x| x.0 == *n)) { Some(n) => Err(format!("`{n}` still contains `sorry`")), None => Ok(()) }) { Ok(()) => { self.keep(&new)?; return Ok(bad) } Err(e) => vec![(None, e)] },
                Ok(c) => c.msgs.iter().filter(|m| m.level == "error").map(|m| (at.iter().position(|a| (a.0..=a.1).contains(&m.line)), format!("line {}: {}", m.line, m.text.trim()))).collect(),
            };
            let hit: HashSet<usize> = err.iter().filter_map(|e| e.0).collect();
            if hit.is_empty() {
                if put.len() == 1 { let (n, _) = put.remove(0); bad.push((n, cut(&err.into_iter().map(|e| e.1).collect::<Vec<_>>().join("\n"), 2500))); break }
                for x in put { bad.extend(self.fill(vec![x])?) }
                return Ok(bad)
            }
            for i in (0..put.len()).rev().filter(|i| hit.contains(i)) { let (n, _) = put.remove(i); bad.push((n, cut(&err.iter().filter(|e| e.0 == Some(i)).map(|e| &*e.1).collect::<Vec<_>>().join("\n"), 2500))) }
        }
        Ok(bad)
    }
    fn probe(&self, code: &str, base: &Raw, list: &[(String, Vec<String>)], beats: usize, side: bool) -> Res<Vec<Vec<Res<String>>>> {
        let l: Vec<&str> = code.lines().collect();
        let mut put: Vec<(usize, usize, String)> = vec![];
        for (i, (n, ts)) in list.iter().enumerate() {
            let Some((d, h)) = base.find(n).filter(|d| d.from > 0 && d.to <= l.len()).and_then(|d| Some((d, head(&l[d.from - 1..d.to].join("\n"))?))) else { continue };
            for (j, t) in ts.iter().enumerate() { put.push((d.from, i * 100 + j, format!("{}set_option maxHeartbeats {beats} in\ntheorem try_{i}_{j}{}{} := by\n{}", h.pre, if h.says.starts_with(char::is_whitespace) { "" } else { " " }, h.says, indent(t)))) }
        }
        put.sort_by_key(|x| (x.0, x.1));
        let (mut out, mut at, mut from) = (vec![], vec![], 0);
        for (line, key, s) in &put { out.extend(&l[from..line - 1]); from = line - 1; let a = out.len() + 1; out.extend(s.lines()); at.push((a, out.len(), *key)); out.push(""); }
        out.extend(&l[from..]);
        let new = out.join("\n");
        let c = if side { lean::check_aside(&new, false, &|| self.halt()) } else { self.check(&new, false) }?;
        let mut o: Vec<Vec<Res<String>>> = list.iter().map(|x| x.1.iter().map(|_| Err(String::new())).collect()).collect();
        for (a, b, key) in at {
            let (i, j) = (key / 100, key % 100);
            let m: Vec<_> = c.msgs.iter().filter(|m| (a..=b).contains(&m.line)).collect();
            o[i][j] = match m.iter().find(|m| m.level == "error" || m.text.contains("sorry")) {
                Some(m) => Err(m.text.clone()),
                None => match m.iter().find_map(|m| m.text.split_once("Try this:")) { Some((_, s)) => { let s = s.trim(); Ok(s.strip_prefix('[').and_then(|s| s.split_once(']')).map_or(s, |x| x.1).trim().into()) } None => Ok(list[i].1[j].clone()) },
            };
        }
        Ok(o)
    }
    fn auto(&self, deep: bool) -> Res<()> {
        for pass in [Pass::Quick, Pass::Search, Pass::Chain] {
            if self.halt() { break }
            if pass == Pass::Search && !deep { continue }
            let last = pass == Pass::Search;
            let code = self.get().code;
            let r = self.raw(&code)?;
            let l: Vec<&str> = code.lines().collect();
            let todo: Vec<(String, Vec<String>)> = open(&r).into_iter().filter(|n| self.left(n).is_none()).filter_map(|n| { let d = r.find(&n)?; let decl = l.get(d.from.max(1) - 1..d.to)?.join("\n"); let h = head(&decl)?; Some((n.clone(), match pass { Pass::Quick => tactics(&h.says), Pass::Search => vec!["exact?".into()], Pass::Chain => vec![format!("galoa_chain {CHAIN} [{}]", cited(&self.facts(&n, &decl)).join(", "))] })) }).collect();
            if todo.is_empty() { break }
            let (next, got) = (Mutex::new(todo.chunks(match pass { Pass::Quick => 5, Pass::Search => 4, Pass::Chain => 1 })), Mutex::new(vec![]));
            std::thread::scope(|s| for side in [true, false].into_iter().take(if last { 1 } else { 2 }) { let (next, got, code, r) = (&next, &got, &code, &r); s.spawn(move || while let Some(g) = { let x = next.lock().unwrap_or_else(|e| e.into_inner()).next(); x } {
                match self.probe(code, r, g, match pass { Pass::Quick => 20_000, Pass::Search => 200_000, Pass::Chain => 0 }, side) { Ok(o) => got.lock().unwrap_or_else(|e| e.into_inner()).extend(g.iter().map(|x| x.0.clone()).zip(o)), Err(e) => { if self.halt() { return } self.note("Lean", "lean", &e) } }
            }); });
            let mut put = vec![];
            for (n, o) in got.into_inner().unwrap_or_default() {
                let slot = Slot::new(&code, &r, &n)?;
                if pass == Pass::Chain { if let Some(Err(e)) = o.first() { let _ = std::fs::write(self.cuts(&n), starts(e)); } }
                if let Some(e) = o.iter().filter_map(|x| x.as_ref().err()).find(|e| e.contains("counter-example")) { self.refute(&n, e, true) }
                else if let Some(b) = o.iter().filter_map(|x| x.as_ref().ok()).find(|t| *t != "plausible").and_then(|t| fit(&slot.decl, t)) { put.push((n, b)) }
            }
            let (n, all) = (put.len(), todo.len());
            let bad = self.fill(put)?;
            self.note("Lean", "tidy", &format!("{} / {all}{}", n - bad.len(), if pass == Pass::Chain { " (Mathlib)" } else { "" }));
        }
        lean::rest();
        Ok(())
    }
    fn lemmas(&self) -> Res<()> { self.auto(true)?; self.batch() }
    fn batch(&self) -> Res<()> {
        let todo: Vec<String> = self.holes()?.into_iter().filter(|n| self.left(n).is_none()).collect();
        if todo.is_empty() || self.halt() { return Ok(()) }
        let p = self.get();
        let r = self.raw(&p.code)?;
        let team = self.team();
        let mut last: HashMap<String, (&str, String)> = HashMap::new();
        let mut work: Vec<(usize, Session, Vec<String>)> = todo.chunks(GROUP).zip(team.iter().cycle()).map(|(l, &who)| { let q = prompts::prove(&brief(&p.code, &r, &l[l.len() - 1]), &l.join(", ")) + &self.recall(l); (who, self.session("group", &q, &q), l.to_vec()) }).collect();
        for effort in ["low", "medium"] {
            let fail = Mutex::new(None);
            let hard = Mutex::new(vec![]);
            let got: Vec<(String, String)> = std::thread::scope(|s| {
                let queue = Arc::new(Mutex::new(work.iter_mut().filter(|w| !w.2.is_empty())));
                let l: Vec<_> = self.seats().into_iter().map(|_| { let (fail, queue) = (&fail, queue.clone()); s.spawn(move || { let mut said = vec![]; loop {
                    if self.halt() { return said }
                    let Some(w) = queue.lock().unwrap_or_else(|e| e.into_inner()).next() else { return said };
                    if w.1.owed().is_none() { for m in self.mail.take() { self.note("Prover", "steer", &m); w.1.add("steer", &format!("[Message from the user]\n{m}")); } }
                    let mut who = String::new();
                    match self.with(w.0, &mut |ai| { who = format!("Prover · {}", ai.title()); agent::talk(ai, prompts::PROVE, &mut w.1, effort, &self.stop) }) {
                        Ok(r) => { self.note(&who, "say", &format!("{}\u{1f}{}", r.tokens, r.text)); said.push(r.text) }
                        Err(e) => *fail.lock().unwrap_or_else(|e| e.into_inner()) = Some(e),
                    }
                } }) }).collect();
                l.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect::<Vec<_>>()
            }).iter().flat_map(|s| {
                for (a, w) in tags(s, "false") { if let Some(n) = todo.iter().find(|n| *n == attr(a, "name")) { self.refute(n, w.trim(), false) } }
                hard.lock().unwrap_or_else(|e| e.into_inner()).extend(tags(s, "hard").iter().map(|(a, b)| (attr(a, "name").to_string(), b.trim().to_string())));
                tags(s, "proof").into_iter().map(|(a, b)| (attr(a, "name").to_string(), b.to_string())).collect::<Vec<_>>()
            }).collect();
            if self.halt() { return Err("STOPPED".into()) }
            if got.is_empty() { if let Some(e) = fail.into_inner().unwrap_or_default() { return Err(e) } }
            let code = self.get().code;
            let r = self.raw(&code)?;
            let (mut put, mut bad) = (vec![], vec![]);
            for (n, t) in got {
                let word = |w: &str| lean::plain(&t).split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
                if !todo.contains(&n) || put.iter().any(|x: &(String, String)| x.0 == n) || !open(&r).contains(&n) { continue }
                if word("sorry") { bad.push((n, "`sorry` is not allowed".into())) } else if let Err(e) = lean::guard(&t) { bad.push((n, e)) } else if let Some(b) = fit(&Slot::new(&code, &r, &n)?.decl, &t) { put.push((n, b)) }
            }
            bad.extend(self.fill(put)?);
            let open: Vec<String> = self.holes()?.into_iter().filter(|n| self.left(n).is_none()).collect();
            let hard: HashMap<String, String> = hard.into_inner().unwrap_or_default().into_iter().collect();
            for n in work.iter().flat_map(|w| &w.2).filter(|n| open.contains(n)) {
                if let Some(h) = hard.get(n) { last.insert(n.clone(), ("hard", h.clone())); } else if let Some(b) = bad.iter().find(|b| b.0 == *n) { last.insert(n.clone(), ("failed", b.1.clone())); } else { last.entry(n.clone()).or_insert(("hard", String::new())); }
            }
            for (_, t, l) in &mut work {
                l.retain(|n| open.contains(n) && !hard.contains_key(n));
                if l.is_empty() { continue }
                let why: String = l.iter().map(|n| format!("`{n}`:\n{}\n\n", bad.iter().find(|b| b.0 == *n).map_or(if self.doubted(n) { prompts::UNCONFIRMED } else { "no proof was given" }, |b| &b.1))).collect();
                let s = format!("Everything else was accepted. These failed:\n\n{why}Send new proofs for these only, in the same form.");
                if t.owed().is_none() { continue }
                self.note("Lean", "lean", &why);
                t.add("result", &s);
            }
            if work.iter().all(|w| w.2.is_empty()) { break }
        }
        for w in work { w.1.close() }
        let open = self.holes()?;
        let m = self.memory();
        for n in &todo { if let Some((k, t)) = last.get(n).filter(|_| open.contains(n) && self.left(n).is_none()) { m.add(k, n, t, &[]) } }
        Ok(())
    }
    fn branch(&self) -> Res<()> {
        let mut idle = 0;
        for _ in 0..12 {
            self.mend()?;
            let was = self.get().code;
            if self.halt() || !self.get().note.is_empty() { return Ok(()) }
            let todo: Vec<String> = self.holes()?.into_iter().filter(|n| self.left(n).is_none()).collect();
            if todo.is_empty() { break }
            let (orders, again) = self.direct(&todo).or_else(|e| if e == "STOPPED" { Err(e) } else { Ok(Default::default()) })?;
            if !again.is_empty() {
                let goal = self.get().goal;
                if let Some(x) = self.plan(self.brain(), &goal, &format!("\nThe lead gave up the plan in the notes and wants another one: {again}"), 6)? {
                    self.apply(vec![(goal, x)])?;
                    self.sweep()?;
                    self.lemmas()?;
                    continue
                }
            }
            let m = self.memory();
            let hand = |n: &str| orders.get(n).copied().unwrap_or_else(|| matches!(m.last(n).as_deref(), Some("failed" | "unsplit")));
            let (next, got, fail) = (AtomicUsize::new(0), Mutex::new(vec![]), Mutex::new(None));
            std::thread::scope(|s| for who in self.seats().into_iter().take(todo.len()) { let (next, got, fail, todo, hand, m) = (&next, &got, &fail, &todo, &hand, &m); s.spawn(move || while let Some(n) = todo.get(next.fetch_add(1, SeqCst)) {
                if self.halt() { return }
                let by = hand(n);
                match if by { self.craft(who, n) } else { self.plan(who, n, "", 4) } { Ok(Some(x)) => got.lock().unwrap_or_else(|e| e.into_inner()).push((n.clone(), x)), Ok(None) => if !by { m.add("unsplit", n, "", &[]) } Err(e) => *fail.lock().unwrap_or_else(|e| e.into_inner()) = Some(e) }
            }); });
            if self.halt() { return Ok(()) }
            let got = got.into_inner().unwrap_or_default();
            if got.is_empty() { if let Some(e) = fail.into_inner().unwrap_or_default() { return Err(e) } }
            self.apply(got)?;
            self.lemmas()?;
            idle = if self.get().code == was { idle + 1 } else { 0 };
            if idle > 2 { self.note("Lean", "", "STALLED|"); break }
        }
        self.mend()?;
        if self.halt() || !self.get().note.is_empty() || self.holes()?.is_empty() { Ok(()) } else { Err("OPEN".into()) }
    }
    fn mend(&self) -> Res<()> {
        for _ in 0..4 {
            let p = self.get();
            let g = Graph::new(&self.raw(&p.code)?, &p.code, &p.goal);
            let bad: Vec<usize> = g.nodes.iter().enumerate().filter(|(_, n)| n.state == State::Open && self.left(&n.name).is_some()).map(|x| x.0).collect();
            let names: Vec<String> = bad.iter().map(|&i| g.nodes[i].name.clone()).collect();
            if bad.is_empty() || self.halt() { return Ok(()) }
            let mut up: Vec<usize> = bad.iter().flat_map(|&i| g.users(i)).collect();
            up.sort(); up.dedup();
            for i in up {
                let n = &g.nodes[i].name;
                let why: String = bad.iter().filter(|&&j| g.next(i).contains(&j)).filter_map(|&j| Some(format!("\n- {}: {}", g.nodes[j].name, self.left(&g.nodes[j].name)?))).collect();
                match self.plan(self.brain(), n, &format!("\nAn earlier attempt used lemmas that are false; do not use them and do not repeat their mistake:{why}"), 6)? { Some(x) => self.apply(vec![(n.clone(), x)])?, None => return Err("OPEN".into()) }
                if !self.get().note.is_empty() { return Ok(()) }
            }
            let p = self.get();
            let mut g = Graph::new(&self.raw(&p.code)?, &p.code, &p.goal);
            for n in &mut g.nodes { n.same = None; n.used = n.used || self.left(&n.name).is_none() }
            let new = tidy(&p.code, &g, true);
            if self.raw(&new).is_ok() { self.keep(&new)?; let l = self.holes()?; for n in names.iter().filter(|n| !l.contains(n)) { let _ = std::fs::remove_file(p.dir().join(format!("{}.refuted", tag(n)))); } }
        }
        Ok(())
    }
    fn craft(&self, who: usize, name: &str) -> Res<Option<Plan>> {
        let p = self.get();
        let base = self.raw(&p.code)?;
        let slot = Slot::new(&p.code, &base, name)?;
        let has = |b: &str, w: &str| lean::plain(b).split(|c: char| c.is_whitespace() || c == ':').any(|x| x == w);
        let whole = |b: &str| has(b, short(name)) && !has(b, "sorry");
        let tryit = |b: &str| { let c = if has(b, short(name)) { slot.with(b) } else { format!("{}\n\n{b}", slot.before) }; self.check(&c, false).map_or_else(|e| e, |c| c.say(6000)) };
        let accept = |b: &str| { let r = self.sound(&base, self.check(&slot.with(b), true)?, &[&p.goal, name])?; let was = open(&base); match open(&r).into_iter().find(|n| n == name || !was.contains(n)) { Some(n) => Err(format!("`{n}` still contains `sorry`")), None => Ok(()) } };
        let mut s = Session::open(p.dir().join(format!("{}.jsonl", tag(name))));
        let (file, known) = (brief(&p.code, &base, name), self.recall(&[name.to_string()]));
        s.add("user", &(if s.list.is_empty() { prompts::stuck(&file, name, &slot.decl) } else { prompts::again(&file, name, &slot.decl) } + &known));
        let end = self.with(who, &mut |ai| {
            let me = format!("Prover · {}", ai.title());
            let note = |k: &str, t: &str| self.note(&me, k, t);
            match (Job { ai, system: prompts::worker(), effort: "medium", most: 30, stop: self.stop.child(), mail: self.mail.clone(), note: &note, whole: &whole }).run(&mut s, &tryit, &accept) { End::Failed(e) => Err(e), e => Ok(e) }
        })?;
        Ok(match end {
            End::Done(b) => Some(Plan::Cut(b, String::new())),
            End::Wrong(w) => Some(Plan::False(w)),
            End::Tired(best) => { let said = s.list.iter().rev().find(|e| e.kind == "assistant").map_or("", |e| &e.text); self.memory().add("stuck", name, &format!("{}\nThe last version:\n{}", cut(said, 1200), cut(&best, 3000)), &[]); None }
            End::Failed(_) => None,
        })
    }

    fn shorten(&self) -> Res<()> {
        let p = self.get();
        if !self.holes()?.is_empty() { return Ok(()) }
        self.edit(|q| { let n = lean::tokens(&p.code); (q.before, q.after) = (if q.before == 0 { n } else { q.before }, n) });
        self.sweep()?;
        let code = self.get().code;
        let r = self.raw(&code)?;
        let long = |n: &str| Slot::new(&code, &r, n).ok().and_then(|s| { let h = head(&s.decl)?; Some((lean::tokens(&s.decl[h.end..]), s, h)) });
        let list: Vec<(String, Vec<String>)> = self.get().graph.nodes.iter().filter(|n| n.kind == "theorem").filter_map(|n| { let (size, _, h) = long(&n.name)?; let t: Vec<String> = tactics(&h.says).into_iter().filter(|t| t != "plausible" && lean::tokens(t) + 2 < size).collect(); (!t.is_empty()).then(|| (n.name.clone(), t)) }).collect();
        let mut put = vec![];
        for g in list.chunks(5) {
            if self.halt() { return Ok(()) }
            let Ok(o) = self.probe(&code, &r, g, 20_000, false) else { continue };
            for ((n, _), o) in g.iter().zip(o) { if let Some((t, (_, s, _))) = o.into_iter().flatten().min_by_key(|t| lean::tokens(t)).zip(long(n)) { if let Some(b) = fit(&s.decl, &t) { put.push((n.clone(), b)) } } }
        }
        self.fill(put)?;
        self.sweep()?;
        let q = self.get();
        self.note("Lean", "tidy", &format!("{} → {}", q.before, lean::tokens(&q.code)));
        self.edit(|p| p.after = lean::tokens(&p.code));
        Ok(())
    }
    fn sweep(&self) -> Res<()> {
        for _ in 0..4 {
            let p = self.get();
            let base = self.raw(&p.code)?;
            let new = tidy(&p.code, &Graph::new(&base, &p.code, &p.goal), !p.pasted);
            if new == p.code || self.check(&new, true).and_then(|c| self.sound(&base, c, &[&p.goal])).is_err() { break }
            self.keep(&new)?;
        }
        Ok(())
    }

    fn write(&self) -> Res<()> {
        let p = self.get();
        if !p.geo.is_empty() { return self.words() }
        let seal: String = hash::sha256(format!("{}\0{}", p.claim, p.code).as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        if p.sealed == seal { return self.words() }
        let (base, r) = (self.raw(&p.claim)?, self.raw(&p.code)?);
        self.edit(|p| p.graph = Graph::new(&r, &p.code, &p.goal));
        let (sound, told, same) = std::thread::scope(|s| {
            let sure = s.spawn(|| self.sound(&base, lean::check_fresh(&p.code, &|| self.halt())?, &[&p.goal]).map(|_| ()));
            let same = (!p.checked && !p.pasted).then(|| s.spawn(|| self.judge()));
            let told = self.words();
            (sure.join().unwrap_or_else(|_| Err("CRASH".into())), told, same.map(|t| t.join().unwrap_or_else(|_| Err("CRASH".into()))))
        });
        sound?;
        self.edit(|p| p.sealed = seal);
        if let Some(bad) = same { let bad = bad?; self.edit(|p| { p.issues = bad; p.checked = true }) }
        told
    }
    fn words(&self) -> Res<()> {
        let p = self.get();
        let lang = prompts::LANGS[p.lang.min(3)];
        let clean = |s: &str| if s.contains('\\') || s.contains('$') { Err("no LaTeX: use Unicode".to_string()) } else { Ok(()) };
        if p.told.iter().any(|t| t.1 == p.text) && !p.text.proof.is_empty() {
            let good = |s: &str| { clean(s)?; let t = read(s, &p.goal); let same = |a: &[Card], b: &[Card]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.name == b.name && !b.text.is_empty()); if t.title.is_empty() || !same(&p.text.cards, &t.cards) || !same(&p.text.proof, &t.proof) { return Err("some tags are missing or changed".into()) } Ok(t) };
            let t = self.press(self.clerk(), "Writer", prompts::TURN, &prompts::turn(&write(&p.text, &p.goal), lang), "low", 3, &good)?.ok_or("SHAPE")?;
            self.tell(t);
        } else if p.text.proof.is_empty() && p.note.is_empty() {
            let good = |s: &str| { clean(s)?; let t = read(s, &p.goal); if t.title.is_empty() || !s.contains("</proof>") || t.cards.iter().all(|c| c.name != p.goal) { return Err("a tag is missing".into()) } Ok(t) };
            let (sys, ask) = if p.geo.is_empty() { (prompts::TELL, prompts::tell(if p.pasted { "" } else { &p.input }, &p.code, lang)) } else { (prompts::TELL_GEOMETRY, prompts::tell_geometry(&p.input, &geo::script(&p.geo), lang)) };
            let t = self.press(self.brain(), "Writer", sys, &ask, "low", 3, &good)?.ok_or("SHAPE")?;
            self.tell(t);
        }
        self.edit(|p| { let g = &p.graph; for c in p.text.cards.iter_mut().chain(&mut p.text.proof) { let dead: Vec<(String, String)> = links(&c.text).into_iter().filter(|l| !l.0.starts_with("h:") && g.find(l.0).is_none() && !g.ext.iter().any(|e| e.name == l.0)).map(|l| (l.0.into(), l.1.into())).collect(); for (a, b) in dead { c.text = c.text.replace(&format!("[[{a}|{b}]]"), &b).replace(&format!("[[{a}]]"), &b) } } });
        Ok(())
    }
}
pub fn feed(p: &mut Project, step: usize, code: &str, words: &str) -> Res<()> {
    let code = lean::body(code);
    let c = lean::check(&code, true, &|| false)?;
    let r = c.raw.clone().filter(|_| c.ok).ok_or_else(|| c.say(4000))?;
    let g = Graph::new(&r, &code, &p.goal);
    let goal = g.goal.map(|i| g.nodes[i].name.clone()).ok_or("NO_THEOREM")?;
    if let Some(a) = r.decls.iter().flat_map(|d| &d.axioms).find(|a| !SOUND.contains(&&***a) && *a != "sorryAx") { return Err(format!("the axiom `{a}` is not allowed")) }
    if step >= 4 && !open(&r).is_empty() { return Err(format!("step {} needs a finished proof, but `sorry` is left in {}", STEPS[step], open(&r).join(", "))) }
    if step > 1 && !p.claim.is_empty() {
        let was = lean::check(&p.claim, true, &|| false)?.raw.ok_or("CRASH")?;
        same_claim(&was, &r, &p.goal)?;
    } else { (p.claim, p.checked, p.issues) = (claim_of(&code, &r, &goal, &Stop::default()), false, vec![]); p.goal = goal }
    if !words.trim().is_empty() { p.text = read(words, &p.goal); p.told.clear() } else if step < 5 { p.text = Text::default(); p.told.clear() }
    if !p.text.title.is_empty() { p.title = p.text.title.clone() }
    if step < 3 { Memory::of(&p.dir()).clear() }
    (p.graph, p.code, p.stage) = (g, code, step);
    (p.geometry, p.geo) = (Some(false), vec![]);
    (p.before, p.after) = (0, 0);
    p.error.clear(); p.note.clear(); p.sealed.clear();
    Ok(())
}
fn tidy(code: &str, g: &Graph, dead: bool) -> String {
    let mut l: Vec<Option<String>> = code.lines().map(|s| Some(s.to_string())).collect();
    let mut to = vec![];
    for (i, n) in g.nodes.iter().enumerate() {
        if n.same.is_some() || dead && !n.used {
            if n.from == 0 || n.to > l.len() { continue }
            for x in &mut l[n.from - 1..n.to] { *x = None }
            if n.same.is_some() { to.push((short(&n.name).to_string(), short(&g.nodes[g.root(i)].name).to_string())) }
        }
    }
    let mut s = l.into_iter().flatten().collect::<Vec<_>>().join("\n");
    for (a, b) in to { s = rename(&s, &a, &b) }
    while s.contains("\n\n\n") { s = s.replace("\n\n\n", "\n\n") }
    s.trim_matches('\n').into()
}
fn rename(s: &str, a: &str, b: &str) -> String {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '\'' | '!' | '?');
    let (mut o, mut at) = (String::new(), 0);
    for (i, _) in s.match_indices(a) { if i < at || s[..i].chars().next_back().is_some_and(|c| word(c) || c == '.') || s[i + a.len()..].chars().next().is_some_and(word) { continue } o += &s[at..i]; o += b; at = i + a.len(); }
    o + &s[at..]
}
#[cfg(test)]
#[path = "../../tests/fixtures/flow.rs"] pub mod tests;
