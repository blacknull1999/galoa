//! Cầu nối với `assets/web/page.js`: nhận chuột, phím, tin của máy chủ; đưa ảnh App vẽ và việc App nhờ ra ngoài.
use crate::{engine::{files, json::{parse, V}, project::Project, Cmd, Event}, ui::{app::{Act, App, M}, lang}};
use std::{cell::{Cell, RefCell}, collections::HashMap, sync::{mpsc::{channel, Receiver, Sender}, Arc}};

#[link(wasm_import_module = "page")]
unsafe extern "C" {
    fn now() -> f64;
    fn send(p: *const u8, n: usize);
    fn edit_set(p: *const u8, n: usize) -> i32;
    fn edit_at(x: f32, y: f32, w: f32, h: f32);
    fn edit_hide();
    fn edit_focus();
    fn edit_look(bg: u32, fg: u32, hint: *const u8, n: usize);
    fn clip(p: *const u8, n: usize);
    fn save(name: *const u8, n: usize, p: *const u8, m: usize);
    fn pick(p: *const u8, n: usize);
    fn keep(p: *const u8, n: usize);
    fn oops(p: *const u8, n: usize);
}
/// Trang web gọi lại vào đây trong lúc App đang chạy thì bỏ qua, không sập.
struct Page { app: App, tx: Sender<Event>, jobs: Receiver<Cmd>, px: Vec<u32>, size: (f32, f32, f32), real: (i32, i32), pan: Option<(f32, f32)>, /** Bản đã nhận của từng bài. */ list: HashMap<String, V>, open: String }
thread_local! { static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) }; static WAS: Cell<(usize, bool)> = const { Cell::new((0, false)) }; }
fn with<T>(f: impl FnOnce(&mut Page) -> T) -> Option<T> { PAGE.with(|p| p.try_borrow_mut().ok()?.as_mut().map(f)) }
pub fn clock() -> f64 { unsafe { now() } }
pub fn wake() {}
pub fn system() -> (usize, bool) { WAS.get() }
pub fn copy(s: &str) { unsafe { clip(s.as_ptr(), s.len()) } }

