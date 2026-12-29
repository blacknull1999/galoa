use serde::Deserialize;
use std::{collections::HashSet, fs, io::{BufRead, BufReader, Read}, path::{Path, PathBuf}};

pub const MENU: [&str; 15] = ["rfl", "ring", "abel", "norm_num", "norm_cast", "positivity", "decide", "linarith", "omega", "field_simp", "contradiction", "ext", "gcongr", "tauto", "simp?"];
pub const SKIP: usize = MENU.len();
pub const SLOTS: usize = SKIP + 1;
pub const LENGTH: usize = 384;
pub const WORDS: usize = 8192;
const GOAL: usize = 192;
const SPAN: usize = 64;
const ARCHIVE: &str = "https://huggingface.co/datasets/paulibo/lean-proof-compression/resolve/main/experiments/complete_pools_ranker.tar.gz";

#[derive(Clone, Debug, Deserialize)]
pub struct Candidate { pub menu_name: String, #[serde(default)] pub final_tac: String, #[serde(default)] pub outcome: String, #[serde(default)] pub valid: bool, #[serde(default)] pub skipped: bool }
#[derive(Clone, Debug, Deserialize)]
pub struct Site { #[serde(default)] pub goal_state: Option<String>, #[serde(default)] pub goal_pretty: Option<String>, pub original: String, pub candidates: Vec<Candidate> }
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Label { Acceptable, Valid }
#[derive(Clone, Debug)] pub struct State { pub words: Vec<i32>, pub parts: Vec<i32>, pub run: [bool; MENU.len()], pub gain: [usize; MENU.len()] }

impl Site {
    pub fn goal(&self) -> &str { self.goal_state.as_deref().filter(|s| !s.trim().is_empty()).or(self.goal_pretty.as_deref()).unwrap_or("") }
    pub fn key(&self) -> String { self.goal().split_whitespace().collect::<Vec<_>>().join(" ") }
    pub fn state(&self, label: Label) -> State {
        let (words, parts) = encode(self.goal(), &self.original);
        let (mut run, mut gain) = ([false; MENU.len()], [0; MENU.len()]);
        let size = tokens(&self.original);
        for c in self.candidates.iter().filter(|c| !c.skipped) {
            let Some(i) = MENU.iter().position(|m| *m == c.menu_name) else { continue };
            run[i] = true;
            let good = match label { Label::Acceptable => matches!(&*c.outcome, "chosen" | "valid_not_chosen"), Label::Valid => c.valid };
            if good { gain[i] = size.saturating_sub(tokens(&c.final_tac)) }
        }
        State { words, parts, run, gain }
    }
}
impl State { pub fn best(&self) -> usize { *self.gain.iter().max().unwrap() } }

fn wordy(c: char) -> bool { c.is_alphanumeric() || matches!(c, '_' | '\'' | '.' | '!' | '?') }
pub fn lex(s: &str) -> Vec<&str> {
    let (mut out, mut from) = (vec![], None);
    for (i, c) in s.char_indices() {
        if wordy(c) { from.get_or_insert(i); continue }
        if let Some(a) = from.take() { out.push(&s[a..i]) }
        if !c.is_whitespace() { out.push(&s[i..i + c.len_utf8()]) }
    }
    if let Some(a) = from { out.push(&s[a..]) }
    out
}
pub fn tokens(s: &str) -> usize {
    let (mut n, mut was) = (0, 0u8);
    for c in s.chars() {
        let k = if c.is_whitespace() { 0 } else if wordy(c) { 1 } else if "()[]{}⟨⟩,;".contains(c) { 3 } else { 2 };
        if k == 3 || k != 0 && k != was { n += 1 }
        was = k;
    }
    n
}
fn hash(s: &str) -> i32 {
    let h = s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    1 + ((h ^ (h >> 32)) % (WORDS as u64 - 1)) as i32
}
pub fn encode(goal: &str, original: &str) -> (Vec<i32>, Vec<i32>) {
    let (facts, target) = goal.rsplit_once('⊢').unwrap_or(("", goal));
    let (mut target, mut span, facts) = (lex(target), lex(original), lex(facts));
    target.truncate(GOAL);
    span.truncate(SPAN);
    let room = LENGTH - target.len() - span.len();
    let facts = &facts[facts.len().saturating_sub(room)..];
    let (mut words, mut parts) = (vec![], vec![]);
    for (part, l) in [(1, facts), (2, &target[..]), (3, &span[..])] { for w in l { words.push(hash(w)); parts.push(part) } }
    words.resize(LENGTH, 0);
    parts.resize(LENGTH, 0);
    (words, parts)
}

pub fn read(path: &Path) -> Result<Vec<Site>, String> {
    let f = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let r: Box<dyn Read> = if path.extension().is_some_and(|e| e == "gz") { Box::new(flate2::read::MultiGzDecoder::new(f)) } else { Box::new(f) };
    let mut out = vec![];
    for (i, l) in BufReader::new(r).lines().enumerate() {
        let l = l.map_err(|e| format!("{}: {e}", path.display()))?;
        if !l.trim().is_empty() { out.push(serde_json::from_str(&l).map_err(|e| format!("{} line {}: {e}", path.display(), i + 1))?) }
    }
    Ok(out)
}
pub fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut l: Vec<PathBuf> = fs::read_dir(dir).ok()?.filter_map(|e| Some(e.ok()?.path())).collect();
    l.sort();
    l.iter().find(|p| p.is_file() && p.file_name().is_some_and(|n| n == name)).cloned().or_else(|| l.iter().filter(|p| p.is_dir()).find_map(|d| find(d, name)))
}
pub fn load(dir: &Path, name: &str) -> Result<Vec<Site>, String> {
    let p = find(dir, &format!("{name}.jsonl.gz")).or_else(|| find(dir, &format!("{name}.jsonl"))).ok_or(format!("{name} is not in {}; run `get` first", dir.display()))?;
    read(&p)
}
pub fn apart(train: Vec<Site>, held: &[&[Site]]) -> Vec<Site> {
    let seen: HashSet<String> = held.iter().flat_map(|l| l.iter().map(Site::key)).collect();
    train.into_iter().filter(|s| s.key().is_empty() || !seen.contains(&s.key())).collect()
}
pub fn get(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    println!("downloading {ARCHIVE}");
    let r = ureq::get(ARCHIVE).call().map_err(|e| e.to_string())?;
    tar::Archive::new(flate2::read::GzDecoder::new(r.into_body().into_reader())).unpack(dir).map_err(|e| e.to_string())?;
    for n in ["goedel_train", "goedel_val", "cm_minif2f", "cm_putnam_verified", "cm_axiom"] { println!("{n}: {} states", load(dir, n)?.len()) }
    Ok(())
}
