use crate::diag::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Int(i128),
    Float(f64),
    Str(Vec<Piece>),
    Ident(String),
    Op(&'static str),
    Eof,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text(String),
    /// Source range of an interpolated expression.
    Code(u32, u32),
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
    /// A newline sits between this token and the one before it.
    pub nl: bool,
}

const OPS: &[&str] = &[
    "..=", "<<=", ">>=", "==", "!=", "<=", ">=", "&&", "||", "->", "=>", "..", "+=", "-=", "*=", "/=", "%=", "<<", ">>",
    "(", ")", "{", "}", "[", "]", ",", ":", ";", ".", "+", "-", "*", "/", "%", "<", ">", "=", "!", "?", "&", "|", "^",
    "_",
];

pub fn lex(src: &str, file: u32, from: u32, to: u32) -> Res<Vec<Token>> {
    let b = src.as_bytes();
    let end = to as usize;
    let mut i = from as usize;
    let mut out = vec![];
    let mut nl = false;
    let sp = |lo: usize, hi: usize| Span { file, lo: lo as u32, hi: hi as u32 };
    while i < end {
        let c = b[i];
        if c == b'\n' {
            nl = true;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < end && b[i + 1] == b'/' {
            while i < end && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let lo = i;
        let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
        let tok = if c.is_ascii_digit() {
            number(b, &mut i, end).map_err(|m| diag("D001", sp(lo, i), m))?
        } else if c.is_ascii_alphabetic() || (c == b'_' && i + 1 < end && word(b[i + 1])) {
            while i < end && word(b[i]) {
                i += 1;
            }
            Tok::Ident(src[lo..i].to_string())
        } else if c == b'"' {
            Tok::Str(string(src, &mut i, end, 0).map_err(|(p, m)| diag("D002", sp(p, p + 1), m))?)
        } else if let Some(op) = OPS.iter().find(|o| src.as_bytes()[i..end].starts_with(o.as_bytes())) {
            i += op.len();
            Tok::Op(op)
        } else {
            let ch = src[i..].chars().next().unwrap();
            if ch == '#' {
                return err_hint("D001", sp(i, i + 1), "unexpected character `#`", "a comment starts with `//`");
            }
            return err("D001", sp(i, i + ch.len_utf8()), format!("unexpected character `{ch}`"));
        };
        out.push(Token { tok, span: sp(lo, i), nl });
        nl = false;
    }
    out.push(Token { tok: Tok::Eof, span: sp(end.saturating_sub(1).max(from as usize), end), nl: true });
    Ok(out)
}

fn number(b: &[u8], i: &mut usize, end: usize) -> Result<Tok, String> {
    let lo = *i;
    let clean = |s: &[u8]| String::from_utf8_lossy(s).replace('_', "");
    if b[lo] == b'0' && lo + 1 < end && matches!(b[lo + 1], b'x' | b'b') {
        let radix = if b[lo + 1] == b'x' { 16 } else { 2 };
        *i += 2;
        while *i < end && ((b[*i] as char).is_digit(radix) || b[*i] == b'_') {
            *i += 1;
        }
        return i128::from_str_radix(&clean(&b[lo + 2..*i]), radix).map(Tok::Int).map_err(|_| "bad number".into());
    }
    let digits = |i: &mut usize| {
        while *i < end && (b[*i].is_ascii_digit() || b[*i] == b'_') {
            *i += 1;
        }
    };
    digits(i);
    let mut float = false;
    if *i + 1 < end && b[*i] == b'.' && b[*i + 1].is_ascii_digit() {
        float = true;
        *i += 1;
        digits(i);
    }
    if *i < end && b[*i] == b'e' {
        let mut j = *i + 1;
        if j < end && matches!(b[j], b'+' | b'-') {
            j += 1;
        }
        if j < end && b[j].is_ascii_digit() {
            float = true;
            *i = j;
            digits(i);
        }
    }
    let text = clean(&b[lo..*i]);
    if float {
        match text.parse::<f64>() {
            Ok(v) if v.is_finite() => Ok(Tok::Float(v)),
            Ok(_) => Err("this number is too large".into()),
            Err(_) => Err("bad number".into()),
        }
    } else {
        text.parse().map(Tok::Int).map_err(|_| "this number is too large".into())
    }
}

/// How many texts can stand in the `{}` of each other.
const INNER: u32 = 32;

/// `deep` is how many texts this one stands in.
fn string(src: &str, i: &mut usize, end: usize, deep: u32) -> Result<Vec<Piece>, (usize, String)> {
    let b = src.as_bytes();
    let start = *i;
    *i += 1;
    let mut pieces = vec![];
    let mut text: Vec<u8> = vec![];
    let flush = |text: &mut Vec<u8>, pieces: &mut Vec<Piece>| {
        if !text.is_empty() {
            pieces.push(Piece::Text(String::from_utf8(std::mem::take(text)).unwrap()));
        }
    };
    loop {
        if *i >= end || b[*i] == b'\n' {
            return Err((start, "this string is never closed".into()));
        }
        match b[*i] {
            b'"' => {
                *i += 1;
                flush(&mut text, &mut pieces);
                return Ok(pieces);
            }
            b'\\' => {
                let e = b.get(*i + 1).copied().unwrap_or(0);
                text.push(match e {
                    b'n' => b'\n',
                    b't' => b'\t',
                    b'r' => b'\r',
                    b'0' => 0,
                    b'\\' | b'"' | b'{' | b'}' => e,
                    _ => return Err((*i, format!("unknown escape `\\{}`", e as char))),
                });
                *i += 2;
            }
            b'{' => {
                flush(&mut text, &mut pieces);
                let lo = *i + 1;
                let mut depth = 1;
                let mut j = lo;
                while j < end && b[j] != b'\n' {
                    match b[j] {
                        b'{' => depth += 1,
                        b'}' => depth -= 1,
                        b'"' => {
                            let mut k = j;
                            if deep == INNER {
                                return Err((j, "too many texts inside each other. Give one of them a name with `let`".into()));
                            }
                            string(src, &mut k, end, deep + 1)?;
                            j = k - 1;
                        }
                        _ => {}
                    }
                    if depth == 0 {
                        break;
                    }
                    j += 1;
                }
                if depth != 0 {
                    return Err((*i, "this `{` is never closed. Write `\\{` for a plain brace".into()));
                }
                pieces.push(Piece::Code(lo as u32, j as u32));
                *i = j + 1;
            }
            c => {
                text.push(c);
                *i += 1;
            }
        }
    }
}
