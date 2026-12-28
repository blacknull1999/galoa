//! Lớp hệ điều hành. Phần còn lại của app chỉ gọi những tên dưới đây và không biết mình chạy trên hệ nào.
//!
//! - Cửa sổ: `run`, `wake`, `system`, `copy`, `Edit`
//! - Cài và gỡ: `handle`, `remove`, `PACK`, `SETUP`, `open_pack`
//! - Máy: `data_dir`, `write_private`, `map_file`, `font_files`, `crypt`, `zone`
//! - Chạy lệnh: `quiet`, `group`, `unzip`, `Job`, `NAMES`, `tool_dirs`, `console_text`
//! - Tệp và tiếng: `pick`, `save`, `Mic`, `Echo`, `Speaker`
//! - CLI của AI: `shown`, `get_cli`
//! - Mạng: `Http`; dòng lệnh: `console`
//! - Trình duyệt: `WEB` cho biết đang chạy trong trang web, `Instant` là đồng hồ
#[cfg(windows)] #[path = "windows/mod.rs"] mod sys;
#[cfg(target_vendor = "apple")] #[path = "macos/mod.rs"] mod sys;
#[cfg(target_os = "linux")] #[path = "linux/mod.rs"] mod sys;
#[cfg(target_arch = "wasm32")] #[path = "web/mod.rs"] mod sys;
#[cfg(unix)] mod unix;
pub use sys::*;
#[cfg(unix)] pub use unix::*;
#[cfg(not(target_arch = "wasm32"))] pub const WEB: bool = false;
#[cfg(not(target_arch = "wasm32"))] pub use std::time::Instant;
