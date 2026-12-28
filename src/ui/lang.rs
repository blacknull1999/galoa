//! Mọi chữ trong app. Mỗi câu đủ bốn thứ tiếng, thiếu một là không build được. `{}` là chỗ điền.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
pub type T = [&'static str; 4]; // Anh, Trung, Nga, Việt
pub const CODES: T = ["en", "zh", "ru", "vi"];
pub const NAMES: T = ["English", "中文", "Русский", "Tiếng Việt"];

pub const SETTINGS: T = ["Settings", "设置", "Настройки", "Cài đặt"];
pub const DARK: T = ["Dark mode", "深色模式", "Тёмная тема", "Giao diện tối"];
pub const LANGUAGE: T = ["Language", "语言", "Язык", "Ngôn ngữ"];
pub const WEB: T = ["Website", "网站", "Веб-сайт", "Trang web"];
pub const LINK: T = ["Copy link", "复制链接", "Копировать ссылку", "Chép liên kết"];
pub const UPDATE: T = ["Update", "更新", "Обновить", "Cập nhật"];
pub const UNINSTALL: T = ["Uninstall", "卸载", "Удалить", "Gỡ cài đặt"];
pub const SURE: T = ["Uninstall {} and its data?", "卸载 {} 及其数据？", "Удалить {} и данные?", "Gỡ {} và dữ liệu của app?"];
pub const CANCEL: T = ["Cancel", "取消", "Отмена", "Huỷ"];
pub const STUCK: T = ["{} is running and could not be closed. Close it and try again.", "{} 正在运行且无法关闭。请先关闭再试。", "{} работает и не закрывается. Закройте его и попробуйте снова.", "{} đang chạy và không tự tắt được. Hãy thoát nó rồi thử lại."];
pub const NO_COPY: T = ["Could not write the file: {}", "无法写入文件：{}", "Не удалось записать файл: {}", "Không ghi được tệp: {}"];

pub const KEY: T = ["API key", "API 密钥", "Ключ API", "Khoá API"];
pub const BASE: T = ["API address", "API 地址", "Адрес API", "Địa chỉ API"];
pub const LOCAL: T = ["This computer", "本机", "С компьютера", "Theo máy"];
pub const USUAL: T = ["Default", "默认", "По умолчанию", "Mặc định"];
pub const MODEL: T = ["Model", "模型", "Модель", "Mô hình"];
pub const AI: T = ["CLI"; 4];
pub const AGENT: T = ["Agent {}", "智能体 {}", "Агент {}", "Agent {}"];
pub const LESS: T = ["Delete agent", "删除智能体", "Удалить агента", "Xoá agent"];
pub const MORE: T = ["Add agent", "添加智能体", "Добавить агента", "Thêm agent"];
pub const INSTALL: T = ["Install", "安装", "Установить", "Cài"];
pub const LOGIN: T = ["Sign in to", "登录", "Войти в", "Đăng nhập"];
pub const VOICE: T = ["Voice input", "语音输入", "Голосовой ввод", "Nhập bằng giọng nói"];
pub const OFF: T = ["No", "无", "Нет", "Không"];
pub const LIVE: T = ["Live chat", "语音对话", "Живой разговор", "Trò chuyện trực tiếp"];
pub const READER: T = ["Reading voice", "朗读声音", "Голос", "Giọng đọc"];
pub const OPENING: T = ["Getting ready…", "正在准备…", "Подготовка…", "Đang chuẩn bị…"];
pub const THINKING: T = ["Thinking…", "正在思考…", "Думаю…", "Đang nghĩ…"];
pub const SPEAKING: T = ["Speaking…", "正在说话…", "Говорю…", "Đang nói…"];
/// Loại giọng đọc: nam hay nữ, miền nào của Việt Nam.
pub fn reader(k: &str) -> String {
    let (a, b) = k.split_once(' ').unwrap_or((k, ""));
    let a = t(if a == "Nam" { ["male", "男", "мужской", "nam"] } else { ["female", "女", "женский", "nữ"] });
    let b = t(match b { "Bắc" => ["North", "北部", "север", "miền Bắc"], "Trung" => ["Central", "中部", "центр", "miền Trung"], _ => ["South", "南部", "юг", "miền Nam"] });
    format!("{a}, {b}")
}
pub const LISTENING: T = ["Listening…", "正在聆听…", "Слушаю…", "Đang nghe…"];
pub const NEW: T = ["New problem", "新问题", "Новая задача", "Bài mới"];
pub const ASK: T = ["What shall we prove?", "要证明什么？", "Что докажем?", "Chứng minh điều gì?"];
pub const ADD_KEY: T = ["Add an API key", "添加 API 密钥", "Добавить ключ API", "Thêm khoá API"];
pub const GET_LEAN: T = ["Download Lean and Mathlib", "下载 Lean 与 Mathlib", "Загрузить Lean и Mathlib", "Tải Lean và Mathlib"];
pub const HINT: T = ["Write a problem, or paste Lean code…", "写下问题，或粘贴 Lean 代码…", "Опишите задачу или вставьте код Lean…", "Viết đề bài, hoặc dán mã Lean…"];
pub const HINT_KEY: T = ["Paste the key, press Enter", "粘贴密钥后按 Enter", "Вставьте ключ и нажмите Enter", "Dán khoá rồi bấm Enter"];
pub const HINT_STEER: T = ["Message the AI…", "给 AI 发消息…", "Написать ИИ…", "Nhắn cho AI…"];
pub const DELETE: T = ["Delete", "删除", "Удалить", "Xoá"];
pub const SURE_DELETE: T = ["Delete “{}”?", "删除“{}”？", "Удалить «{}»?", "Xoá “{}”?"];
pub const TASK: [T; 3] = [["Move up", "上移", "Выше", "Đưa lên trên"], ["Move down", "下移", "Ниже", "Đưa xuống dưới"], DELETE];
pub const SEE: T = ["Read the solution", "阅读解答", "Читать решение", "Đọc lời giải"];
pub const COPY: T = ["Copy", "复制", "Копировать", "Chép"];

pub const TABS: [T; 6] = [["Chat", "对话", "Чат", "Chat"], ["Reading", "阅读", "Чтение", "Bài đọc"], ["Map", "图谱", "Карта", "Bản đồ"], ["Council", "议会", "Совет", "Hội đồng"], ["Lean", "Lean", "Lean", "Lean"], ["Log", "日志", "Журнал", "Log"]];
pub const STAGES: [T; 6] = [["State", "陈述", "Условие", "Phát biểu"], ["Solve", "求解", "Решение", "Giải"], ["Lemmas", "引理", "Леммы", "Bổ đề"], ["Split", "拆分", "Разбиение", "Chia nhỏ"], ["Shorten", "精简", "Сжатие", "Rút gọn"], ["Explain", "转述", "Изложение", "Lời văn"]];

pub const STOP: T = ["Stop", "停止", "Стоп", "Dừng"];
pub const RUN: T = ["Continue", "继续", "Дальше", "Chạy tiếp"];
pub const QUESTION: T = ["Question", "问题", "Вопрос", "Cần hỏi lại"];
pub const FORM: T = ["The problem, for you to confirm", "请确认题目", "Подтвердите условие", "Đề chuẩn, chờ bạn chốt"];
pub const SETTLE: T = ["Confirm and solve", "确认并求解", "Подтвердить и решать", "Chốt đề"];
pub const PROBLEM: T = ["The problem", "题目", "Задача", "Đề bài"];
pub const DEFS: T = ["Definitions", "定义", "Определения", "Các định nghĩa"];
pub const THEOREM: T = ["Theorem 1.", "定理 1。", "Теорема 1.", "Định lý 1."];
pub const ABSTRACT: T = ["Abstract.", "摘要。", "Аннотация.", "Tóm tắt."];
pub const DEFINITION: T = ["Definition {}.", "定义 {}。", "Определение {}.", "Định nghĩa {}."];
pub const LEMMA: T = ["Lemma {}.", "引理 {}。", "Лемма {}.", "Bổ đề {}."];
pub const RESULT: T = ["Main result", "主要结果", "Основной результат", "Kết quả chính"];
pub const QED: T = ["Proof.", "证明。", "Доказательство.", "Chứng minh."];
pub const PROOF: T = ["The proof", "证明", "Доказательство", "Chứng minh"];
pub const PROVEN: T = ["Proven", "已证明", "Доказано", "Đã chứng minh"];
pub const LEMMAS: T = ["Lemmas", "引理", "Леммы", "Bổ đề"];
pub const OPEN: T = ["Unsolved", "未解决", "Не решено", "Chưa giải quyết"];
pub const WAITING: T = ["Waiting on others", "依赖未解决项", "Ждёт других", "Còn chờ phần khác"];
pub const GRAPH: T = ["Statement dependency graph", "陈述依赖图", "Граф зависимостей", "Đồ thị phụ thuộc phát biểu"];
pub const TH: T = ["theorem", "定理", "теорема", "định lý"];
pub const DF: T = ["definition", "定义", "определение", "định nghĩa"];
pub const MENTIONS: T = ["mentions", "提及", "упоминает", "nhắc tới"];
pub const KERNEL_YES: T = ["The Lean {} kernel accepts the whole proof. No `sorry` is left.", "Lean {} 内核接受了整个证明，没有遗留 `sorry`。", "Ядро Lean {} принимает всё доказательство. `sorry` не осталось.", "Nhân Lean {} chấp nhận toàn bộ chứng minh. Không còn `sorry`."];
pub const KERNEL_NO: T = ["The proof is not finished: {} statement(s) still contain `sorry`.", "证明尚未完成：仍有 {} 条陈述包含 `sorry`。", "Доказательство не закончено: `sorry` осталось в утверждениях: {}.", "Chứng minh chưa xong: còn {} phát biểu chứa `sorry`."];
pub const AXIOMS: T = ["Axioms used: {}.", "使用的公理：{}。", "Использованы аксиомы: {}.", "Tiên đề đã dùng: {}."];
pub const NONE: T = ["none", "无", "нет", "không có"];
pub const BY_AI: T = ["The prose was written by AI ({}). The kernel checks the proof, not the prose, nor whether the Lean statement matches the problem.", "文字由 AI（{}）撰写。内核检查证明，但不检查文字，也不检查 Lean 陈述是否与题目一致。", "Текст написан ИИ ({}). Ядро проверяет доказательство, но не текст и не соответствие утверждения Lean задаче.", "Lời văn do AI ({}) viết. Nhân Lean kiểm chứng minh, không kiểm lời văn, cũng không kiểm phát biểu Lean có đúng ý đề hay không."];
pub const MAYBE: T = ["Check the problem statement: {}", "请核对题目：{}", "Проверьте условие: {}", "Kiểm lại đề: {}"];
pub const FALSE: T = ["The model believes this is false; Lean has not verified that. {}", "模型认为该命题为假，但 Lean 未予验证。{}", "Модель считает это ложным; Lean этого не проверял. {}", "Mô hình cho là đề sai; Lean chưa kiểm chứng điều này. {}"];
pub const TOKENS: T = ["{} tokens", "{} 个词元", "{} токенов", "{} token"];

pub const COLOUR: T = ["Colour by", "着色", "Цвет", "Tô màu theo"];
pub const SHADES: [T; 3] = [["Status", "状态", "Статус", "Tình trạng"], ["Cluster", "聚类", "Кластер", "Cụm"], ["Depth", "深度", "Глубина", "Độ sâu"]];
pub const SHOW_DEAD: T = ["Unused and duplicates", "未用与重复", "Лишние и дубли", "Thừa và trùng"];
pub const USES: T = ["Uses", "依赖", "Использует", "Dùng"];
pub const USED_BY: T = ["Used by", "被使用", "Используется в", "Được dùng bởi"];
pub const FROM_MATHLIB: T = ["From Mathlib and Lean", "来自 Mathlib 与 Lean", "Из Mathlib и Lean", "Từ Mathlib và Lean"];
pub const PATH: T = ["Path from the goal", "到目标的路径", "Путь от цели", "Đường từ đích"];
pub const BELOW: T = ["Everything it needs", "全部依赖", "Всё, что нужно", "Mọi thứ nó cần"];
pub const ABOVE: T = ["Everything that breaks", "受影响的全部", "Всё, что сломается", "Mọi thứ sẽ hỏng theo"];
pub const LINES: T = ["lines", "行", "строк", "dòng"];
pub const SAME: T = ["Duplicate of {}", "与 {} 重复", "Дубликат {}", "Trùng với {}"];
pub const DEAD: T = ["Unused", "未使用", "Не используется", "Không dùng tới"];
pub const EMPTY: T = ["Nothing here yet", "暂无内容", "Пока пусто", "Chưa có gì"];

const WHO: [(&str, T); 9] = [("Reader", ["Reader", "读取", "Чтец", "Đọc tệp"]), ("Statement", ["Statement", "陈述", "Формулировка", "Phát biểu"]), ("Planner", ["Solver", "求解", "Решатель", "Người giải"]), ("Prover", ["Prover", "证明", "Доказывающий", "Chứng minh bổ đề"]), ("Splitter", ["Splitter", "拆分", "Разбиение", "Chia nhỏ"]), ("Grader", ["Reviewer", "核对", "Проверяющий", "Người đối chiếu đề"]), ("Shortener", ["Shortener", "精简", "Редактор", "Rút gọn"]), ("Writer", ["Writer", "转述", "Автор", "Người viết"]), ("Lean", ["Lean", "Lean", "Lean", "Lean"])];
const KINDS: [(&str, T); 12] = [("say", ["thinks", "思考", "думает", "nghĩ"]), ("lean", ["Lean answers", "Lean 回复", "ответ Lean", "Lean trả lời"]), ("search", ["searches", "搜索", "ищет", "tìm"]), ("read", ["reads", "阅读", "читает", "đọc"]), ("pass", ["accepted", "通过", "принято", "được nhận"]), ("steer", ["message", "留言", "сообщение", "lời dặn"]), ("shrink", ["summarised", "已总结", "сводка", "tóm tắt"]), ("wrong", ["says it is false", "认为为假", "считает ложным", "cho là sai"]), ("grade", ["remarks", "意见", "замечания", "nhận xét"]), ("tidy", ["result", "结果", "итог", "kết quả"]), ("write", ["wrote", "撰写", "написал", "đã viết"]), ("marks", ["marks", "评分", "оценка", "chấm"])];
const ERRORS: [(&str, T); 36] = [
    ("OPEN", ["Some lemmas are still unproven. Continue to try again, or give a hint in the chat.", "仍有引理未证明。可继续重试，或在对话中给出提示。", "Некоторые леммы ещё не доказаны. Продолжите или дайте подсказку в чате.", "Còn bổ đề chưa chứng minh được. Bấm chạy tiếp để thử lại, hoặc gợi ý trong chat."]),
    ("NO_SPEAKER", ["The speaker could not be opened.", "无法打开扬声器。", "Не удалось открыть динамик.", "Không mở được loa."]),
    ("NO_SAVE", ["The file could not be saved there.", "无法保存到该位置。", "Не удалось сохранить файл.", "Không lưu được tệp vào chỗ đó."]),
    ("NO_TOOL", ["Not found on this computer:", "此电脑上未找到：", "Не найдено на этом компьютере:", "Máy chưa cài:"]),
    ("NO_TUNNEL", ["cloudflared is not installed, so the link works on this computer only. Install it, then turn the website on again: winget install Cloudflare.cloudflared", "未安装 cloudflared，链接只能在本机使用。安装后重新打开网站：winget install Cloudflare.cloudflared", "cloudflared не установлен, ссылка работает только на этом компьютере. Установите его и включите сайт снова: winget install Cloudflare.cloudflared", "Máy chưa có cloudflared nên liên kết chỉ mở được trên máy này. Cài rồi bật lại trang web: winget install Cloudflare.cloudflared"]),
    ("BLOCKED", ["The network or a VPN is blocking cloudflared (port 7844), so there is no link yet. The app keeps trying; try another VPN server or another network.", "网络或 VPN 阻止了 cloudflared（端口 7844），暂时没有链接。应用会继续尝试；请更换 VPN 服务器或网络。", "Сеть или VPN блокирует cloudflared (порт 7844), ссылки пока нет. Приложение продолжает попытки; смените сервер VPN или сеть.", "Mạng hoặc VPN đang chặn cloudflared (cổng 7844) nên chưa có liên kết. App vẫn đang thử lại; hãy đổi máy chủ VPN hoặc đổi mạng."]),
    ("TUNNEL", ["The public link could not be opened:", "无法打开公开链接：", "Не удалось открыть публичную ссылку:", "Không mở được liên kết ra ngoài:"]),
    ("SLOW", ["Too many messages at once. Wait a few seconds.", "消息过于频繁，请稍等几秒。", "Слишком много сообщений. Подождите несколько секунд.", "Gửi dồn dập quá. Chờ vài giây rồi gửi lại."]),
    ("LONG", ["The text is too long.", "文字过长。", "Текст слишком длинный.", "Nội dung dài quá."]),
    ("NO_LEAN", ["Lean is not ready on the server yet.", "服务器上的 Lean 尚未就绪。", "Lean на сервере ещё не готов.", "Lean trên máy chủ chưa sẵn sàng."]),
    ("NO_ATTACH", ["Could not open the file:", "无法打开文件：", "Не удалось открыть файл:", "Không mở được tệp:"]),
    ("BAD_ATTACH", ["This kind of file cannot be read:", "无法读取此类文件：", "Такой файл прочитать нельзя:", "Không đọc được loại tệp này:"]),
    ("BIG_ATTACH", ["The file is too large:", "文件过大：", "Файл слишком большой:", "Tệp quá lớn:"]),
    ("NO_PDF", ["Codex cannot read PDF. Attach pictures, or choose another way to ask AI.", "Codex 无法读取 PDF。请附加图片，或更换 AI 调用方式。", "Codex не читает PDF. Приложите картинки или выберите другой способ.", "Codex không đọc được PDF. Hãy gửi ảnh, hoặc chọn cách gọi AI khác."]),
    ("NO_PICK", ["The file chooser could not be opened.", "无法打开文件选择框。", "Не удалось открыть выбор файла.", "Không mở được hộp chọn tệp."]),
    ("NO_MIC", ["The microphone could not be opened.", "无法打开麦克风。", "Не удалось открыть микрофон.", "Không mở được micro."]),
    ("DEAD_MIC", ["The microphone is silent. Check that it is on and allowed for apps.", "麦克风没有声音。请检查是否开启并允许应用使用。", "Микрофон молчит. Проверьте, что он включён и разрешён.", "Micro không có tiếng. Xem micro có bật và được phép dùng không."]),
    ("NO_KEY", ["Add an API key in Settings first.", "请先在设置中添加 API 密钥。", "Сначала добавьте ключ API в настройках.", "Hãy thêm khoá API trong Cài đặt trước."]),
    ("NO_LEAN", ["Lean is not on this computer yet. Turn it on in Settings.", "此电脑尚无 Lean，请在设置中开启。", "Lean ещё не установлен. Включите его в настройках.", "Máy chưa có Lean. Hãy bật trong Cài đặt."]),
    ("NO_GIT", ["Git is needed to download Mathlib.", "下载 Mathlib 需要 Git。", "Для загрузки Mathlib нужен Git.", "Cần có Git để tải Mathlib."]),
    ("NO_CURL", ["curl is needed to go online.", "联网需要 curl。", "Для сети нужен curl.", "Cần có curl để vào mạng."]),
    ("STOPPED", ["Stopped.", "已停止。", "Остановлено.", "Đã dừng."]), ("TIMEOUT", ["It took too long.", "超时。", "Слишком долго.", "Quá giờ."]),
    ("REFUSED", ["The model declined to answer.", "模型拒绝回答。", "Модель отказалась отвечать.", "Mô hình từ chối trả lời."]), ("CUT", ["The answer was too long and got cut off.", "回答过长被截断。", "Ответ слишком длинный и обрезан.", "Câu trả lời quá dài nên bị cắt."]),
    ("NET", ["Connection problem.", "网络问题。", "Проблема с сетью.", "Lỗi kết nối."]), ("SHAPE", ["The model's answer could not be read.", "无法解析模型回答。", "Не удалось разобрать ответ модели.", "Không đọc được câu trả lời của mô hình."]),
    ("NO_THEOREM", ["There is no theorem in this code.", "代码中没有定理。", "В коде нет теоремы.", "Mã này không có định lý nào."]), ("NO_STATEMENT", ["No Lean statement that compiles was found.", "未能写出可编译的 Lean 陈述。", "Не удалось получить компилируемое утверждение.", "Chưa viết được phát biểu Lean biên dịch được."]),
    ("CRASH", ["Something broke inside the app.", "应用内部出错。", "Внутренняя ошибка.", "Có lỗi bên trong app."]), ("NO_LOCK", ["The key could not be stored safely.", "无法安全保存密钥。", "Не удалось сохранить ключ.", "Không cất được khoá an toàn."]),
    ("BAD_URL", ["This address is not valid.", "地址无效。", "Неверный адрес.", "Địa chỉ không hợp lệ."]), ("NO_HTTPS", ["This address has no https, so it is not safe.", "该地址不使用 https，不安全。", "Адрес без https небезопасен.", "Địa chỉ không có https nên không an toàn."]),
    ("NO_PACK", ["Lean has no build for this computer.", "Lean 没有适合此电脑的版本。", "Нет сборки Lean для этого компьютера.", "Lean không có bản cho máy này."]), ("PART", ["The download is incomplete. Turn it on again to continue.", "下载不完整，请重新开启以继续。", "Загрузка не завершена. Включите снова.", "Tải chưa đủ. Bật lại để tải tiếp."]),
    ("BAD_FILE", ["The downloaded file is damaged. Try again.", "下载的文件已损坏，请重试。", "Файл повреждён. Попробуйте снова.", "Tệp tải về bị hỏng. Hãy thử lại."]),
];
fn find(l: &[(&str, T)], s: &str) -> Option<&'static str> { l.iter().find(|x| x.0 == s).map(|x| t(x.1)) }
/// Tên ghế; phần sau dấu chấm giữa là bổ đề đang làm.
pub fn who(s: &str) -> String { let (a, b) = s.split_once(" · ").unwrap_or((s, "")); let a = find(&WHO, a).unwrap_or(a); if b.is_empty() { a.into() } else { format!("{a} · {b}") } }
pub fn kind(s: &str) -> &str { find(&KINDS, s).unwrap_or(s) }
/// Lỗi của phần xử lý là một mã, có thể kèm chi tiết sau dấu `|`.
pub fn error(s: &str) -> String { let (a, b) = s.split_once('|').unwrap_or((s, "")); match find(&ERRORS, a) { Some(e) if b.is_empty() => e.into(), Some(e) => format!("{e} {b}"), None => s.into() } }

static NOW: AtomicUsize = AtomicUsize::new(0);
static ASKS: AtomicUsize = AtomicUsize::new(0);
thread_local! { static HERE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) }; }
pub fn now() -> usize { HERE.get().unwrap_or_else(|| NOW.load(Relaxed)) }
/// Làm `f` bằng thứ tiếng `i` ở riêng luồng này; cửa sổ và các luồng khác giữ nguyên ngôn ngữ.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))] pub fn within<R>(i: usize, f: impl FnOnce() -> R) -> R { let was = HERE.replace(Some(i.min(3))); let r = f(); HERE.set(was); r }
pub fn set(i: usize) { NOW.store(i.min(3), Relaxed) }
/// Chữ mờ trong ô nhập đang trống; `ask` đổi nó theo việc của ô.
pub fn hint() -> &'static str { t([HINT, HINT_KEY, BASE, HINT_STEER][ASKS.load(Relaxed)]) }
pub fn ask(i: usize) { ASKS.store(i.min(3), Relaxed) }
pub fn t(s: T) -> &'static str { s[now()] }
pub fn with(s: T, v: &str) -> String { t(s).replace("{}", v) }
#[cfg(test)]
pub mod tests {
    /// Ngôn ngữ và chữ gợi ý là chung cho cả app, nên các bài thử đổi chúng phải lần lượt.
    pub fn hold() -> std::sync::MutexGuard<'static, ()> { static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); ONE.lock().unwrap_or_else(|e| e.into_inner()) }
    #[test] fn explains_errors() { let _one = hold(); super::set(0); assert!(super::error("NET|GitHub 500").ends_with("GitHub 500") && super::error("Responses: 401 x") == "Responses: 401 x" && super::who("Prover · h1") == "Prover · h1") }
}
