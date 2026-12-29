use super::{ai::Stop, chat::Room, ear, log, project::{shown, Project}, say::{self, Cutter, Mouth, Said}, turns::{converse, echoed, nod, unfinished, Heard, Now}, Event, Hub};
use std::{sync::{atomic::Ordering::SeqCst, mpsc::{channel, Sender}, Arc, Mutex}, thread::sleep, time::{Duration, Instant}};

#[derive(Debug, Clone, Copy, PartialEq)] pub enum Step { Open, Listen, Think, Speak }
#[derive(Debug, Clone, PartialEq)] pub struct State { pub step: Step, pub level: u32, pub text: String }
pub struct Line { pub stop: Stop, pub id: Option<String>, pub answer: Sender<Option<String>>, pub hush: Stop }

pub fn ready() -> bool { say::ready() && ear::chosen().is_some_and(ear::ready) }
pub(super) fn start(hub: &Hub, id: Option<String>, lang: usize) {
    let mut l = hub.line.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = l.take() { l.stop.now() }
    let ((tx, rx), stop, hush) = (channel(), Stop::default(), Stop::default());
    *l = Some(Line { stop: stop.clone(), id: id.clone(), answer: tx, hush });
    let hub = hub.clone();
    std::thread::spawn(move || {
        let mut c = Call { hub, id, lang, stop: stop.clone(), mouth: Mouth::start(say::index(super::store::load("voice.json").s("who"))), next: String::new(), open: false, calm: None, last: String::new(), mine: None };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.go(&rx))).unwrap_or_else(|_| Err("CRASH".into()));
        if stop.on() { return }
        stop.now();
        if let Err(e) = r { c.hub.tell(Event::Note(e)) }
        c.hub.tell(Event::Live(None));
    });
}
struct Call { hub: Hub, id: Option<String>, lang: usize, stop: Stop, mouth: Mouth, next: String, open: bool, calm: Option<Instant>, last: String, mine: Option<(String, bool)> }
impl Call {
    fn room(&self) -> Option<Arc<Room>> { self.hub.room(self.id.as_ref()?) }
    fn busy(&self) -> bool { self.room().is_some_and(|r| r.talk.lock().unwrap_or_else(|e| e.into_inner()).is_some()) }
    fn go(&mut self, answers: &std::sync::mpsc::Receiver<Option<String>>) -> Result<(), String> {
        let tongue = ear::chosen().ok_or("BAD_FILE")?;
        let (now, (tx, heard)) = (Arc::new(Now::default()), channel());
        let (mut was, mut text, mut on) = (None, String::new(), false);
        let over: Arc<Mutex<Option<Result<(), String>>>> = Arc::default();
        while !self.stop.on() {
            while let Ok(s) = self.mouth.rx.try_recv() { match s {
                Said::Failed(e) => return Err(e),
                Said::Ready => { let (n, s, o, tx) = (now.clone(), self.stop.clone(), over.clone(), tx.clone()); std::thread::spawn(move || { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| converse(tongue, &s, &n, &|h| { let _ = tx.send(h); }))).unwrap_or_else(|_| Err("CRASH".into())); *o.lock().unwrap_or_else(|e| e.into_inner()) = Some(r) }); }
            } }
            if let Some(r) = over.lock().unwrap_or_else(|e| e.into_inner()).take() { return r }
            while let Ok(a) = answers.try_recv() { if let Some(a) = a { if !self.open { for l in Cutter::default().feed(&(a.clone() + "\n")) { self.mouth.say(l) } self.mouth.end(); } self.last = a } }
            let busy = self.busy();
            while let Ok(h) = heard.try_recv() { match h {
                Heard::Ready => on = true,
                Heard::Voice => if self.mouth.talking() && self.calm.is_some_and(|t| t.elapsed().as_secs() >= 3) { self.mouth.pause(true) },
                Heard::Nothing => { self.mouth.pause(false); self.open = false; self.post() }
                Heard::Text(t) => { self.listen(&t, busy); text = t }
                Heard::Turn(t) => {
                    text.clear();
                    if self.idle(&t, busy) { self.mouth.pause(false) } else { self.quiet(true); if !self.next.is_empty() { self.next.push(' ') } self.next += &t; self.open = false }
                    self.post();
                }
            } }
            if self.hub.line.lock().unwrap_or_else(|e| e.into_inner()).as_mut().is_some_and(|l| std::mem::take(&mut l.hush).on()) { self.quiet(false); self.open = false; self.next.clear(); text.clear() }
            let speak = self.mouth.talking();
            if speak { self.calm.get_or_insert_with(Instant::now); }
            now.speak.store(speak, SeqCst);
            now.think.store(busy, SeqCst);
            let s = State { step: if !on { Step::Open } else if speak { Step::Speak } else if busy { Step::Think } else { Step::Listen }, level: if on { now.level.load(SeqCst) } else { 0 }, text: text.clone() };
            if was.as_ref() != Some(&s) { self.hub.tell(Event::Live(Some(s.clone()))); was = Some(s) }
            sleep(Duration::from_millis(40));
        }
        Ok(())
    }
    fn idle(&self, t: &str, busy: bool) -> bool {
        let speak = self.mouth.talking();
        if self.open || !(busy || speak) { return false }
        let asked = !busy && self.last.trim_end().chars().rev().take(40).any(|c| c == '?');
        nod(t) && !asked || speak && echoed(t, &self.last)
    }
    fn listen(&mut self, t: &str, busy: bool) {
        let n = t.split_whitespace().count();
        if self.open || n < 2 || unfinished(t) && n < 3 { return }
        if busy || self.mouth.talking() { if self.idle(t, busy) { self.mouth.pause(false) } else { self.quiet(true) } }
    }
    fn quiet(&mut self, join: bool) {
        let (busy, on) = (self.busy(), self.mouth.talking());
        let heard = self.mouth.hush();
        if !(busy || on) { return }
        self.open = join;
        let Some(r) = self.room() else { return };
        if busy { self.hub.hush(&r.get().id); for _ in 0..100 { if !self.busy() { break } sleep(Duration::from_millis(30)) } }
        let Some((ask, settled)) = self.mine.take().filter(|_| join && heard.is_empty()) else { return };
        let back = r.edit(|p| {
            if p.settled != settled { return false }
            let n = p.chat.len();
            let k = if n > 1 && p.chat[n - 1].who == "ai" && p.chat[n - 1].kind.is_empty() { n - 2 } else { n.wrapping_sub(1) };
            let ok = p.chat.get(k).is_some_and(|l| l.who == "user" && l.text == ask);
            if ok { p.chat.truncate(k) }
            ok
        });
        if back { self.next = ask }
    }
    fn post(&mut self) {
        if self.open || self.next.is_empty() || self.busy() { return }
        let s = std::mem::take(&mut self.next);
        let r = match self.room() {
            Some(r) => { r.edit(|p| { if p.chat.is_empty() { p.title = super::project::cut(&s, 70) } p.tell("user", "", &shown(&s, &[])) }); r }
            None => {
                let p = match Project::with(&s, self.lang, &[]) { Ok(p) => p, Err(e) => return log::add("live", &e) };
                let _ = p.save();
                self.id = Some(p.id.clone());
                if let Some(l) = self.hub.line.lock().unwrap_or_else(|e| e.into_inner()).as_mut() { l.id = self.id.clone() }
                self.hub.tell(Event::Project(Arc::new(p.clone())));
                self.hub.put(p)
            }
        };
        let p = r.get();
        self.mine = p.chat.last().map(|l| (l.text.clone(), p.settled));
        self.hub.talk(r);
    }
}
