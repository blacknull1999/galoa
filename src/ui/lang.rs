use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
pub type T = [&'static str; 4];
pub const CODES: T = ["en", "zh", "ru", "vi"];
pub const NAMES: T = ["English", "中文", "Русский", "Tiếng Việt"];

pub const SETTINGS: T = ["Settings", "设置", "Настройки", "Cài đặt"];
pub const DARK: T = ["Dark mode", "深色模式", "Тёмная тема", "Giao diện tối"];
pub const LANGUAGE: T = ["Language", "语言", "Язык", "Ngôn ngữ"];
pub const POLISH: T = ["AI shortens long proofs", "AI 精简长证明", "ИИ сокращает длинные доказательства", "AI rút gọn chứng minh dài"];
pub const ONLINE: T = ["AI searches the internet", "AI 上网搜索", "ИИ ищет в интернете", "AI tìm trên internet"];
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
pub const TRANSLATE: T = ["Translate", "翻译", "Перевести", "Dịch"];
pub const TRANSLATING: T = ["Translating…", "正在翻译…", "Перевожу…", "Đang dịch…"];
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
pub const STEPS: T = ["Verified steps", "已核验的步骤", "Проверенные шаги", "Các bước đã kiểm"];
pub const GIVEN: T = ["Given", "已知", "Дано", "Đề cho"];
pub const EXTRA: T = ["Auxiliary points", "辅助点", "Вспомогательные точки", "Điểm phụ"];
pub const TO_PROVE: T = ["To prove", "求证", "Доказать", "Cần chứng minh"];
const ON_CIRCLE: T = [" on a circle", " 共圆", " на одной окружности", " cùng thuộc một đường tròn"];
const ON_LINE: T = [" on a line", " 共线", " на одной прямой", " thẳng hàng"];
const PLACES: [(&str, T); 6] = [
    (" in this order", [" in this order", " 依次排列", " в этом порядке", " theo thứ tự này"]),
    (" on the same side of ", [" on the same side of ", " 在同侧：", " по одну сторону от ", " cùng phía đối với "]),
    (" on opposite sides of ", [" on opposite sides of ", " 在异侧：", " по разные стороны от ", " khác phía đối với "]),
    (" inside ", [" inside ", " 在内部：", " внутри ", " nằm trong "]),
    (" outside ", [" outside ", " 在外部：", " вне ", " nằm ngoài "]),
    (" convex", [" convex", " 为凸多边形", " — выпуклый", " lồi"]),
];
pub const GEO_YES: T = ["The geometry prover solved this problem, and an independent checker verified all {} facts and deductions.", "几何求解器解出了此题，独立检查器核验了全部 {} 条已知与推理。", "Задачу решил решатель геометрии; независимая проверка подтвердила все факты и выводы: {}.", "Bộ giải hình đã giải bài này; bộ kiểm độc lập đã soát đủ {} dữ kiện và suy luận."];
pub const GEO_AI: T = ["The translation of the problem and the prose are by AI ({}): compare “Given” with your problem.", "题目转写与文字由 AI（{}）完成：请将“已知”与原题对照。", "Перевод условия и текст сделал ИИ ({}): сверьте «Дано» с условием.", "Phần dịch đề và lời văn do AI viết ({}): hãy so mục “Đề cho” với đề của bạn."];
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
pub const DENIED: T = ["The formal statement is false; Lean has proved its negation. {}", "形式化命题为假，Lean 已证明其否定。{}", "Формальное утверждение ложно; Lean доказал его отрицание. {}", "Phát biểu này sai; Lean đã chứng minh phủ định của nó. {}"];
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

const WHO: [(&str, T); 11] = [("Lead", ["Lead", "负责人", "Руководитель", "Trưởng nhóm"]), ("Geometry", ["Geometry prover", "几何求解器", "Решатель геометрии", "Bộ giải hình"]), ("Reader", ["Reader", "读取", "Чтец", "Đọc tệp"]), ("Statement", ["Statement", "陈述", "Формулировка", "Phát biểu"]), ("Planner", ["Solver", "求解", "Решатель", "Người giải"]), ("Prover", ["Prover", "证明", "Доказывающий", "Chứng minh bổ đề"]), ("Splitter", ["Splitter", "拆分", "Разбиение", "Chia nhỏ"]), ("Grader", ["Reviewer", "核对", "Проверяющий", "Người đối chiếu đề"]), ("Shortener", ["Shortener", "精简", "Редактор", "Rút gọn"]), ("Writer", ["Writer", "转述", "Автор", "Người viết"]), ("Lean", ["Lean", "Lean", "Lean", "Lean"])];
const KINDS: [(&str, T); 13] = [("draw", ["checked the figure", "检查图形", "проверил чертёж", "vẽ thử hình"]), ("say", ["thinks", "思考", "думает", "nghĩ"]), ("lean", ["Lean answers", "Lean 回复", "ответ Lean", "Lean trả lời"]), ("search", ["searches", "搜索", "ищет", "tìm"]), ("read", ["reads", "阅读", "читает", "đọc"]), ("pass", ["accepted", "通过", "принято", "được nhận"]), ("steer", ["message", "留言", "сообщение", "lời dặn"]), ("shrink", ["summarised", "已总结", "сводка", "tóm tắt"]), ("wrong", ["says it is false", "认为为假", "считает ложным", "cho là sai"]), ("grade", ["remarks", "意见", "замечания", "nhận xét"]), ("tidy", ["result", "结果", "итог", "kết quả"]), ("write", ["wrote", "撰写", "написал", "đã viết"]), ("marks", ["marks", "评分", "оценка", "chấm"])];
const ERRORS: [(&str, T); 44] = [
    ("DOUBT", ["An AI claims that the statement is false, but Lean could not confirm it. This is not counted; the problem is just not solved yet.", "AI 声称该命题为假，但 Lean 未能证实。此说法不予采信，该题只是尚未解出。", "ИИ утверждает, что условие ложно, но Lean этого не подтвердил. Это не засчитано: задача просто ещё не решена.", "AI nói đề sai nhưng Lean không xác nhận được, nên không tính; bài chỉ là chưa giải ra."]),
    ("REUSED", ["This problem was solved before, so the earlier result is used:", "此题已解过，直接使用之前的结果：", "Эта задача уже решена, взят прежний результат:", "Bài này đã giải rồi, dùng lại kết quả cũ:"]),
    ("STALLED", ["The same failure keeps coming back, so this attempt stops here to save tokens.", "同样的失败反复出现，为节省 token，停止此次尝试。", "Одна и та же ошибка повторяется, попытка остановлена, чтобы не тратить токены.", "Cùng một lỗi cứ lặp lại, nên dừng lần thử này để đỡ tốn token."]),
    ("LATE", ["Time ran out. The unfinished work is kept and the agent continues from it.", "时间已到。未完成的内容已保留，智能体将从中继续。", "Время вышло. Черновик сохранён, агент продолжит с него.", "Hết giờ. Phần đang làm dở được giữ lại và agent làm tiếp từ đó."]),
    ("VERCEL", ["The fixed Vercel link could not be updated, so a temporary link is used:", "无法更新 Vercel 固定链接，改用临时链接：", "Не удалось обновить постоянную ссылку Vercel, используется временная:", "Không cập nhật được liên kết cố định trên Vercel, nên dùng liên kết tạm:"]),
    ("NO_POINTS", ["The geometry prover found no proof by itself, so the AI suggests auxiliary points:", "几何求解器自行未找到证明，由 AI 提示辅助点：", "Решатель геометрии сам не нашёл доказательства, ИИ подсказывает вспомогательные точки:", "Bộ giải hình tự tìm chưa ra, nhờ AI gợi ý điểm phụ:"]),
    ("NO_PROOF", ["The geometry prover found no proof, so the problem goes on to Lean:", "几何求解器未找到证明，转由 Lean 处理：", "Решатель геометрии не нашёл доказательства, задачу берёт Lean:", "Bộ giải hình chưa tìm ra chứng minh, bài chuyển sang Lean:"]),
    ("OPEN", ["Some lemmas are still unproven. Continue to try again, or give a hint in the chat.", "仍有引理未证明。可继续重试，或在对话中给出提示。", "Некоторые леммы ещё не доказаны. Продолжите или дайте подсказку в чате.", "Còn bổ đề chưa chứng minh được. Bấm chạy tiếp để thử lại, hoặc gợi ý trong chat."]),
    ("NO_SPEAKER", ["The speaker could not be opened.", "无法打开扬声器。", "Не удалось открыть динамик.", "Không mở được loa."]),
    ("NO_SAVE", ["The file could not be saved there.", "无法保存到该位置。", "Не удалось сохранить файл.", "Không lưu được tệp vào chỗ đó."]),
    ("NO_TOOL", ["Not found on this computer:", "此电脑上未找到：", "Не найдено на этом компьютере:", "Máy chưa cài:"]),
    ("NO_TUNNEL", ["cloudflared is not installed, so the link works on this computer only. Install it, then turn the website on again: winget install Cloudflare.cloudflared", "未安装 cloudflared，链接只能在本机使用。安装后重新打开网站：winget install Cloudflare.cloudflared", "cloudflared не установлен, ссылка работает только на этом компьютере. Установите его и включите сайт снова: winget install Cloudflare.cloudflared", "Máy chưa có cloudflared nên liên kết chỉ mở được trên máy này. Cài rồi bật lại trang web: winget install Cloudflare.cloudflared"]),
    ("BLOCKED", ["The network or a VPN is blocking cloudflared (port 7844), so there is no link yet. The app keeps trying; try another VPN server or another network.", "网络或 VPN 阻止了 cloudflared（端口 7844），暂时没有链接。应用会继续尝试；请更换 VPN 服务器或网络。", "Сеть или VPN блокирует cloudflared (порт 7844), ссылки пока нет. Приложение продолжает попытки; смените сервер VPN или сеть.", "Mạng hoặc VPN đang chặn cloudflared (cổng 7844) nên chưa có liên kết. App vẫn đang thử lại; hãy đổi máy chủ VPN hoặc đổi mạng."]),
    ("TUNNEL", ["The public link could not be opened:", "无法打开公开链接：", "Не удалось открыть публичную ссылку:", "Không mở được liên kết ra ngoài:"]),
    ("SLOW", ["Too many messages at once. Wait a few seconds.", "消息过于频繁，请稍等几秒。", "Слишком много сообщений. Подождите несколько секунд.", "Gửi dồn dập quá. Chờ vài giây rồi gửi lại."]),
    ("LONG", ["The text is too long.", "文字过长。", "Текст слишком длинный.", "Nội dung dài quá."]),
    ("NO_ATTACH", ["Could not open the file:", "无法打开文件：", "Не удалось открыть файл:", "Không mở được tệp:"]),
    ("BAD_ATTACH", ["This kind of file cannot be read:", "无法读取此类文件：", "Такой файл прочитать нельзя:", "Không đọc được loại tệp này:"]),
    ("BIG_ATTACH", ["The file is too large:", "文件过大：", "Файл слишком большой:", "Tệp quá lớn:"]),
    ("NO_PDF", ["Codex cannot read PDF. Attach pictures, or choose another way to ask AI.", "Codex 无法读取 PDF。请附加图片，或更换 AI 调用方式。", "Codex не читает PDF. Приложите картинки или выберите другой способ.", "Codex không đọc được PDF. Hãy gửi ảnh, hoặc chọn cách gọi AI khác."]),
    ("NO_PICK", ["The file chooser could not be opened.", "无法打开文件选择框。", "Не удалось открыть выбор файла.", "Không mở được hộp chọn tệp."]),
    ("NO_MIC", ["The microphone could not be opened.", "无法打开麦克风。", "Не удалось открыть микрофон.", "Không mở được micro."]),
    ("DEAD_MIC", ["The microphone is silent. Check that it is on and allowed for apps.", "麦克风没有声音。请检查是否开启并允许应用使用。", "Микрофон молчит. Проверьте, что он включён и разрешён.", "Micro không có tiếng. Xem micro có bật và được phép dùng không."]),
    ("NO_WEB", ["Internet search needs Claude Code or Codex; going on without it.", "联网搜索需要 Claude Code 或 Codex，现不搜索继续。", "Для поиска в интернете нужен Claude Code или Codex; продолжаем без него.", "Tìm trên internet cần Claude Code hoặc Codex; tiếp tục mà không tìm."]),
    ("ELSEWHERE", ["This problem is running in another window of the app.", "此题正在应用的另一个窗口中运行。", "Эта задача выполняется в другом окне приложения.", "Bài này đang chạy ở một cửa sổ khác của app."]),
    ("NO_KEY", ["Add an API key in Settings first.", "请先在设置中添加 API 密钥。", "Сначала добавьте ключ API в настройках.", "Hãy thêm khoá API trong Cài đặt trước."]),
    ("NO_LEAN", ["This problem needs Lean, which is not installed yet. Turn it on in Settings, then continue.", "此题需要 Lean，但尚未安装。请在设置中开启，然后继续。", "Для этой задачи нужен Lean, он ещё не установлен. Включите его в настройках и продолжите.", "Bài này cần Lean mà máy chưa có. Hãy bật trong Cài đặt rồi bấm làm tiếp."]),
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
const RULES: [(&str, T); 32] = [
    ("made", ["by construction", "由作图", "по построению", "cách dựng điểm phụ"]),
    ("given", ["given", "已知", "дано", "đề cho"]),
    ("goal", ["proved", "得证", "доказано", "điều phải chứng minh"]),
    ("line", ["parallels through one point", "过一点的平行线", "параллели через одну точку", "hai đường song song qua một điểm"]),
    ("circle", ["inscribed angles", "圆周角定理", "вписанные углы", "góc nội tiếp"]),
    ("isosceles", ["isosceles triangle", "等腰三角形", "равнобедренный треугольник", "tam giác cân"]),
    ("base-angles", ["equal base angles, equal sides", "等角对等边", "равные углы — равные стороны", "hai góc bằng nhau nên tam giác cân"]),
    ("centre", ["angle at the centre", "圆心角定理", "центральный угол", "góc ở tâm"]),
    ("on-circle", ["angle at the centre, converse", "圆心角定理的逆定理", "центральный угол, обратная", "góc ở tâm, chiều đảo"]),
    ("perpendicular-bisector", ["perpendicular bisector", "垂直平分线", "серединный перпендикуляр", "đường trung trực"]),
    ("median", ["midpoint of the hypotenuse", "斜边中点", "середина гипотенузы", "trung điểm cạnh huyền"]),
    ("AA", ["similar triangles, two angles", "相似三角形（两角）", "подобие по двум углам", "tam giác đồng dạng góc–góc"]),
    ("SAS", ["similar triangles, two sides and the angle", "相似三角形（两边夹角）", "подобие по двум сторонам и углу", "tam giác đồng dạng cạnh–góc–cạnh"]),
    ("SSS", ["similar triangles, three sides", "相似三角形（三边）", "подобие по трём сторонам", "tam giác đồng dạng cạnh–cạnh–cạnh"]),
    ("bisector", ["angle bisector theorem", "角平分线定理", "теорема о биссектрисе", "tính chất đường phân giác"]),
    ("bisector-converse", ["angle bisector theorem, converse", "角平分线定理的逆定理", "теорема о биссектрисе, обратная", "đường phân giác, chiều đảo"]),
    ("split", ["ratios on a line", "直线上的线段比", "отношения на прямой", "tỉ số đoạn thẳng trên một đường"]),
    ("thales", ["Thales' theorem", "平行线分线段成比例", "теорема Фалеса", "định lý Thales"]),
    ("thales-converse", ["Thales' theorem, converse", "平行线分线段成比例的逆定理", "теорема Фалеса, обратная", "định lý Thales đảo"]),
    ("between", ["a point between two others", "点在两点之间", "точка между двумя другими", "điểm nằm giữa hai điểm"]),
    ("straight", ["equality in the triangle inequality", "三角不等式取等", "равенство в неравенстве треугольника", "dấu bằng của bất đẳng thức tam giác"]),
    ("scale", ["a rational ratio", "有理比", "рациональное отношение", "tỉ số hữu tỉ"]),
    ("pythagoras", ["Pythagoras' theorem", "勾股定理", "теорема Пифагора", "định lý Pythagoras"]),
    ("pythagoras-converse", ["Pythagoras' theorem, converse", "勾股定理的逆定理", "теорема Пифагора, обратная", "định lý Pythagoras đảo"]),
    ("stewart", ["Stewart's theorem", "斯图尔特定理", "теорема Стюарта", "định lý Stewart"]),
    ("stewart-converse", ["Stewart's theorem, converse", "斯图尔特定理的逆定理", "теорема Стюарта, обратная", "định lý Stewart đảo"]),
    ("power", ["power of a point", "圆幂定理", "степень точки", "phương tích của điểm"]),
    ("power-converse", ["power of a point, converse", "圆幂定理的逆定理", "степень точки, обратная", "phương tích, chiều đảo"]),
    ("sines", ["law of sines around a cycle", "正弦定理（沿环）", "теорема синусов по циклу", "định lý sin theo vòng"]),
    ("arcsine", ["equal sines, equal angles", "正弦相等则角相等", "равные синусы — равные углы", "sin bằng nhau nên góc bằng nhau"]),
    ("same-point", ["two curves cross once here", "两曲线在此仅交一次", "линии пересекаются здесь один раз", "hai đường chỉ cắt nhau tại đây"]),
    ("ceva", ["trigonometric Ceva", "角元塞瓦定理", "теорема Чевы в синусах", "định lý Ceva dạng sin"]),
];
pub fn rule(s: &str) -> &str { find(&RULES, s).unwrap_or(s) }
pub fn claim(s: &str) -> String { let s = s.replace(" on a line", t(ON_LINE)).replace(" on a circle", t(ON_CIRCLE)).replace(" and ", "; "); PLACES.iter().fold(s, |s, x| s.replace(x.0, t(x.1))) }
fn find(l: &[(&str, T)], s: &str) -> Option<&'static str> { l.iter().find(|x| x.0 == s).map(|x| t(x.1)) }
pub fn who(s: &str) -> String { let (a, b) = s.split_once(" · ").unwrap_or((s, "")); let a = find(&WHO, a).unwrap_or(a); if b.is_empty() { a.into() } else { format!("{a} · {b}") } }
pub fn kind(s: &str) -> &str { find(&KINDS, s).unwrap_or(s) }
pub fn error(s: &str) -> String { let (a, b) = s.split_once('|').unwrap_or((s, "")); match find(&ERRORS, a) { Some(e) if b.is_empty() => e.into(), Some(e) => format!("{e} {b}"), None => s.into() } }

static NOW: AtomicUsize = AtomicUsize::new(0);
static ASKS: AtomicUsize = AtomicUsize::new(0);
thread_local! { static HERE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) }; }
pub fn home() -> usize { NOW.load(Relaxed) }
pub fn now() -> usize { HERE.get().unwrap_or_else(|| NOW.load(Relaxed)) }
#[cfg_attr(target_arch = "wasm32", allow(dead_code))] pub fn within<R>(i: usize, f: impl FnOnce() -> R) -> R { let was = HERE.replace(Some(i.min(3))); let r = f(); HERE.set(was); r }
pub fn set(i: usize) { NOW.store(i.min(3), Relaxed) }
pub fn hint() -> &'static str { t([HINT, HINT_KEY, BASE, HINT_STEER][ASKS.load(Relaxed)]) }
pub fn ask(i: usize) { ASKS.store(i.min(3), Relaxed) }
pub fn t(s: T) -> &'static str { s[now()] }
pub fn with(s: T, v: &str) -> String { t(s).replace("{}", v) }
#[cfg(test)]
pub mod tests {
    pub fn hold() -> std::sync::MutexGuard<'static, ()> { static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); ONE.lock().unwrap_or_else(|e| e.into_inner()) }
    #[test] fn explains_errors() { let _one = hold(); super::set(0); assert!(super::error("NET|GitHub 500").ends_with("GitHub 500") && super::error("Responses: 401 x") == "Responses: 401 x" && super::who("Prover · h1") == "Prover · h1") }
}
