#[derive(Clone, Debug, PartialEq)]
pub enum TokKind {
    Inc,
    RawC,
    CExpr,
    Str,
    IStr,
    NumInt(i64),
    NumFloat(f64),
    Id,
    Op,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Tok {
    pub kind: TokKind,
    pub text: String,
    pub line: usize,
}

#[derive(Debug)]
pub struct CpError {
    pub msg: String,
    pub line: Option<usize>,
    pub file: Option<String>,
}

impl CpError {
    pub fn new(msg: impl Into<String>, line: Option<usize>) -> Self {
        Self {
            msg: msg.into(),
            line,
            file: None,
        }
    }
}

pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('0') => out.push('\0'),
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some('$') => out.push('$'),
                Some('%') => out.push('%'),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn lex(src_raw: &str) -> Result<Vec<Tok>, CpError> {
    let src = src_raw.strip_prefix('\u{feff}').unwrap_or(src_raw);
    let b = src.as_bytes();
    let n = b.len();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut toks = Vec::new();

    while i < n {
        let c = b[i] as char;
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c == ' ' || c == '\t' || c == '\r' {
            i += 1;
        } else if src[i..].starts_with("//") {
            match src[i..].find('\n') {
                Some(j) => i += j,
                None => i = n,
            }
        } else if src[i..].starts_with("/*") {
            match src[i + 2..].find("*/") {
                Some(j) => {
                    line += src[i..i + 2 + j].matches('\n').count();
                    i = i + 2 + j + 2;
                }
                None => return Err(CpError::new("unterminated block comment", Some(line))),
            }
        } else if c == '#' {
            let j = src[i..].find('\n').map(|x| i + x).unwrap_or(n);
            let seg = src[i..j].trim();
            let rest = seg[1..].trim_start();
            if !rest.starts_with("include") {
                return Err(CpError::new("invalid preprocessor directive", Some(line)));
            }
            let after = rest["include".len()..].trim_start();
            let inc_name = if let Some(inner) = after.strip_prefix('<').and_then(|s| s.split('>').next()) {
                inner.trim().to_string()
            } else if let Some(inner) = after.strip_prefix('"').and_then(|s| s.split('"').next()) {
                inner.trim().to_string()
            } else {
                return Err(CpError::new("invalid preprocessor directive", Some(line)));
            };
            toks.push(Tok { kind: TokKind::Inc, text: inc_name, line });
            i = j;
        } else if src[i..].starts_with("@c") && (i + 2 == n || !(b[i + 2] as char).is_alphanumeric()) {
            let mut k = i + 2;
            while k < n && (b[k] == b' ' || b[k] == b'\t' || b[k] == b'\r' || b[k] == b'\n') {
                if b[k] == b'\n' {
                    line += 1;
                }
                k += 1;
            }
            if k >= n || b[k] != b'{' {
                return Err(CpError::new("expected { after @c", Some(line)));
            }
            let mut depth = 1usize;
            k += 1;
            let start = k;
            while k < n && depth > 0 {
                if b[k] == b'\n' {
                    line += 1;
                } else if b[k] == b'{' {
                    depth += 1;
                } else if b[k] == b'}' {
                    depth -= 1;
                }
                k += 1;
            }
            if depth != 0 {
                return Err(CpError::new("unterminated @c block", Some(line)));
            }
            toks.push(Tok { kind: TokKind::RawC, text: src[start..k - 1].to_string(), line });
            i = k;
        } else if src[i..].starts_with("%\"") {
            match src[i + 2..].find("\"%") {
                Some(j) => {
                    let raw = &src[i + 2..i + 2 + j];
                    toks.push(Tok { kind: TokKind::IStr, text: raw.to_string(), line });
                    line += raw.matches('\n').count();
                    i = i + 2 + j + 2;
                }
                None => return Err(CpError::new("unterminated interpolated string %\"...\"%", Some(line))),
            }
        } else if src[i..].starts_with("c\"") {
            let mut j = i + 2;
            while j < n && b[j] != b'"' {
                if b[j] == b'\\' && j + 1 < n {
                    j += 2;
                } else if b[j] == b'\n' {
                    return Err(CpError::new("unterminated c-string", Some(line)));
                } else {
                    j += 1;
                }
            }
            if j >= n {
                return Err(CpError::new("unterminated c-string", Some(line)));
            }
            toks.push(Tok { kind: TokKind::CExpr, text: unescape(&src[i + 2..j]), line });
            i = j + 1;
        } else if c == '"' {
            let mut j = i + 1;
            while j < n && b[j] != b'"' {
                if b[j] == b'\\' && j + 1 < n {
                    j += 2;
                } else if b[j] == b'\n' {
                    return Err(CpError::new("unterminated string literal", Some(line)));
                } else {
                    j += 1;
                }
            }
            if j >= n {
                return Err(CpError::new("unterminated string literal", Some(line)));
            }
            toks.push(Tok { kind: TokKind::Str, text: unescape(&src[i + 1..j]), line });
            i = j + 1;
        } else if c.is_ascii_digit() {
            let start = i;
            if src[i..].starts_with("0x") || src[i..].starts_with("0X") {
                i += 2;
                while i < n && (b[i] as char).is_ascii_hexdigit() {
                    i += 1;
                }
                let val = i64::from_str_radix(&src[start + 2..i], 16)
                    .map_err(|_| CpError::new("invalid hex literal", Some(line)))?;
                toks.push(Tok { kind: TokKind::NumInt(val), text: src[start..i].to_string(), line });
            } else {
                while i < n && (b[i] as char).is_ascii_digit() {
                    i += 1;
                }
                if i + 1 < n && b[i] == b'.' && (b[i + 1] as char).is_ascii_digit() {
                    i += 1;
                    while i < n && (b[i] as char).is_ascii_digit() {
                        i += 1;
                    }
                    let val: f64 = src[start..i].parse()
                        .map_err(|_| CpError::new("invalid float literal", Some(line)))?;
                    toks.push(Tok { kind: TokKind::NumFloat(val), text: src[start..i].to_string(), line });
                } else {
                    let val: i64 = src[start..i].parse()
                        .map_err(|_| CpError::new("invalid integer literal", Some(line)))?;
                    toks.push(Tok { kind: TokKind::NumInt(val), text: src[start..i].to_string(), line });
                }
            }
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < n && ((b[i] as char).is_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            toks.push(Tok { kind: TokKind::Id, text: src[start..i].to_string(), line });
        } else {
            let three = if i + 3 <= n { &src[i..i + 3] } else { "" };
            let two = if i + 2 <= n { &src[i..i + 2] } else { "" };
            if three == "<<=" || three == ">>=" {
                toks.push(Tok { kind: TokKind::Op, text: three.to_string(), line });
                i += 3;
            } else if matches!(
                two,
                "->" | "==" | "!=" | "<=" | ">=" | "&&" | "||" | "<<" | ">>" | "++" | "--" | "+=" | "-=" | "*=" | "/=" | "%=" | "^=" | "&=" | "|="
            ) {
                toks.push(Tok { kind: TokKind::Op, text: two.to_string(), line });
                i += 2;
            } else if "+-*/%=<>!&|^~?:;,.(){}[]@".contains(c) {
                toks.push(Tok { kind: TokKind::Op, text: c.to_string(), line });
                i += 1;
            } else {
                return Err(CpError::new(format!("unexpected character '{}'", c), Some(line)));
            }
        }
    }

    toks.push(Tok { kind: TokKind::Eof, text: String::new(), line });
    Ok(toks)
}