/// Ô nhập là ô của trình duyệt, để bộ gõ tiếng Việt và bàn phím điện thoại chạy đúng. Chữ được chép sang đây sau mỗi lần gõ.
pub struct Edit { s: RefCell<String>, lines: Cell<i32>, scale: Cell<f32>, look: Cell<(u32, u32, &'static str)> }
pub const LINE: f32 = 20.0;
impl Edit {
    pub fn new() -> Edit { Edit { s: RefCell::default(), lines: Cell::new(1), scale: Cell::new(1.0), look: Cell::new((0, 0, "")) } }
    pub fn font(&self, s: f32) { self.scale.set(s) }
    pub fn height(&self, min: i32, max: i32) -> f32 { self.lines.get().clamp(min, max) as f32 * LINE * self.scale.get() }
    pub fn text(&self) -> String { self.s.borrow().clone() }
    pub fn set(&self, s: &str) { *self.s.borrow_mut() = s.replace("\r\n", "\n"); self.lines.set(unsafe { edit_set(s.as_ptr(), s.len()) }) }
    pub fn focus(&self) { unsafe { edit_focus() } }
    pub fn tone(&self, bg: u32, fg: u32) { let now = (bg, fg, lang::hint()); if self.look.replace(now) != now { unsafe { edit_look(bg, fg, now.2.as_ptr(), now.2.len()) } } }
    pub fn redraw(&self) {}
}

fn text(p: *mut u8, n: usize) -> String { String::from_utf8(bytes(p, n)).unwrap_or_default() }
/// Lấy lại vùng nhớ mà `alloc` đã đưa cho trang.
fn bytes(p: *mut u8, n: usize) -> Vec<u8> { if n == 0 { return vec![] } unsafe { Vec::from_raw_parts(p, n, n) } }
fn tell(v: V) { let s = v.dump(); unsafe { send(s.as_ptr(), s.len()) } }
/// Làm mọi việc App vừa nhờ: phần của trang thì làm tại chỗ, còn lại gửi máy chủ.
fn work(p: &mut Page) {
    while let Ok(c) = p.jobs.try_recv() { match c {
        Cmd::New(s, lang, files) => tell(crate::obj! { "do" => "new", "text" => s, "lang" => lang, "files" => list(files) }),
        Cmd::Say(id, s, files) => tell(crate::obj! { "do" => "say", "id" => id, "text" => s, "files" => list(files) }),
        Cmd::Go(id) => tell(crate::obj! { "do" => "go", "id" => id }),
        Cmd::Halt(id) => tell(crate::obj! { "do" => "halt", "id" => id }),
        Cmd::Tell(id, lang) => tell(crate::obj! { "do" => "tell", "id" => id, "lang" => lang }),
        Cmd::Attach => { let s = files::all().iter().map(|e| format!(".{e}")).collect::<Vec<_>>().join(","); unsafe { pick(s.as_ptr(), s.len()) } }
        Cmd::Export(n, b) => { unsafe { save(n.as_ptr(), n.len(), b.as_ptr(), b.len()) } let _ = p.tx.send(Event::Saved); }
        Cmd::Save(v) => { let s = v.dump(); unsafe { keep(s.as_ptr(), s.len()) } }
        _ => {}
    } }
    p.app.drain();
    let id = p.app.cur().map(|x| x.id.clone()).unwrap_or_default();
    if id != p.open { tell(crate::obj! { "do" => "open", "id" => &id }); p.open = id }
}
fn list(l: Vec<String>) -> Vec<V> { l.iter().map(V::from).collect() }

#[unsafe(no_mangle)] pub extern "C" fn alloc(n: usize) -> *mut u8 { let mut v = Vec::<u8>::with_capacity(n); let p = v.as_mut_ptr(); std::mem::forget(v); p }
#[unsafe(no_mangle)] pub extern "C" fn font(p: *mut u8, n: usize) { super::add_font(bytes(p, n)) }
#[unsafe(no_mangle)] pub extern "C" fn start(lang: usize, dark: i32, p: *mut u8, n: usize) {
    std::panic::set_hook(Box::new(|e| { let s = e.to_string(); unsafe { oops(s.as_ptr(), s.len()) } }));
    let mut cfg = parse(&text(p, n)).filter(|v| matches!(v, V::Obj(_))).unwrap_or_else(|| crate::obj! {});
    cfg.set("big", true);
    WAS.set((lang, dark != 0));
    lang::set(lang::CODES.iter().position(|c| *c == cfg.s("lang")).unwrap_or(lang));
    let dark = if cfg.has("dark") { cfg.b("dark") } else { dark != 0 };
    let ((tx, rx), (job, jobs)) = (channel(), channel());
    let app = App::new(cfg, dark, job, rx);
    PAGE.with(|x| *x.borrow_mut() = Some(Page { app, tx, jobs, px: vec![], size: (960.0, 760.0, 1.0), real: (0, 0), pan: None, list: HashMap::new(), open: String::new() }));
}
#[unsafe(no_mangle)] pub extern "C" fn size(w: f32, h: f32, s: f32) { with(|p| p.size = (w, h, s)); }
/// Vẽ một lần. Trả về số mili giây tới lần sau, -1 là đứng yên.
#[unsafe(no_mangle)] pub extern "C" fn frame() -> i32 {
    with(|p| {
        work(p);
        let (w, h, s) = p.size;
        let (w, h) = p.app.size(s, (w, h));
        p.real = ((w * s).round() as i32, (h * s).round() as i32);
        p.px.resize((p.real.0 * p.real.1) as usize, 0);
        let next = p.app.paint(&mut p.px, p.real.0, p.real.1);
        // Trình duyệt xếp màu đỏ trước, app xếp xanh trước.
        for c in &mut p.px { *c = 0xff00_0000 | *c & 0xff00 | (*c & 0xff) << 16 | *c >> 16 & 0xff }
        match p.app.place { Some(r) => unsafe { edit_at(r.x - M, r.y - M, r.w(), r.h()) }, None => unsafe { edit_hide() } }
        next.map_or(-1, |n| n as i32)
    }).unwrap_or(-1)
}
#[unsafe(no_mangle)] pub extern "C" fn pixels() -> *const u32 { with(|p| p.px.as_ptr()).unwrap_or(std::ptr::null()) }
#[unsafe(no_mangle)] pub extern "C" fn wide() -> i32 { with(|p| p.real.0).unwrap_or(0) }
#[unsafe(no_mangle)] pub extern "C" fn tall() -> i32 { with(|p| p.real.1).unwrap_or(0) }
#[unsafe(no_mangle)] pub extern "C" fn margin() -> f32 { M }
/// 0 di, 1 bấm, 2 nhả, 3 ra ngoài. Trả về kiểu con trỏ: 0 thường, 1 bàn tay, 2 chữ; cộng 4 là cần vẽ lại.
#[unsafe(no_mangle)] pub extern "C" fn mouse(kind: i32, x: f32, y: f32) -> i32 {
    with(|p| {
        let was = p.app.hit();
        let at = (x, y);
        p.app.mouse = if kind == 3 { (-1.0, -1.0) } else { (x + M, y + M) };
        let mut dirty = kind != 0;
        match kind {
            0 => if let Some(o) = p.pan.replace(at).or_else(|| { p.pan = None; None }) { p.app.pan(x - o.0, y - o.1); dirty = true },
            1 => { p.app.calm(); match p.app.hit() { Act::Nothing | Act::Grip => {} Act::Pan => p.pan = Some(at), Act::Text => { p.app.act(Act::Text); p.pan = Some(at) } a => p.app.act(a) } work(p) }
            _ => p.pan = None,
        }
        let hit = p.app.hit();
        let c = match hit { Act::Text => 2, Act::Nothing | Act::Grip | Act::Pan => 0, _ => 1 };
        c + if dirty || hit != was { 4 } else { 0 }
    }).unwrap_or(0)
}
#[unsafe(no_mangle)] pub extern "C" fn wheel(d: f32) { with(|p| p.app.wheel(d)); }
/// 1 Enter trong ô nhập, 2 Esc, 3 Tab, 4 Shift+Tab, 5 Enter hoặc phím cách ngoài ô, 6 Ctrl+A, 7 Ctrl+C. Trả về 1 là đã dùng phím, 2 là đưa con trỏ về ô nhập.
#[unsafe(no_mangle)] pub extern "C" fn key(k: i32) -> i32 {
    with(|p| { let r = match k { 1 => { p.app.act(Act::Send); 1 } 2 => { p.app.escape(); 1 } 3 | 4 => 1 + p.app.tab(k == 4) as i32, 5 => { let a = p.app.press(); p.app.act(a); 1 } _ => p.app.short(if k == 6 { 'a' } else { 'c' }) as i32 }; work(p); r }).unwrap_or(0)
}
#[unsafe(no_mangle)] pub extern "C" fn typed(p: *mut u8, n: usize, lines: i32) { let s = text(p, n); with(|x| { *x.app.edit.s.borrow_mut() = s; x.app.edit.lines.set(lines) }); }
#[unsafe(no_mangle)] pub extern "C" fn picked(p: *mut u8, n: usize) { let s = text(p, n); with(|x| { let _ = x.tx.send(Event::Picked(vec![s])); }); }
#[unsafe(no_mangle)] pub extern "C" fn failed(p: *mut u8, n: usize) { let s = text(p, n); with(|x| { let _ = x.tx.send(Event::Note(s)); }); }
/// Tin chữ của máy chủ: những mục vừa đổi của một bài, bài đã xoá, hoặc lỗi.
#[unsafe(no_mangle)] pub extern "C" fn message(p: *mut u8, n: usize) {
    let Some(v) = parse(&text(p, n)) else { return };
    with(|x| {
        if v.has("hello") {
            // Nối lại sau khi mất mạng: máy chủ gửi lại từ đầu; bài không còn thì bỏ.
            let now: Vec<&str> = v.get("hello").list().iter().map(|s| s.str()).collect();
            for id in x.list.keys().filter(|k| !now.contains(&k.as_str())) { let _ = x.tx.send(Event::Gone(id.clone())); }
            x.list.clear();
            if !x.open.is_empty() { tell(crate::obj! { "do" => "open", "id" => &x.open }) }
        }
        if v.has("note") { let _ = x.tx.send(Event::Note(v.s("note").into())); }
        if v.has("gone") { x.list.remove(v.s("gone")); let _ = x.tx.send(Event::Gone(v.s("gone").into())); }
        if v.has("id") {
            let id = v.s("id").to_string();
            let d = x.list.entry(id.clone()).or_insert_with(|| crate::obj! {});
            if let V::Obj(o) = v.get("set") { for (k, v) in o { d.set(k, v); } }
            if v.has("more") { let mut l = d.get("log").list().to_vec(); l.extend_from_slice(v.get("more").list()); d.set("log", l); }
            let mut q = Project::load(d);
            (q.id, q.running, q.talking) = (id, v.b("running"), v.b("talking"));
            let _ = x.tx.send(Event::Project(Arc::new(q)));
        }
    });
}
/// Bản PDF hoặc TeX máy chủ đẩy về: loại, độ dài mã bài, mã bài, rồi nội dung.
#[unsafe(no_mangle)] pub extern "C" fn blob(p: *mut u8, n: usize) {
    let b = bytes(p, n);
    let Some(k) = b.get(1).map(|k| 2 + *k as usize).filter(|k| *k <= b.len()) else { return };
    let id = String::from_utf8_lossy(&b[2..k]).into_owned();
    with(|x| { let _ = x.tx.send(Event::Sheet(id, b[0] == 1, b[k..].to_vec())); });
}
