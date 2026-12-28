# Galoa Math

Viết đề toán bằng lời, app phát biểu nó bằng Lean 4, giải, rút gọn, rồi kể lại lời giải bằng ngôn ngữ tự nhiên. Đúng hay sai do nhân Lean quyết định, không phải do AI.

![Bài đọc](assets/man-hinh.png)

## Cài
Mở `galoa-math-Setup.exe`. App tự cài vào tài khoản của bạn, không cần quyền quản trị. Trong **Cài đặt**: bật **Lean 4 + Mathlib** (khoảng 10 GB, cần có Git; nên có máy 16 GB RAM trở lên; lần đầu app mất thêm chừng 40 giây để lưu sẵn Mathlib cho các lần sau mở nhanh), rồi chọn agent. Có từ 1 tới 4 agent; bấm vào một agent để đặt **CLI** (Claude Code, Codex, Hermes), **Mô hình**, **Khoá API** và **Địa chỉ API** của riêng nó. Để trống khoá và địa chỉ thì agent dùng tài khoản đã đăng nhập trên máy. Khoá được hệ điều hành mã hoá và chỉ đưa cho CLI của agent đó.

## Dùng
1. **Chat**: nói với AI về bài toán như chat thường, hoặc dán mã Lean có sẵn. Đề còn thiếu thì AI hỏi lại kèm vài câu trả lời để bấm, rồi đưa đề chuẩn cho bạn bấm **Chốt đề**; đề đã rõ thì nó tự bắt đầu giải. Nút kẹp để gửi kèm ảnh, PDF, tệp chữ; nút micro để nói, sau khi chọn thứ tiếng ở **Nhập bằng giọng nói** trong Cài đặt (tải khoảng 35 MB, nghe ngay trên máy); bật **Trò chuyện trực tiếp** thì khi ô trống nút gửi thành nút gọi, nói chen vào là app im (giọng đọc chỉ có tiếng Việt); nút **Model** đổi mô hình của agent 1. Enter để gửi, Shift+Enter để xuống dòng.
2. Đường tiến độ ngay trên ô nhập của **Chat**, mỗi bài đang chạy một đường sáu mốc, xong thì 30 phút sau tự ẩn: phát biểu → giải → bổ đề → chia nhỏ → rút gọn → lời văn. Nút vuông dừng rồi làm tiếp; nút ba chấm (có cả ở danh sách bên trái) đưa bài lên, xuống hoặc xoá.
3. **Bài đọc** là lời văn theo ngôn ngữ của app, đồ thị và mã Lean cạnh nhau: rê vào một chỗ thì cả ba cùng sáng; mọi bước kết thúc thì có nút **PDF** và **TeX** để xem nhanh, bôi đen, chép và tải về (PDF dàn từ chính bản TeX ngay trong app, không cần cài LaTeX; TeX cũng dịch được bằng `xelatex`). **Bản đồ** có mọi khai báo, lăn để phóng, kéo để dời. **Hội đồng** là diễn biến: một agent phát biểu, giải và cắt thành bổ đề nhỏ, điều kiện nó phải thêm vào đề được ghi rõ; Lean tự chứng minh những gì nó làm được, phần còn lại các agent chia nhau; rút gọn và kiểm lại không dùng AI. Có agent Haiku thì nó lo việc dịch và chép tệp. **Lean** là cả tệp mã. **Log** là nhật ký của cả app. Nút ở góc trên bên trái ẩn hoặc hiện danh sách bài.

## Trang web
Bật **Trang web** trong Cài đặt rồi **Chép liên kết** để gửi: người nhận dùng app qua trình duyệt, mọi việc vẫn chạy trên máy này và chung danh sách bài. Liên kết ra ngoài cần [cloudflared](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/) (`winget install Cloudflare.cloudflared`), chưa có thì chỉ mở được trên máy này; mạng hoặc VPN chặn cổng 7844 thì app báo và tự thử lại. Mỗi lần bật là một liên kết mới; tắt nút, tắt app hoặc hết 24 giờ là đóng. Ai có liên kết đều xem được mọi bài và giải bằng agent của bạn, nhưng không xoá được bài hay đụng tới agent, khoá, cài đặt máy.

