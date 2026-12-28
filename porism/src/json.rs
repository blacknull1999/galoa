//! Just enough JSON to read proofs, benchmark runs and what the engine says.

#[derive(Clone)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

const DEEPEST: usize = 64;

struct Reader<'a> {
    s: &'a [u8],
    at: usize,
}

/// The values of a text, one after another: a single value, or JSON lines.
pub fn parse_all(text: &str) -> Result<Vec<Json>, String> {
    let mut r = Reader { s: text.as_bytes(), at: 0 };
    let mut out = vec![];
    while r.peek().is_some() {
        out.push(r.value(0)?);
    }
    Ok(out)
}

pub fn parse(text: &str) -> Result<Json, String> {
    let mut all = parse_all(text)?;
    match all.len() {
        1 => Ok(all.remove(0)),
        n => Err(format!("expected one JSON value, found {n}")),
    }
}

impl Reader<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self.s.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
        self.s.get(self.at).copied()
    }

    fn error<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("not JSON: {what} at byte {}", self.at))
    }

    fn eat(&mut self, c: u8) -> bool {
        let there = self.peek() == Some(c);
        self.at += there as usize;
        there
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > DEEPEST {
            return self.error("too deep");
        }
        match self.peek() {
            Some(b'{') => {
                self.at += 1;
                let mut out = vec![];
                while !self.eat(b'}') {
                    if !out.is_empty() && !self.eat(b',') {
                        return self.error("expected , or }");
                    }
                    self.peek();
                    let key = self.text()?;
                    if !self.eat(b':') {
                        return self.error("expected :");
                    }
                    out.push((key, self.value(depth + 1)?));
                }
                Ok(Json::Object(out))
            }
            Some(b'[') => {
                self.at += 1;
                let mut out = vec![];
                while !self.eat(b']') {
                    if !out.is_empty() && !self.eat(b',') {
                        return self.error("expected , or ]");
                    }
                    out.push(self.value(depth + 1)?);
                }
                Ok(Json::List(out))
            }
            Some(b'"') => Ok(Json::Text(self.text()?)),
            Some(b't') => self.word("true", Json::Bool(true)),
            Some(b'f') => self.word("false", Json::Bool(false)),
            Some(b'n') => self.word("null", Json::Null),
            _ => self.number(),
        }
    }

    fn word(&mut self, word: &str, value: Json) -> Result<Json, String> {
        if !self.s[self.at..].starts_with(word.as_bytes()) {
            return self.error("unknown word");
        }
        self.at += word.len();
        Ok(value)
    }

    fn number(&mut self) -> Result<Json, String> {
        let rest = &self.s[self.at..];
        let part = |c: &u8| c.is_ascii_digit() || b"+-.eE".contains(c);
        let n = rest.iter().take_while(|c| part(c)).count();
        let value = std::str::from_utf8(&rest[..n]).ok().and_then(|t| t.parse().ok());
        match value {
            Some(x) => {
                self.at += n;
                Ok(Json::Number(x))
            }
            None => self.error("expected a value"),
        }
    }

    fn text(&mut self) -> Result<String, String> {
        if self.s.get(self.at) != Some(&b'"') {
            return self.error("expected a string");
        }
        self.at += 1;
        let mut out = vec![];
        loop {
            let Some(&c) = self.s.get(self.at) else {
                return self.error("unfinished string");
            };
            self.at += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let escaped = self.s.get(self.at).copied().unwrap_or(0);
                    self.at += 1;
                    let c = match escaped {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => self.unicode()?,
                        b'"' | b'\\' | b'/' => escaped as char,
                        _ => return self.error("unknown escape"),
                    };
                    out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                }
                _ => out.push(c),
            }
        }
        String::from_utf8(out).or_else(|_| self.error("text is not UTF-8"))
    }

    fn unicode(&mut self) -> Result<char, String> {
        let mut unit = || {
            let digits = self.s.get(self.at..self.at + 4)?;
            self.at += 4;
            u16::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
        };
        let Some(first) = unit() else {
            return self.error("bad \\u");
        };
        let mut units = vec![first];
        if (0xd800..0xdc00).contains(&first) && self.s[self.at..].starts_with(b"\\u") {
            self.at += 2;
            let digits = self.s.get(self.at..self.at + 4).unwrap_or(b"");
            self.at += digits.len();
            let second = std::str::from_utf8(digits).ok();
            units.extend(second.and_then(|d| u16::from_str_radix(d, 16).ok()));
        }
        Ok(char::decode_utf16(units).next().and_then(Result::ok).unwrap_or('\u{fffd}'))
    }
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Json::Text(s) => Some(s),
            _ => None,
        }
    }
    pub fn number(&self) -> Option<f64> {
        match self {
            Json::Number(x) => Some(*x),
            _ => None,
        }
    }
    pub fn int(&self) -> Option<i64> {
        self.number().filter(|x| x.fract() == 0.0 && x.abs() < 9e15).map(|x| x as i64)
    }
    pub fn list(&self) -> &[Json] {
        match self {
            Json::List(items) => items,
            _ => &[],
        }
    }
    pub fn items(&self) -> &[(String, Json)] {
        match self {
            Json::Object(items) => items,
            _ => &[],
        }
    }
    /// The strings of a list.
    pub fn strings(&self) -> Vec<String> {
        self.list().iter().filter_map(|x| x.str().map(String::from)).collect()
    }
}

/// A string with its quotes.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out + "\""
}
