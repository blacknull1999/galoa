//! Ghép giao diện (`ui`) hoặc dòng lệnh (`cli`) với phần xử lý (`engine`).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Bản cho trình duyệt chỉ dùng giao diện; phần xử lý ở lại máy chủ nên trình liên kết bỏ đi.
#![cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]
#[cfg(not(target_arch = "wasm32"))] mod cli;
mod engine;
mod os;
mod ui;
#[cfg(not(target_arch = "wasm32"))] mod web;
use engine::{store, update, Cmd};
use ui::{app::App, lang};

pub const ID: &str = env!("CARGO_PKG_NAME");
pub const NAME: &str = env!("CARGO_PKG_DESCRIPTION");

/// Trình duyệt gọi thẳng các hàm trong `os/web`.
#[cfg(target_arch = "wasm32")] fn main() {}
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    // Lỗi nặng ghi vào một tệp, lần sau đè lên lần trước.
    std::panic::set_hook(Box::new(|e| { let _ = store::put(&store::dir().join("loi.txt"), e.to_string().as_bytes()); }));
    let cfg = store::load("config.json");
    let (code, dark) = os::system();
    lang::set(lang::CODES.iter().position(|c| *c == cfg.s("lang")).unwrap_or(code));
    if let Some(code) = cli::main() { std::process::exit(code) }
    if os::handle() || update::ready() { return }
    // Trang web dùng chung phần xử lý với cửa sổ: mọi tin đi qua `web` trước khi tới cửa sổ.
    let (tx, rx) = web::join(engine::start(|| ()), os::wake);
    let _ = tx.send(Cmd::Load);
    let _ = tx.send(Cmd::Update);
    let dark = if cfg.has("dark") { cfg.b("dark") } else { dark };
    if let Some(end) = os::run(|| App::new(cfg, dark, tx, rx)) { let _ = store::save("config.json", &end); }
}