## Dòng lệnh, MCP, API
`"%LOCALAPPDATA%\Programs\Galoa Math\galoa.cmd" help` liệt kê mọi lệnh; `guide` là hướng dẫn đầy đủ; `status` cho biết còn thiếu gì. Cắm vào Claude Code: `claude mcp add galoa-math -- "<đường dẫn>\galoa-math.exe" mcp`, vào Codex: `codex mcp add galoa-math -- "<đường dẫn>\galoa-math.exe" mcp`. `feed` đưa đầu vào của bạn vào thẳng một bước rồi làm tiếp từ đó (`state`, `solve`, `lemmas`, `split`, `shorten`, `explain`), `--until` dừng sau một bước; ví dụ rút gọn và kiểm một chứng minh có sẵn: `galoa.cmd feed shorten - --problem "đề bằng lời" < bai.lean`. `serve` mở API HTTP có mã bảo vệ, chỉ trên máy này. Khoá API chỉ đặt được bằng `agent_key` hoặc trong Cài đặt. Dữ liệu ở `%USERPROFILE%\.galoa-math\data`, app, dòng lệnh và MCP dùng chung.

## Build
```
rustup target add wasm32-unknown-unknown
cargo build --release
cargo test
cargo test --release speed -- --nocapture
cargo test --release --test app -- --ignored --nocapture
cargo test real_tex -- --ignored
cargo test whole_flow -- --ignored --nocapture
```

`real_tex` dịch thử bản TeX, cần có `xelatex`. Lệnh cuối chạy cả dây chuyền với Lean thật, Codex thật và cổng AI giả; cần đã tải Lean và cài Codex.

## Cấu trúc
- `src/ui/` giao diện tự vẽ: `app` khung chính, `view` trang của một bài, `rich` chữ có liên kết, `map` xếp đồ thị, `paper` gom lời giải thành bản in, `tex` đọc bản TeX và dàn trang, `sheet` bảng xem PDF và TeX
- `src/web.rs` máy chủ của trang web; `src/os/web/` và `assets/web/` chạy chính `src/ui/` trong trình duyệt bằng WebAssembly, `page.js` chỉ nối chuột phím và mạng
- `src/cli.rs` dòng lệnh, MCP và API, dùng chung một bảng lệnh
- `src/engine/` xử lý: `chat` nói chuyện và chốt đề, `flow` sáu bước, `agent` vòng lặp của một agent, `ai` gọi các CLI, `tools` công cụ Lean cho agent (MCP, chỉ nghe trên máy này), `log` nhật ký, `files` tệp kèm, `markdown` đổi chữ dán từ web, `ear`, `voice`, `zipformer`, `tongues` nghe, `say`, `tts`, `phone` đọc, `live` và `turns` trò chuyện trực tiếp, `lean` biên dịch, `graph` đồ thị và khử lặp, `paper` ghi PDF và TeX, `setup` tải Lean
- `src/os/` phần riêng của Windows, macOS, Linux
- `bo-de/` bộ đề và kết quả đo bước dịch đề sang Lean
- `assets/Export.lean` xuất cây biểu thức từ Lean; `assets/mau.tex` mẫu TeX chung cho mọi bài; `tests/mau/` mẫu và bài thử

Ghi công: phông DejaVu cho trang web (rút gọn, `assets/web/LICENSE_DEJAVU`); mô hình nghe TinyASR của Telegram (GPL-3.0, app tải về khi cần), cách giải mã theo Zipformer của k2-fsa/icefall (Apache-2.0); giọng đọc VieNeu-TTS và phiên âm sea-g2p (Apache-2.0); cách đặt công thức và ngắt dòng theo TeX, đọc trong mã Tectonic (MIT).
