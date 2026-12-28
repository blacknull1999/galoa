//! Nghe trong live chat: biết khi nào người dùng nói xong một lượt, khi nào là ngắt lời, khi nào chỉ là tiếng đệm.
use super::{ai::Stop, ear::{load, Talk}, voice::{Model, RATE}};
use crate::os::{Echo, Mic};
use std::{sync::{atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}, mpsc::{Receiver, TryRecvError}}, thread::sleep, time::{Duration, Instant}};

/// Có người đang nói, hoá ra không nói gì, chữ đang nghe, nói xong một lượt.
#[derive(Debug, PartialEq)] pub enum Heard { Ready, Voice, Nothing, Text(String), Turn(String) }
/// App đang đọc, đang nghĩ; độ to của tiếng, 0 tới 10.
#[derive(Default)] pub struct Now { pub speak: AtomicBool, pub think: AtomicBool, pub level: AtomicU32 }
fn loud(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }

// Các mốc theo quy tắc lượt nói của LiveKit, tính bằng giây.
/// Nói liền chừng này mới tính là ngắt lời.
const CUT_IN: f32 = 0.5;
/// Im chừng này là nghe lại cả câu. Câu đã trọn thì gửi luôn cho AI nghĩ trước; người dùng nói tiếp thì câu đó được rút về, gộp lại. Chưa có dấu chấm hoặc còn lửng thì đợi thêm.
const REST: f32 = 0.35;
const REST_BARE: f32 = 0.8;
const REST_LONG: f32 = 2.5;
/// Dừng loa vì có tiếng mà im chừng này không ra chữ nào thì đọc tiếp.
const FALSE: f32 = 2.0;
/// Loa chỉ được dừng chừng này để đợi chữ, dù phòng còn ồn.
const HOLD: f32 = 1.0;
/// Nói tiếp trong chừng này sau khi hết lượt là vừa bị cướp lời: các lượt sau đợi lâu hơn.
const AGAIN: f32 = 1.5;
/// Phần tiếng giữ lại trước lúc nhận ra có người nói.
const LEAD: usize = RATE / 2;
/// Tiếng dừng ở các từ này thì người nói chưa hết ý.
const OPEN: &[&str] = &["và", "thì", "là", "của", "nhưng", "vì", "nếu", "mà", "để", "với", "cho", "hoặc", "hay", "những", "các", "một", "bởi", "tại", "do", "khi", "ở", "từ", "như", "rằng", "về", "trong", "ừm", "ờ", "à", "kiểu"];
pub fn unfinished(t: &str) -> bool { !t.ends_with(['.', '?', '!']) && t.split_whitespace().last().is_some_and(|w| { let w = w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase(); OPEN.contains(&&*w) }) }
/// Tiếng đệm như "ừ", "vâng": người nghe đang theo dõi chứ không ngắt lời.
pub fn nod(t: &str) -> bool {
    let t = t.to_lowercase();
    let w: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    w.len() <= 3 && w.iter().all(|w| ["ừ", "ừm", "ờ", "à", "ạ", "vâng", "dạ", "ok", "okay", "oke", "rồi", "đúng", "hả", "uh", "ồ"].contains(w))
}
/// Micro nghe lại chính tiếng app đọc: từ bốn chữ trở lên và phần lớn là một đoạn liền trong câu đang đọc.
pub fn echoed(t: &str, said: &str) -> bool {
    let w = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
    let (t, said) = (w(t), w(said));
    let run = (0..t.len()).flat_map(|i| (0..said.len()).map(move |j| (i, j))).map(|(i, j)| t[i..].iter().zip(&said[j..]).take_while(|(a, b)| a == b).count()).max().unwrap_or(0);
    t.len() >= 4 && run * 4 >= t.len() * 3
}
/// Có người nói hay không, theo độ to so với tiếng nền; nền tự chỉnh theo phòng.
struct Gate { floor: f32, run: usize }
impl Gate {
    fn hears(&mut self, x: &[f32]) -> bool {
        let v = loud(x);
        self.floor = if v < self.floor { self.floor * 0.7 + v * 0.3 } else { (self.floor * 1.004).min(v) }.max(0.0004);
        // 60 mili giây liền mới tính, để tiếng gõ phím không lọt vào.
        self.run = if v > (self.floor * 3.0).max(0.002) { self.run + 1 } else { 0 };
        self.run >= 3
    }
}
/// Một lượt nói đang nghe, đo bằng số mẫu.
struct Turns<'a> { talk: Talk<'a>, gate: Gate, lead: Vec<f32>, rest: Vec<f32>, on: bool, told: bool, spoke: usize, quiet: usize, /** Từ lúc báo có người nói; từ lúc hết lượt trước; đợi thêm (giây). */ held: Option<usize>, since: usize, slow: f32 }
impl<'a> Turns<'a> {
    fn new(m: &'a Model) -> Self { let mut talk = Talk::new(m); talk.pause = 9.0; Turns { talk, gate: Gate { floor: 0.002, run: 0 }, lead: vec![], rest: vec![], on: false, told: false, spoke: 0, quiet: 0, held: None, since: usize::MAX / 2, slow: 0.0 } }
    fn clear(&mut self) { let t = &mut self.talk; t.x.clear(); t.done.clear(); t.open.clear(); (t.heard, t.wait) = (0, RATE / 2); (self.on, self.told, self.spoke, self.quiet, self.held) = (false, false, 0, 0, None) }
    fn push(&mut self, x: &[f32], say: &dyn Fn(Heard)) {
        const STEP: usize = RATE / 50;
        self.rest.extend_from_slice(x);
        let x: Vec<f32> = self.rest.drain(..self.rest.len() / STEP * STEP).collect();
        for c in x.chunks_exact(STEP) {
            if self.gate.hears(c) { (self.on, self.quiet) = (true, 0) } else { self.quiet += STEP }
            self.lead.extend_from_slice(c);
            if self.on { self.spoke += STEP }
            self.since = self.since.saturating_add(STEP);
            if let Some(h) = &mut self.held { *h += STEP }
        }
        let secs = |n: usize| n as f32 / RATE as f32;
        if self.on {
            let new = std::mem::take(&mut self.lead);
            let end = secs(self.quiet) >= REST;
            if !self.told && secs(self.spoke.saturating_sub(self.quiet)) >= CUT_IN {
                (self.told, self.held) = (true, Some(0));
                if secs(self.since.saturating_sub(self.spoke)) < AGAIN { self.slow = (self.slow + 0.4).min(1.2) }
                say(Heard::Voice)
            }
            if let Some(t) = self.talk.push(&new, end) { say(Heard::Text(t)) }
            if self.held.is_some_and(|h| secs(h) >= HOLD) { self.held = None; if self.talk.text().is_empty() { say(Heard::Nothing) } }
            self.on = !end;
            if !end { return }
            self.spoke = 0;
        } else { let n = self.lead.len().saturating_sub(LEAD); self.lead.drain(..n); }
        let t = self.talk.text();
        let wait = if t.is_empty() { FALSE } else if unfinished(&t) { REST_LONG } else if t.ends_with(['.', '?', '!']) { REST + self.slow } else { REST_BARE + self.slow };
        if secs(self.quiet) < wait { return }
        if !t.is_empty() { self.clear(); (self.since, self.slow) = (0, (self.slow - 0.1).max(0.0)); say(Heard::Turn(t)) } else if !self.talk.x.is_empty() { let told = self.told; self.clear(); if told { say(Heard::Nothing) } }
    }
}
/// Micro cho live: có khử tiếng loa thì nghe cả khi app đang đọc, không thì chỉ nghe lúc app im.
enum Source { Clean(Receiver<Vec<f32>>), Plain(Mic) }
pub fn converse(i: usize, stop: &Stop, now: &Now, say: &dyn Fn(Heard)) -> Result<(), String> {
    let mut mic = match Echo::start() { Some(e) => Source::Clean(e), None => Source::Plain(Mic::open().ok_or("NO_MIC")?) };
    let m = load(i)?;
    say(Heard::Ready);
    let (mut turns, mut last, mut any, t0) = (Turns::new(&m), Instant::now(), false, Instant::now());
    while !stop.on() && last.elapsed().as_secs() < 60 {
        let busy = now.speak.load(SeqCst);
        let x = match &mut mic {
            Source::Clean(e) => {
                let mut x = vec![];
                loop { match e.try_recv() { Ok(v) => x.extend(v), Err(TryRecvError::Empty) => break x, Err(_) => { mic = Source::Plain(Mic::open().ok_or("NO_MIC")?); break x } } }
            }
            Source::Plain(m) => { let x = m.read(false); if busy { turns.clear(); turns.lead.clear(); vec![] } else { x } }
        };
        any |= busy || x.iter().any(|v| *v != 0.0);
        if !any && t0.elapsed().as_secs() >= 4 { return Err("DEAD_MIC".into()) }
        if !x.is_empty() { now.level.store((loud(&x) * 90.0).min(10.0) as u32, SeqCst); turns.push(&x, say) }
        if busy || now.think.load(SeqCst) || !turns.talk.text().is_empty() { last = Instant::now() }
        sleep(Duration::from_millis(30));
    }
    Ok(())
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn knows_a_nod_from_an_answer() {
        assert!(nod("Vâng ạ.") && nod("ừm") && !nod("không phải") && unfinished("nếu n chẵn thì") && !unfinished("Chứng minh đi."));
        assert!(echoed("bài này đã giải xong rồi", "Bài này đã giải xong rồi, bạn xem nhé.") && !echoed("dừng lại đi", "Bài này đã giải xong rồi"));
    }
    /// Hai câu nói cách nhau quãng nghỉ dài không bao giờ dính vào một lượt; ngắt giữa câu thì có thể thành nhiều lượt và `live` gộp lại: cần mô hình tiếng Việt và ASR_PCM như ở `voice`.
    #[test] #[ignore] fn cuts_turns() {
        let m = load(super::super::ear::TONGUES.iter().position(|t| t.1 == "vi").unwrap()).unwrap();
        let read = |i: usize| -> Vec<f32> { std::fs::read(format!("{}/vi_vn-{i}.pcm", std::env::var("ASR_PCM").unwrap())).unwrap().chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect() };
        let x = [read(0), vec![0.0; RATE * 3], read(1), vec![0.0; RATE * 3]].concat();
        let (mut t, l) = (Turns::new(&m), std::cell::RefCell::new(vec![]));
        for c in x.chunks(RATE / 30) { t.push(c, &|h| if let Heard::Turn(s) = h { l.borrow_mut().push(s) }) }
        println!("{:#?}", l.borrow());
        let l = l.borrow();
        assert!(l.len() >= 2 && !l.iter().any(|s| s.contains("da") && s.contains("Đối với")) && l.join(" ").contains("5 trận liền"));
    }
}
