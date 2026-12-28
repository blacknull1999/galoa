//! Phần xử lý: chạy ở luồng riêng, nhận `Cmd`, trả `Event`. Không biết gì về giao diện nên thử được mà không cần cửa sổ.
pub mod agent;
pub mod ai;
pub mod chat;
pub mod ear;
pub mod files;
pub mod flow;
pub mod geo;
pub mod graph;
pub mod hash;
pub mod json;
pub mod lean;
pub mod live;
pub mod log;
pub mod markdown;
pub mod net;
pub mod paper;
pub mod phone;
pub mod place;
pub mod proc;
pub mod project;
pub mod prompts;
pub mod say;
pub mod setup;
pub mod store;
pub mod tongues;
pub mod tools;
pub mod tts;
pub mod turns;
pub mod update;
pub mod voice;
use chat::Room;
use project::Project;
use std::{collections::HashMap, sync::{mpsc::{channel, Receiver, Sender}, Arc, Mutex}};

/// Việc giao diện nhờ làm.
pub enum Cmd {
    /** Báo lại khi mọi việc gửi trước đó đã được nhận. */ Sync(Sender<()>), /** Trả lời tin cuối trong khung chat của bài. */ Answer(String),
    /** Tìm bản mới. */ Update, /** Cài bản đã tải. */ Install, Uninstall, Save(json::V),
    /** Đọc các bài đã lưu và tình trạng máy. */ Load, /** Bài mới: đề hoặc mã Lean, ngôn ngữ của lời văn, tệp kèm. */ New(String, usize, Vec<String>),
    Go(String), /** Nhận một bài đã sửa sẵn rồi chạy tiếp từ bước ghi trong đó. */ Put(Box<Project>), Halt(String), /** Một tin trong khung chat của bài. */ Say(String, String, Vec<String>), /** Kể lại lời giải bằng thứ tiếng khác. */ Tell(String, usize), Delete(String), /** Lưu lời giải ra chỗ người dùng chọn: tên gợi ý và nội dung. */ Export(String, Vec<u8>),
    /** Khoá API của một agent; rỗng là bỏ khoá. */ Key(usize, store::Secret), /** Sửa, thêm, xoá agent. */ Agent(usize, ai::Tweak), /** Cài hoặc đăng nhập một CLI. */ Repair(usize), /** Mở hộp chọn tệp. */ Attach, /** Bật tắt micro. */ Mic(bool), /** Chọn thứ tiếng để nói (tự tải mô hình), None là tắt. */ Voice(Option<usize>), /** Bật tắt live chat; bật thì tự tải phần nghe và phần đọc. */ Speech(bool), /** Chọn giọng đọc. */ Who(usize), /** Gọi: bài đang mở (None là bài mới) và ngôn ngữ của app. */ Call(Option<String>, usize), /** Bảo app im để mình nói. */ Hush, HangUp, /** Bật là tải Lean và Mathlib, tắt là dừng tải. */ Lean(bool), /** Bật tắt trang web; phần `web` làm việc này. */ Web(bool),
}
/// Kết quả báo về giao diện. Lỗi cũng là một kết quả, không bao giờ làm sập app.
#[derive(Debug)]
pub enum Event { /** Trang web: đang bật, và liên kết (rỗng là đang mở). */ Web(bool, String), /** Bản PDF (true) hoặc TeX của một bài, do máy chủ đẩy về trình duyệt. */ #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))] Sheet(String, bool, Vec<u8>), Updated, /** Dòng mới của nhật ký. */ Log(Vec<log::Row>), /** Xong việc lưu lời giải, kể cả khi người dùng bấm huỷ. */ Saved, Failed(String), Quit, Project(Arc<Project>), /** Bài đã bị xoá ở chỗ khác. */ Gone(String), /** Cài đặt gọi AI; không bao giờ kèm khoá. */ Ai(Vec<ai::Pick>), /** Từng CLI dùng được chưa. */ Cli([ai::Link; 3]), /** Các mô hình chọn được của từng agent. */ Models(Vec<Vec<String>>), /** Các tệp vừa chọn, đều dùng được. */ Picked(Vec<String>), /** Lỗi của việc vừa bấm, hiện cạnh ô nhập. */ Note(String), /** Cả bài nói từ lúc bật micro. */ Heard(String), /** Thứ tiếng đang chọn, phần trăm đang tải, đang nghe. */ Mic { tongue: Option<usize>, loading: Option<u32>, on: bool }, /** Live chat: đang bật, phần trăm đang tải, giọng đọc. */ Speech { on: bool, loading: Option<u32>, who: usize }, /** Cuộc gọi đang mở; None là đã tắt. */ Live(Option<live::State>), /** Phần trăm đã tải; None là không tải. */ Lean { have: bool, loading: Option<u32> } }

/// Mở phần xử lý. `wake` được gọi sau mỗi kết quả để giao diện tới lấy. Bỏ `Sender` đi là nó tự dừng.
pub fn start(wake: fn()) -> (Sender<Cmd>, Receiver<Event>) {
    let ((tx, jobs), (out, rx)) = (channel(), channel());
    log::listen(out.clone(), wake);
    std::thread::spawn(move || { let mut d = Desk { hub: Hub { out, wake, live: Arc::default(), rooms: Arc::default(), line: Arc::default() }, load: None, mic: None, speech: None }; let end = Arc::new(std::sync::atomic::AtomicBool::new(false)); { let (h, e) = (d.hub.clone(), end.clone()); std::thread::spawn(move || h.watch(&e)); } for c in jobs { d.run(c) } end.store(true, std::sync::atomic::Ordering::SeqCst); for (_, l) in d.hub.live.lock().unwrap_or_else(|e| e.into_inner()).iter() { l.0.now() } });
    (tx, rx)
}
type Live = Arc<Mutex<HashMap<String, (ai::Stop, agent::Mail)>>>;
/// Các bài đang mở và đang chạy, dùng chung cho mọi luồng.
#[derive(Clone)] struct Hub { out: Sender<Event>, wake: fn(), /** Các bài đang giải. */ live: Live, rooms: Arc<Mutex<HashMap<String, Arc<Room>>>>, /** Cuộc gọi live đang mở. */ line: Arc<Mutex<Option<live::Line>>> }
impl Hub {
    fn tell(&self, e: Event) { if let Event::Failed(m) | Event::Note(m) = &e { log::add("app", m) } let _ = self.out.send(e); (self.wake)() }
    fn put(&self, p: Project) -> Arc<Room> { let (id, r) = (p.id.clone(), Arc::new(Room::new(p, self.out.clone(), self.wake))); self.rooms.lock().unwrap_or_else(|e| e.into_inner()).insert(id, r.clone()); r }
    fn room(&self, id: &str) -> Option<Arc<Room>> { if let Some(r) = self.rooms.lock().unwrap_or_else(|e| e.into_inner()).get(id) { return Some(r.clone()) } Project::open(id).map(|p| self.put(p)) }
    /// Mỗi giây: đánh dấu bài mình đang chạy, nghe lệnh dừng từ tiến trình khác, và cập nhật những bài tiến trình khác vừa đổi.
    fn watch(&self, end: &std::sync::atomic::AtomicBool) {
        let mut was: HashMap<String, (Option<std::time::SystemTime>, bool)> = HashMap::new();
        let mut first = true;
        while !end.load(std::sync::atomic::Ordering::SeqCst) {
            let mut ids: Vec<String> = self.live.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect();
            ids.extend(self.rooms.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(_, r)| r.talk.lock().unwrap_or_else(|e| e.into_inner()).is_some()).map(|r| r.0.clone()));
            ids.sort(); ids.dedup();
            for id in &ids { beat(id); if std::fs::remove_file(project::file(id, "stop")).is_ok() { self.halt(id) } }
            let now: HashMap<String, _> = project::stamps().into_iter().map(|(id, t)| { let b = !ids.contains(&id) && busy(&id); (id, (t, b)) }).collect();
            for (id, k) in &now {
                if first || ids.contains(id) || was.get(id) == Some(k) { continue }
                let Some(mut p) = Project::open(id) else { continue };
                (p.running, p.talking) = (k.1 && p.settled, k.1 && !p.settled);
                let mut l = self.rooms.lock().unwrap_or_else(|e| e.into_inner());
                // Bài vừa tự ghi thì không có gì mới.
                if let Some(r) = l.get(id) { if !k.1 && !was.get(id).is_some_and(|w| w.1) && r.get().dump().dump() == p.dump().dump() { continue } l.remove(id); }
                drop(l);
                let _ = self.out.send(Event::Project(Arc::new(p)));
                (self.wake)();
            }
            for id in was.keys().filter(|id| !now.contains_key(*id)) { self.rooms.lock().unwrap_or_else(|e| e.into_inner()).remove(id); let _ = self.out.send(Event::Gone(id.clone())); (self.wake)() }
            (was, first) = (now, false);
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    fn on(&self, id: &str) -> bool { self.live.lock().unwrap_or_else(|e| e.into_inner()).contains_key(id) }
    fn go(&self, room: Arc<Room>) {
        let (v, id) = (store::load("ai.json"), room.get().id);
        let (stop, mail) = (ai::Stop::default(), agent::Mail::default());
        { let mut l = self.live.lock().unwrap_or_else(|e| e.into_inner()); if l.contains_key(&id) || room.gone() || elsewhere(&id) { return } beat(&id); l.insert(id.clone(), (stop.clone(), mail.clone())); }
        let live = self.live.clone();
        let r = flow::Run { ais: ai::Ai::all(&v), down: Default::default(), room, stop, mail };
        std::thread::spawn(move || {
            // Lỗi bất ngờ trong một bài không được làm bài khác hay cả app dừng theo.
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.go())).is_err() { r.edit(|p| { p.running = false; p.error = "CRASH".into() }) }
            live.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
            rest(&id);
        });
    }
    /// Dừng việc giải; không giải gì thì dừng câu trả lời đang chờ.
    fn halt(&self, id: &str) {
        if let Some(l) = self.live.lock().unwrap_or_else(|e| e.into_inner()).get(id) { return l.0.now() }
        if elsewhere(id) { let _ = std::fs::write(project::file(id, "stop"), ""); return }
        self.hush(id);
    }
    fn hush(&self, id: &str) { if let Some(r) = self.room(id) { if let Some(s) = &*r.talk.lock().unwrap_or_else(|e| e.into_inner()) { s.now() } } }
    /// Chờ bài `id` dừng hẳn.
    fn rest(&self, id: &str) { for _ in 0..600 { if !self.on(id) { break } std::thread::sleep(std::time::Duration::from_millis(100)) } }
    /// Trả lời người dùng ở luồng riêng. Đang trả lời dở mà có tin mới thì trả lời tiếp, không chạy hai lượt cùng lúc.
    fn talk(&self, room: Arc<Room>) {
        let stop = ai::Stop::default();
        { let mut t = room.talk.lock().unwrap_or_else(|e| e.into_inner()); if t.is_some() { return } beat(&room.get().id); *t = Some(stop.clone()); }
        let hub = self.clone();
        std::thread::spawn(move || loop {
            room.edit(|p| p.talking = true);
            let seen = room.get().asks();
            let a = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| chat::reply(&ai::Ai::all(&store::load("ai.json")), &room, &stop, hub.calling(&room.get().id)))).unwrap_or_else(|_| Err("CRASH".into()));
            match a { _ if stop.on() => {} Ok(a) => { hub.answer(&room, Some([&*a.text, a.ask.as_deref().unwrap_or(""), a.form.as_deref().unwrap_or("")].join("\n").trim())); hub.obey(&room, a) } Err(e) => { hub.answer(&room, None); log::add("chat", &e); room.edit(|p| p.tell("ai", "error", &e)) } }
            let mut t = room.talk.lock().unwrap_or_else(|e| e.into_inner());
            if stop.on() || room.get().asks() == seen { *t = None; room.edit(|p| p.talking = false); let id = room.get().id; if !hub.on(&id) { rest(&id) } return }
        });
    }
    /// Bài `id` có đang nói chuyện bằng giọng không.
    fn calling(&self, id: &str) -> bool { self.line.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|l| !l.stop.on() && l.id.as_deref() == Some(id)) }
    fn answer(&self, room: &Room, a: Option<&str>) { let id = room.get().id; if let Some(l) = self.line.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|l| l.id.as_ref() == Some(&id)) { let _ = l.answer.send(a.map(Into::into)); } }
    fn hang(&self) { if let Some(l) = self.line.lock().unwrap_or_else(|e| e.into_inner()).take() { l.stop.now() } }
    /// Ghi câu trả lời, rồi làm việc mô hình yêu cầu.
    fn obey(&self, room: &Arc<Room>, a: chat::Answer) {
        room.edit(|p| { p.tell("ai", "", &a.text); p.tell("ai", "ask", a.ask.as_deref().unwrap_or("")); p.tell("ai", "form", a.form.as_deref().unwrap_or("")) });
        let p = room.get();
        if let (Some(h), Some(l)) = (a.hint, self.live.lock().unwrap_or_else(|e| e.into_inner()).get(&p.id)) { l.1.put(h) }
        let Some(s) = a.solve else { return };
        if !p.settled { room.edit(|p| { p.settle(&s); p.geometry = a.geometry }) }
        else if s.is_empty() || s == p.input { if p.stage >= project::STAGES { return } }
        else if p.stage < project::STAGES { self.halt(&p.id); self.rest(&p.id); if self.on(&p.id) { return } room.edit(|p| { p.restart(&s); p.geometry = a.geometry }) }
        else {
            // Bài cũ đã xong thì giữ lại; đề mới thành một bài mới.
            let mut q = Project::new(s, p.lang);
            (q.settled, q.pasted, q.geometry) = (true, false, a.geometry);
            let r = self.put(q);
            r.edit(|_| ());
            return self.go(r);
        }
        self.go(room.clone());
    }
}
struct Desk { hub: Hub, load: Option<ai::Stop>, /** Lượt tải của live chat. */ speech: Option<ai::Stop>, /** Micro hoặc lượt tải giọng nói đang chạy. */ mic: Option<ai::Stop> }
impl Desk {
    fn tell(&self, e: Event) { self.hub.tell(e) }
    fn settings(&self, f: impl FnOnce(&mut json::V)) { let mut v = store::load("ai.json"); f(&mut v); if let Err(e) = store::save("ai.json", &v) { self.tell(Event::Failed(e.to_string())) } self.ai() }
    fn ai(&self) {
        let v = store::load("ai.json");
        self.tell(Event::Ai(ai::picks(&v)));
        self.probe(None);
        let (out, wake) = (self.hub.out.clone(), self.hub.wake);
        std::thread::spawn(move || { let _ = out.send(Event::Models(ai::models(&v))); wake() });
    }
    /// Dò CLI ở luồng riêng; `fix` thì mở cửa sổ cài hoặc đăng nhập trước.
    fn probe(&self, fix: Option<usize>) {
        let mut l: Vec<usize> = ai::picks(&store::load("ai.json")).iter().map(|p| p.cli).collect();
        l.sort(); l.dedup();
        let (out, wake) = (self.hub.out.clone(), self.hub.wake);
        std::thread::spawn(move || {
            if let Some(n) = fix { if let Err(e) = ai::repair(n) { let _ = out.send(Event::Note(e)); } }
            let mut o = [ai::Link::Ready; 3];
            for n in l { o[n] = ai::link(n) }
            let _ = out.send(Event::Cli(o));
            wake();
        });
    }
    /// Tải mô hình giọng nói nếu chưa có; `talk` thì nghe luôn.
    fn hear(&mut self, talk: bool) {
        let Some(i) = ear::chosen() else { return self.tell(Event::Mic { tongue: None, loading: None, on: false }) };
        if self.mic.as_ref().is_some_and(|s| !s.on()) { return }
        let s = ai::Stop::default();
        self.mic = Some(s.clone());
        let (out, wake) = (self.hub.out.clone(), self.hub.wake);
        std::thread::spawn(move || {
            let last = std::cell::Cell::new(999);
            let tell = |e| { let _ = out.send(e); wake() };
            let mut r = ear::fetch(i, &s, &|n| if last.replace(n) != n { tell(Event::Mic { tongue: Some(i), loading: Some(n), on: false }) });
            if r.is_ok() && talk && !s.on() {
                tell(Event::Mic { tongue: Some(i), loading: None, on: true });
                r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ear::listen(i, &s, &|t| tell(Event::Heard(t))))).unwrap_or_else(|_| Err("CRASH".into()));
            }
            // Đã bấm dừng thì giao diện tự đổi rồi; có khi lượt khác đang chạy.
            if s.on() { return }
            if let Err(e) = r { tell(Event::Note(e)) }
            s.now();
            tell(Event::Mic { tongue: Some(i), loading: None, on: false });
        });
    }
    /// Tải phần nghe và phần đọc cho live chat; đang tắt thì chỉ báo tình trạng.
    fn speech(&mut self) {
        let v = store::load("voice.json");
        let (on, who) = (v.b("live"), say::index(v.s("who")));
        if !on || live::ready() { return self.tell(Event::Speech { on, loading: None, who }) }
        if self.speech.as_ref().is_some_and(|s| !s.on()) { return }
        // Chưa chọn thứ tiếng nào để nói thì lấy tiếng Việt, cùng thứ tiếng với giọng đọc.
        let i = ear::chosen().or_else(|| { let i = ear::TONGUES.iter().position(|t| t.1 == "vi"); let _ = ear::choose(i); i }).unwrap_or(0);
        self.tell(Event::Mic { tongue: Some(i), loading: None, on: false });
        let s = ai::Stop::default();
        self.speech = Some(s.clone());
        let hub = self.hub.clone();
        std::thread::spawn(move || {
            let last = std::cell::Cell::new(999);
            let tell = |n: u32| if last.replace(n) != n { hub.tell(Event::Speech { on: true, loading: Some(n), who }) };
            tell(0);
            let r = ear::fetch(i, &s, &|n| tell(n / 6)).and_then(|_| say::fetch(&s, &|n| tell(16 + n * 84 / 100)));
            if s.on() { return }
            s.now();
            if let Err(e) = r { hub.tell(Event::Note(e)) }
            hub.tell(Event::Speech { on: true, loading: None, who });
        });
    }
    fn run(&mut self, c: Cmd) {
        match c {
            Cmd::Update => { let (out, wake) = (self.hub.out.clone(), self.hub.wake); std::thread::spawn(move || { let e = match update::fetch() { Ok(Some(_)) => Event::Updated, Ok(None) => return, Err(e) => Event::Failed(e) }; let _ = out.send(e); wake() }); }
            Cmd::Install => if update::ready() { self.tell(Event::Quit) },
            Cmd::Uninstall => crate::os::remove(),
            Cmd::Save(v) => if let Err(e) = store::save("config.json", &v) { self.tell(Event::Failed(e.to_string())) },
            Cmd::Load => {
                if !project::stamps().iter().any(|p| busy(&p.0)) { lean::sweep() }
                // Người dùng đang làm toán thì mở sẵn Lean, để bài đầu tiên cũng nhanh.
                if ready() && !Project::all().is_empty() { std::thread::spawn(|| { let _ = lean::save_snap(); let _ = lean::open(false, &|| false); }); }
                self.tell(Event::Log(log::past())); self.ai(); self.tell(Event::Lean { have: ready(), loading: None }); self.tell(Event::Mic { tongue: ear::chosen(), loading: None, on: false }); self.speech(); for p in Project::all().into_iter().rev() { self.tell(Event::Project(Arc::new(p))) } }
            Cmd::New(s, lang, files) => { let p = match Project::with(&s, lang, &files) { Ok(p) => p, Err(e) => return self.tell(Event::Note(e)) }; if let Err(e) = p.save() { self.tell(Event::Failed(e.to_string())) } self.tell(Event::Project(Arc::new(p.clone()))); let (r, on) = (self.hub.put(p.clone()), p.settled); if on { self.hub.go(r) } else { self.hub.talk(r) } }
            Cmd::Go(id) => if let Some(r) = self.hub.room(&id) { if !r.get().settled { self.hub.hush(&id); r.edit(|p| p.settle("")) } self.hub.go(r) },
            Cmd::Put(p) => { let r = self.hub.put(*p); r.edit(|_| ()); self.hub.go(r) }
            Cmd::Tell(id, lang) => if let Some(r) = self.hub.room(&id).filter(|r| r.get().stage >= project::STAGES && !self.hub.on(&id)) { if r.edit(|p| p.speak(lang)) { self.hub.go(r) } },
            Cmd::Export(name, bytes) => { let hub = self.hub.clone(); std::thread::spawn(move || {
                match crate::os::save(&name) {
                    Ok(Some(f)) => if std::fs::write(f, bytes).is_err() { hub.tell(Event::Note("NO_SAVE".into())) },
                    Ok(None) => {}
                    Err(e) => hub.tell(Event::Note(e)),
                }
                hub.tell(Event::Saved);
            }); }
            Cmd::Attach => {
                static OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                if OPEN.swap(true, std::sync::atomic::Ordering::SeqCst) { return }
                let (out, wake) = (self.hub.out.clone(), self.hub.wake);
                std::thread::spawn(move || {
                    let (mut good, mut bad) = (vec![], None);
                    match crate::os::pick(&files::all()) { Ok(l) => for f in l { match files::fits(&f) { Ok(()) => good.push(f), Err(e) => bad = Some(e) } }, Err(e) => bad = Some(e) }
                    OPEN.store(false, std::sync::atomic::Ordering::SeqCst);
                    let _ = out.send(Event::Picked(good));
                    if let Some(e) = bad { let _ = out.send(Event::Note(e)); }
                    wake();
                });
            }
            Cmd::Agent(i, e) => self.settings(|v| ai::change(v, i, e)),
            Cmd::Repair(n) => self.probe(Some(n)),
            Cmd::Mic(false) => if let Some(s) = self.mic.take() { s.now() },
            Cmd::Speech(on) => { if let Some(s) = self.speech.take() { s.now() } if !on { self.hub.hang() } if let Err(e) = ear::keep("live", on.into()) { self.tell(Event::Failed(e)) } self.speech() }
            Cmd::Who(i) => { if let Err(e) = ear::keep("who", say::names().get(i).map_or("", |n| &n.0).into()) { self.tell(Event::Failed(e)) } self.speech() }
            // Mô hình bị xoá hoặc vừa đổi thứ tiếng thì tải trước đã.
            Cmd::Call(id, lang) => if live::ready() { if let Some(s) = self.mic.take() { s.now() } live::start(&self.hub, id, lang) } else { self.tell(Event::Live(None)); self.speech() },
            Cmd::Hush => if let Some(l) = self.hub.line.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { l.hush.now() },
            Cmd::HangUp => self.hub.hang(),
            Cmd::Mic(true) => self.hear(true),
            Cmd::Voice(i) => { if let Some(s) = self.mic.take() { s.now() } if let Err(e) = ear::choose(i) { self.tell(Event::Failed(e)) } self.hear(false) }
            Cmd::Web(_) => {}
            Cmd::Sync(t) => { let _ = t.send(()); }
            Cmd::Answer(id) => if let Some(r) = self.hub.room(&id) { self.hub.talk(r) },
            Cmd::Halt(id) => self.hub.halt(&id),
            Cmd::Say(id, s, files) => {
                let Some(r) = self.hub.room(&id) else { return };
                let (s, media) = match files::join(&s, &files) { Ok(x) => x, Err(e) => return self.tell(Event::Note(e)) };
                r.edit(|p| { let s = project::shown(&s, &media); p.tell("user", "", &s); p.files.extend(media) });
                self.hub.talk(r);
            }
            Cmd::Delete(id) => { let hub = self.hub.clone(); std::thread::spawn(move || { let Some(r) = hub.room(&id) else { return }; r.delete(); hub.hush(&id); hub.halt(&id); hub.rest(&id); r.delete(); hub.rooms.lock().unwrap_or_else(|e| e.into_inner()).remove(&id); }); }
            Cmd::Key(i, k) => { let v = if k.open().trim().is_empty() { Some(String::new()) } else { store::Secret::new(k.open().trim().into()).lock() }; match v { Some(l) => self.settings(|v| ai::change(v, i, ai::Tweak::Key(l))), None => self.tell(Event::Failed("NO_LOCK".into())) } }
            Cmd::Lean(false) => if let Some(s) = self.load.take() { s.now() },
            Cmd::Lean(true) => {
                if self.load.as_ref().is_some_and(|s| !s.on()) || ready() { return }
                let s = ai::Stop::default();
                self.load = Some(s.clone());
                let (out, wake) = (self.hub.out.clone(), self.hub.wake);
                std::thread::spawn(move || {
                    let last = std::cell::Cell::new(999);
                    let tell = |n: u32| if last.replace(n) != n { let _ = out.send(Event::Lean { have: ready(), loading: Some(n) }); wake() };
                    tell(0);
                    let r = setup::install(&s, &tell);
                    let _ = out.send(Event::Lean { have: ready(), loading: None });
                    if let Err(e) = r { if !s.on() { let _ = out.send(Event::Failed(e)); } }
                    s.now();
                    wake();
                });
            }
        }
    }
}
/// Dấu của tiến trình đang làm bài `id`: tệp mới được chạm trong vài giây qua.
static MINE: Mutex<Vec<String>> = Mutex::new(vec![]);
fn beat(id: &str) { let mut l = MINE.lock().unwrap_or_else(|e| e.into_inner()); if !l.iter().any(|x| x == id) { l.push(id.into()) } let f = project::file(id, "run"); if f.parent().is_some_and(|d| d.is_dir()) { /* Ghi rỗng lên tệp rỗng thì Windows không đổi giờ của tệp. */ let _ = std::fs::write(f, std::process::id().to_string()); } }
fn rest(id: &str) { let mut l = MINE.lock().unwrap_or_else(|e| e.into_inner()); l.retain(|x| x != id); let _ = std::fs::remove_file(project::file(id, "run")); }
/// Bài đang được làm, ở đây hoặc ở tiến trình khác.
pub fn busy(id: &str) -> bool { std::fs::metadata(project::file(id, "run")).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().map_or(true, |e| e.as_secs() < 8)) }
pub fn elsewhere(id: &str) -> bool { busy(id) && !MINE.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|x| x == id) }
pub fn ready() -> bool { lean::exe("lean").is_some() && lean::has_mathlib() }

#[cfg(test)] pub use flow::tests as fakes;
#[cfg(test)]
mod tests {
    /// Nhịp báo đang chạy phải luôn đổi giờ của tệp, không thì sau 8 giây tiến trình khác tưởng bài đã dừng.
    #[test] fn beat_keeps_a_problem_busy() {
        let id = format!("be{:x}", std::process::id());
        let f = super::project::file(&id, "run");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        super::beat(&id);
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
        assert!(!super::busy(&id));
        super::beat(&id);
        let on = super::busy(&id);
        super::rest(&id);
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
        assert!(on);
    }
}
