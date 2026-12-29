#[cfg(windows)] #[path = "windows/mod.rs"] mod sys;
#[cfg(target_vendor = "apple")] #[path = "macos/mod.rs"] mod sys;
#[cfg(target_os = "linux")] #[path = "linux/mod.rs"] mod sys;
#[cfg(target_arch = "wasm32")] #[path = "web/mod.rs"] mod sys;
#[cfg(unix)] mod unix;
pub use sys::*;
#[cfg(unix)] pub use unix::*;
#[cfg(not(target_arch = "wasm32"))] pub const WEB: bool = false;
#[cfg(not(target_arch = "wasm32"))] pub use std::time::Instant;
