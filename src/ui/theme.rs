//! Hai bộ màu, nền như giấy. Mã vẽ chỉ dùng tên màu, không bao giờ ghi số màu.
use super::canvas::blend;
macro_rules! theme { ($($(#[$d:meta])* $n:ident $l:literal $k:literal),* $(,)?) => {
    #[derive(Clone, Copy)] pub struct Theme { $($(#[$d])* pub $n: u32),* }
    pub const LIGHT: Theme = Theme { $($n: $l),* };
    pub const DARK: Theme = Theme { $($n: $k),* };
    /// Bộ màu ở giữa lúc chuyển: 0 là sáng, 1 là tối.
    pub fn at(t: f32) -> Theme { Theme { $($n: blend(LIGHT.$n, DARK.$n, t)),* } }
} }
theme! {
    /** Nền giấy. */ bg 0xfffcfbf7 0xff191816, /** Cột bên trái. */ side 0xfff4f1e9 0xff131210, /** Thẻ, ô nhập. */ card 0xffffffff 0xff242320,
    ink 0xff1c1a17 0xffece8df, /** Chữ phụ. */ dim 0xff7d766a 0xff968f82, /** Vạch ngăn, viền. */ line 0xffe4dfd2 0xff35332e, /** Rãnh công tắc tắt. */ off 0xffe3dfd5 0xff3c3a35,
    /** Danh sách nổi. */ pop 0xffffffff 0xff2d2b27, /** Chuột ở trên. */ hover 0x0f1c1a17 0x16ffffff, accent 0xff2b5bc7 0xff7fa6ff, /** Công tắc bật. */ on 0xff2f8f57 0xff3fae6e,
    /** Định lý. */ blue 0xff2b5bc7 0xff7fa6ff, /** Định nghĩa. */ green 0xff2a7a4a 0xff6cc38d, /** Còn chờ. */ amber 0xff9a6409 0xffe0ab4f, red 0xffc0392b 0xffff7a6b,
    /** Chữ trên nền nhấn, nút tròn của công tắc. */ white 0xffffffff 0xffffffff, /** Chữ trên nền nhấn. */ on_ink 0xffffffff 0xff14120f,
}
