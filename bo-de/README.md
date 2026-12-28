# Bộ đề và kết quả đo bước dịch đề sang Lean

Đo ngày 28/12/2026: Opus 5.6 đọc đề bằng lời rồi viết phát biểu Lean 4, mỗi đề một lượt. Lean 4.35.0 và Mathlib biên dịch; một AI cùng họ (Claude) đọc lại từng câu để tìm chỗ lệch nghĩa. Chưa có người ngoài chấm lại, và bộ đề có thể đã nằm trong dữ liệu huấn luyện của mô hình.

| Lượt đo | Prompt | Biên dịch được | Lệch nghĩa |
|---|---|---|---|
| Cả bộ ProofNet#, 186 đề | `cu` | 185 (đề 163 sai cú pháp) | 0 |
| 156 đề của bộ đó | `chuan` | 156 | 0 |
| 48 đề bốn thứ tiếng | `cu` | 48 | 0 |
| 24 đề khó, có đề cố ý sai | `cu` | 24 | 0 |
| 38 đề nhiều bẫy | `ngan` | 38 | 0 |
| 37 đề nhiều bẫy (một đề không có trả lời) | `day-du` | 37 | 0 |

App dùng `chuan`: gần giống `day-du`, chỉ sửa vài chữ. Nó ghi rõ điều kiện phải thêm vào đề bằng dòng `-- added:`.

Đề gốc thiếu điều kiện: 7, 20, 76, 89, 96, 102, 178. Đề gốc đảo chẵn và lẻ: 97.

## Tệp
Mỗi dòng của tệp `.jsonl` là một đề; `so` là số thứ tự, đếm từ 0. `T7` là đề 7 của ProofNet#, `H` là đề khó, `P` và `C` là bộ bốn thứ tiếng.
- `de/`: đề bằng lời. `proofnetsharp-test.jsonl` kèm cả đáp án Lean gốc.
- `prompt/`: bốn câu prompt đã thử. Bản app đang dùng nằm ở `src/engine/prompts.rs`.
- `ket-qua/`: phát biểu Lean của Opus. `so-voi-dap-an.jsonl` là kết quả Lean tự so 186 câu với đáp án gốc.

Tệp kết quả được lấy lại từ nhật ký và đã biên dịch lại, nên nhiều câu bị dồn thành một dòng. `76-de-prompt-chuan.jsonl` chỉ có 76 câu viết khác bản `cu`, không còn dòng `-- added:`; 80 câu kia có công thức trùng bản `cu`.

## Nguồn
[ProofNet#](https://huggingface.co/datasets/PAug/ProofNetSharp), giấy phép MIT, dựa trên [ProofNet](https://huggingface.co/datasets/hoskinson-center/proofnet).
