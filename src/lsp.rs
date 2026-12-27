//! `dyno lsp` answers an editor over stdin and stdout, in the Language Server
//! Protocol: what is wrong in a file as it is typed, what type the thing under
//! the cursor has, where a name is declared, and the file in the standard layout.
use crate::ast::Program;
use crate::check::{Checker, Seen};
use crate::diag::*;
use crate::fmt;
use crate::parser;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

// ---- JSON ----

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    List(Vec<J>),
    Map(Vec<(String, J)>),
}

static NULL: J = J::Null;

impl J {
    pub(crate) fn get(&self, key: &str) -> &J {
        match self {
            J::Map(m) => m.iter().find(|x| x.0 == key).map_or(&NULL, |x| &x.1),
            _ => &NULL,
        }
    }

    pub(crate) fn str(&self) -> Option<&str> {
        match self {
            J::Str(s) => Some(s),
            _ => None,
        }
    }

    fn num(&self) -> Option<f64> {
        match self {
            J::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub(crate) fn write(&self, o: &mut String) {
        match self {
            J::Null => o.push_str("null"),
            J::Bool(b) => o.push_str(if *b { "true" } else { "false" }),
            J::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => o.push_str(&(*n as i64).to_string()),
            J::Num(n) if n.is_finite() => o.push_str(&n.to_string()),
            J::Num(_) => o.push_str("null"),
            J::Str(s) => o.push_str(&quote(s)),
            J::List(v) => {
                o.push('[');
                for (i, x) in v.iter().enumerate() {
                    if i > 0 {
                        o.push(',');
                    }
                    x.write(o);
                }
                o.push(']');
            }
            J::Map(m) => {
                o.push('{');
                for (i, (k, x)) in m.iter().enumerate() {
                    if i > 0 {
                        o.push(',');
                    }
                    o.push_str(&quote(k));
                    o.push(':');
                    x.write(o);
                }
                o.push('}');
            }
        }
    }
}

pub(crate) fn map<const N: usize>(pairs: [(&str, J); N]) -> J {
    J::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub(crate) fn text(s: &str) -> J {
    J::Str(s.to_string())
}

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.p < self.b.len() && matches!(self.b[self.p], b' ' | b'\t' | b'\n' | b'\r') {
            self.p += 1;
        }
    }

    fn word(&mut self, w: &str, v: J) -> Option<J> {
        self.b[self.p..].starts_with(w.as_bytes()).then(|| {
            self.p += w.len();
            v
        })
    }

    fn value(&mut self, depth: u32) -> Option<J> {
        self.space();
        // a message nested this deeply is not from an editor
        if depth > 200 {
            return None;
        }
        match *self.b.get(self.p)? {
            b'n' => self.word("null", J::Null),
            b't' => self.word("true", J::Bool(true)),
            b'f' => self.word("false", J::Bool(false)),
            b'"' => self.string().map(J::Str),
            b'[' => {
                self.p += 1;
                let mut v = vec![];
                loop {
                    self.space();
                    if self.b.get(self.p) == Some(&b']') {
                        self.p += 1;
                        return Some(J::List(v));
                    }
                    if !v.is_empty() {
                        if self.b.get(self.p) != Some(&b',') {
                            return None;
                        }
                        self.p += 1;
                    }
                    v.push(self.value(depth + 1)?);
                }
            }
            b'{' => {
                self.p += 1;
                let mut m = vec![];
                loop {
                    self.space();
                    if self.b.get(self.p) == Some(&b'}') {
                        self.p += 1;
                        return Some(J::Map(m));
                    }
                    if !m.is_empty() {
                        if self.b.get(self.p) != Some(&b',') {
                            return None;
                        }
                        self.p += 1;
                        self.space();
                    }
                    let k = self.string()?;
                    self.space();
                    if self.b.get(self.p) != Some(&b':') {
                        return None;
                    }
                    self.p += 1;
                    m.push((k, self.value(depth + 1)?));
                }
            }
            _ => {
                let lo = self.p;
                while self.p < self.b.len() && matches!(self.b[self.p], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') {
                    self.p += 1;
                }
                std::str::from_utf8(&self.b[lo..self.p]).ok()?.parse().ok().map(J::Num)
            }
        }
    }

    fn hex(&mut self) -> Option<u32> {
        let h = std::str::from_utf8(self.b.get(self.p..self.p + 4)?).ok()?;
        self.p += 4;
        u32::from_str_radix(h, 16).ok()
    }

    fn string(&mut self) -> Option<String> {
        if self.b.get(self.p) != Some(&b'"') {
            return None;
        }
        self.p += 1;
        let mut out: Vec<u8> = vec![];
        loop {
            let c = *self.b.get(self.p)?;
            self.p += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.b.get(self.p)?;
                    self.p += 1;
                    let c = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let mut u = self.hex()?;
                            // a character outside the first 65536 comes as two halves
                            if (0xd800..0xdc00).contains(&u) && self.b[self.p..].starts_with(b"\\u") {
                                self.p += 2;
                                let low = self.hex()?;
                                u = 0x10000 + ((u - 0xd800) << 10) + (low.wrapping_sub(0xdc00) & 0x3ff);
                            }
                            char::from_u32(u).unwrap_or('\u{fffd}')
                        }
                        b'"' | b'\\' | b'/' => e as char,
                        _ => return None,
                    };
                    out.extend(c.to_string().as_bytes());
                }
                c => out.push(c),
            }
        }
    }
}

pub(crate) fn parse(b: &[u8]) -> Option<J> {
    let mut r = Reader { b, p: 0 };
    let v = r.value(0)?;
    r.space();
    (r.p == b.len()).then_some(v)
}

// ---- the messages ----

/// The next message, or `None` when the editor is gone. A header that makes no
/// sense is passed over.
fn read(input: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut length: Option<usize> = None;
    loop {
        let mut line = vec![];
        if input.read_until(b'\n', &mut line).ok()? == 0 {
            return None;
        }
        let line = String::from_utf8_lossy(&line);
        let line = line.trim();
        if line.is_empty() {
            if let Some(n) = length.take() {
                let mut body = vec![0; n];
                input.read_exact(&mut body).ok()?;
                return Some(body);
            }
        } else if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().ok().filter(|n| *n <= 256 << 20);
            }
        }
    }
}

fn send(out: &mut impl Write, message: &J) {
    let mut s = String::new();
    message.write(&mut s);
    // an editor that has closed the pipe is gone, and the next read ends the server
    let _ = write!(out, "Content-Length: {}\r\n\r\n{s}", s.len());
    let _ = out.flush();
}

// ---- places ----

/// A place in a text the way an editor counts it: lines from 0, and inside the
/// line UTF-16 units. The compiler counts bytes from the start of the file.
fn place(text: &str, at: usize) -> (usize, usize) {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let before = &text[..at];
    let start = before.rfind('\n').map_or(0, |p| p + 1);
    (before.bytes().filter(|b| *b == b'\n').count(), before[start..].encode_utf16().count())
}

fn offset(text: &str, line: usize, character: usize) -> usize {
    let mut start = 0;
    for _ in 0..line {
        match text[start..].find('\n') {
            Some(p) => start += p + 1,
            None => return text.len(),
        }
    }
    let mut units = 0;
    for (i, c) in text[start..].char_indices() {
        if c == '\n' || units >= character {
            return start + i;
        }
        units += c.len_utf16();
    }
    text.len()
}

fn position(text: &str, at: usize) -> J {
    let (line, character) = place(text, at);
    map([("line", J::Num(line as f64)), ("character", J::Num(character as f64))])
}

fn range(text: &str, lo: usize, hi: usize) -> J {
    map([("start", position(text, lo)), ("end", position(text, hi))])
}

fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let b = rest.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        match hex {
            Some(c) => {
                out.push(c);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    let mut s = String::from_utf8(out).ok()?;
    // `/C:/robot/arm.dy` on Windows
    if cfg!(windows) && s.starts_with('/') && s.as_bytes().get(2) == Some(&b':') {
        s.remove(0);
    }
    Some(PathBuf::from(s))
}

fn uri_of(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let mut o = String::from(if s.starts_with('/') { "file://" } else { "file:///" });
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') || (b == b':' && cfg!(windows)) {
            o.push(b as char);
        } else {
            o += &format!("%{b:02X}");
        }
    }
    o
}

/// One name for a file, whichever way it was reached.
fn key(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

// ---- looking at a file ----

enum Kind {
    Fn,
    /// a struct, an enum or a machine: what it is made of comes in braces
    Braces,
    /// a constant, a range type or a frame
    Line,
}

/// What was found in a file and the files it uses.
#[derive(Default)]
struct Found {
    src: Sources,
    errors: Vec<Diag>,
    /// the file could not be read, or dyno itself broke on it
    failed: Option<String>,
    seen: Seen,
    /// what is declared at the top of the files: its name, where the name is, what it is
    tops: Vec<(String, Span, Kind)>,
    /// fields, variants and actions: what they belong to, their name, where it is
    parts: Vec<(String, String, Span)>,
    /// each constant's type
    consts: HashMap<String, String>,
}

enum Bad {
    Read(String),
    Wrong(Box<Diag>),
}

/// The same as `load` in main.rs, with the text that the editor has in place of
/// the file where there is one.
fn load(path: &Path, open: &HashMap<PathBuf, String>, src: &mut Sources, units: &mut parser::Units, out: &mut Program, seen: &mut HashSet<PathBuf>) -> Result<(), Bad> {
    let k = key(path);
    if seen.contains(&k) {
        return Ok(());
    }
    let text = match open.get(&k) {
        Some(t) => t.clone(),
        None => std::fs::read_to_string(path).map_err(|e| Bad::Read(format!("can't read {}: {e}", path.display())))?,
    };
    if text.len() > u32::MAX as usize / 2 {
        return Err(Bad::Read(format!("{} is too large", path.display())));
    }
    seen.insert(k);
    let id = src.files.len() as u32;
    src.files.push((path.display().to_string(), text.clone()));
    // imports come first, so that their units are known here
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if let Some(n) = line.strip_prefix("use ") {
            let n = n.split("//").next().unwrap().trim();
            if !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                // a file that isn't there is a mistake in this line
                load(&path.with_file_name(format!("{n}.dy")), open, src, units, out, seen).map_err(|e| match e {
                    Bad::Read(m) => Bad::Wrong(diag("", Span { file: id, lo: at as u32, hi: (at + line.trim_end().len()) as u32 }, m)),
                    wrong => wrong,
                })?;
            }
        }
        at += line.len();
    }
    parser::Parser::new(&text, id, units).and_then(|mut p| p.program(out)).map_err(Bad::Wrong)
}

fn look(root: &Path, open: &HashMap<PathBuf, String>) -> Found {
    let mut f = Found::default();
    let mut program = Program::default();
    let read = load(root, open, &mut f.src, &mut parser::Units::default(), &mut program, &mut HashSet::new());
    match read.and_then(|()| crate::family::expand(&mut program).map_err(Bad::Wrong)) {
        Err(Bad::Read(m)) => f.failed = Some(m),
        Err(Bad::Wrong(d)) => f.errors.push(*d),
        Ok(()) => {
            let mut ck = Checker::new();
            ck.seen = Some(Box::default());
            ck.program(&program);
            for e in &mut ck.errors {
                for n in &mut e.notes {
                    *n = f.src.places(n, e.span);
                }
            }
            f.errors = std::mem::take(&mut ck.errors);
            f.seen = *ck.seen.take().unwrap();
            f.consts = ck.consts.iter().map(|(n, e)| (n.clone(), e.ty.to_string())).collect();
            f.consts.extend(ck.settings.iter().map(|s| (s.name.clone(), s.value.ty.to_string())));
        }
    }
    // the names are known as soon as the files could be read, also when the checker gave up
    for x in &program.funcs {
        let name = x.name.split('\'').next().unwrap().to_string();
        if f.tops.iter().any(|t| t.0 == name) {
            continue;
        }
        // `fn Joint.step`: the place is `Joint`, and the name comes after the dot
        let mut span = x.span;
        if let Some((_, method)) = name.split_once('.') {
            let text = &f.src.files[span.file as usize].1;
            let line = text[span.hi as usize..].lines().next().unwrap_or("");
            if let Some((lo, hi)) = whole_word(line, method) {
                span = Span { file: span.file, lo: span.hi + lo as u32, hi: span.hi + hi as u32 };
            }
        }
        f.tops.push((name, span, Kind::Fn));
    }
    for s in &program.structs {
        if !s.machine {
            f.tops.push((s.name.clone(), s.span, Kind::Braces));
        }
        f.parts.extend(s.fields.iter().map(|x| (s.name.clone(), x.0.clone(), x.2)));
    }
    for e in &program.enums {
        f.tops.push((e.name.clone(), e.span, Kind::Braces));
        f.parts.extend(e.variants.iter().map(|v| (e.name.clone(), v.0.clone(), v.2)));
    }
    for m in &program.machines {
        f.tops.push((m.name.clone(), m.span, Kind::Braces));
        f.parts.extend(m.fields.iter().map(|x| (m.name.clone(), x.0.clone(), x.3)));
        f.parts.extend(m.actions.iter().map(|a| (m.name.clone(), a.name.clone(), a.span)));
    }
    f.tops.extend(program.ranges.iter().map(|r| (r.name.clone(), r.span, Kind::Line)));
    f.tops.extend(program.consts.iter().map(|c| (c.0.clone(), c.3, Kind::Line)));
    f.tops.extend(program.settings.iter().map(|s| (s.0.clone(), s.3, Kind::Line)));
    f.tops.extend(program.frames.iter().map(|x| (x.0.clone(), x.1, Kind::Line)));
    // a machine's struct and its fields come from the parser a second time
    let mut had = HashSet::new();
    f.parts.retain(|p| had.insert((p.0.clone(), p.1.clone())));
    f
}

/// What a name in the text is.
enum Is<'a> {
    /// a variable: its numbers in what the checker saw
    Var(Vec<usize>),
    /// something that is declared at the top of a file
    Top(&'a (String, Span, Kind)),
    /// an action of a machine, and where it is declared
    Action(&'a str, Span),
    /// a field or a variant, and where it is declared
    Part(Span),
    /// a file that is used
    File(u32),
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Where `word` stands in `text` with no letter before or after it.
fn whole_word(text: &str, word: &str) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    text.match_indices(word).map(|(i, _)| (i, i + word.len())).find(|&(lo, hi)| (lo == 0 || !is_word(b[lo - 1])) && (hi == b.len() || !is_word(b[hi])))
}

/// The name around a place in the text.
fn word_at(text: &str, at: usize) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    let at = at.min(b.len());
    let (mut lo, mut hi) = (at, at);
    while lo > 0 && is_word(b[lo - 1]) {
        lo -= 1;
    }
    while hi < b.len() && is_word(b[hi]) {
        hi += 1;
    }
    (lo < hi).then_some((lo, hi))
}

/// True in a comment, and in the words of a text outside its `{}`.
fn quiet(text: &str, at: usize) -> bool {
    let start = text[..at.min(text.len())].rfind('\n').map_or(0, |p| p + 1);
    let b = text.as_bytes();
    let (mut in_text, mut depth, mut i) = (false, 0, start);
    while i < at.min(b.len()) {
        match b[i] {
            b'\\' if in_text && depth == 0 => i += 1,
            b'"' if depth == 0 => in_text = !in_text,
            b'{' if in_text => depth += 1,
            b'}' if in_text && depth > 0 => depth -= 1,
            b'/' if !in_text && b.get(i + 1) == Some(&b'/') => return true,
            _ => {}
        }
        i += 1;
    }
    in_text && depth == 0
}

impl Found {
    fn text(&self, file: u32) -> &str {
        &self.src.files[file as usize].1
    }

    /// Where the name of a variable is, in the statement that declares it. A
    /// variable that the compiler made up, such as `self` in a machine, has none.
    fn declared(&self, var: usize) -> Option<Span> {
        let (span, name, _) = &self.seen.vars[var];
        let text = self.text(span.file);
        // for a `for` the place is only that word, and the name comes after it
        let line = span.hi as usize + text.get(span.hi as usize..)?.find('\n').unwrap_or(text.len() - span.hi as usize);
        let (lo, hi) = whole_word(text.get(span.lo as usize..line)?, name)?;
        Some(Span { file: span.file, lo: span.lo + lo as u32, hi: span.lo + hi as u32 })
    }

    /// The variables that this name is, where it is used or declared. There is
    /// more than one in a generic function: each copy of it has its own.
    fn vars_at(&self, at: Span) -> Vec<usize> {
        let mut v: Vec<usize> = self.seen.uses.iter().filter(|u| u.0 == at).map(|u| u.1).collect();
        let before = |s: &Span| s.file == at.file && s.lo <= at.lo;
        v.extend((0..self.seen.vars.len()).filter(|n| before(&self.seen.vars[*n].0) && self.declared(*n) == Some(at)));
        v
    }

    /// The function that is called with this name here.
    fn call_at(&self, at: Span, word: &str) -> Option<&str> {
        let inside = self.seen.calls.iter().filter(|c| c.0.file == at.file && c.0.lo <= at.lo && at.hi <= c.0.hi);
        let named = inside.filter(|c| c.1.split('\'').next().unwrap().rsplit('.').next() == Some(word));
        named.min_by_key(|c| c.0.hi - c.0.lo).map(|c| c.1.split('\'').next().unwrap())
    }

    fn top(&self, name: &str) -> Option<&(String, Span, Kind)> {
        self.tops.iter().find(|t| t.0 == name)
    }

    /// The types of the expression that this name is the head or the end of.
    fn types_at(&self, at: Span, cursor: usize) -> Vec<String> {
        let text = self.text(at.file);
        let (lo, hi) = (at.lo as usize, at.hi as usize);
        let fits = |m: &Span| {
            let (mlo, mhi) = (m.lo as usize, m.hi as usize);
            if m.file != at.file || mlo > lo || hi > mhi || mhi > text.len() {
                return false;
            }
            if lo == hi {
                return mlo <= cursor && cursor < mhi;
            }
            if mlo == lo || mhi == hi {
                return true;
            }
            // `arm.elbow.turn(...)`: the name after a dot stands for the whole
            let before = &text[mlo..lo];
            if before.ends_with('.') && (before.bytes().all(|b| is_word(b) || b == b'.') || self.seen.types.iter().any(|r| r.0.file == m.file && r.0.lo == m.lo && r.0.hi as usize == lo - 1)) {
                return true;
            }
            // one piece, such as `1.5m/s`
            !text[mlo..mhi].bytes().any(|b| b.is_ascii_whitespace() || b == b'(')
        };
        let Some(best) = self.seen.types.iter().filter(|t| fits(&t.0)).map(|t| t.0).min_by_key(|s| s.hi - s.lo) else { return vec![] };
        let mut v: Vec<String> = vec![];
        for t in self.seen.types.iter().filter(|t| t.0 == best) {
            if !v.contains(&t.1) {
                v.push(t.1.clone());
            }
        }
        v
    }

    /// A declaration the way it is written, and the comment above it.
    fn shown(&self, name: &str, span: Span, kind: &Kind) -> String {
        let text = self.text(span.file);
        let start = text[..span.lo as usize].rfind('\n').map_or(0, |p| p + 1);
        let mut notes: Vec<&str> = text[..start].lines().rev().take_while(|l| l.trim_start().starts_with("//")).map(|l| l.trim_start().trim_start_matches('/').trim()).collect();
        notes.reverse();
        let rest = &text[start..];
        let first = rest.lines().next().unwrap_or("");
        let open = first.matches('(').count() > first.matches(')').count();
        let code = match kind {
            Kind::Fn if first.contains('{') => first.split('{').next().unwrap().trim().to_string(),
            // the parameters go over several lines
            Kind::Fn if open => rest.split('{').next().unwrap().split_whitespace().collect::<Vec<_>>().join(" "),
            // no body: a sensor, a motor or a function from C. A motor's rules
            // and its `off` value are on the lines below it
            Kind::Fn => {
                let more = rest.lines().skip(1).take_while(|l| l.starts_with([' ', '\t']) && !l.trim().is_empty());
                std::iter::once(first).chain(more).map(|l| l.split("//").next().unwrap().trim_end()).collect::<Vec<_>>().join("\n")
            }
            Kind::Braces => {
                let mut depth = 0;
                let end = rest.char_indices().find(|(_, c)| {
                    depth += (*c == '{') as i32 - (*c == '}') as i32;
                    *c == '}' && depth == 0
                });
                let whole = end.map(|(end, _)| &rest[..=end]).filter(|w| w.lines().count() <= 12);
                whole.unwrap_or(first.trim_end().trim_end_matches('{').trim_end()).to_string()
            }
            Kind::Line => first.trim().to_string(),
        };
        let mut s = format!("```dyno\n{code}\n```");
        if let (Kind::Line, Some(t)) = (kind, self.consts.get(name)) {
            s += &format!("\n\n`{t}`");
        }
        if !notes.is_empty() {
            s += &format!("\n\n{}", notes.join("\n"));
        }
        s
    }

    /// The declaration at the top of a file that this place is in.
    fn around(&self, at: Span) -> Option<&str> {
        self.tops.iter().filter(|t| t.1.file == at.file && t.1.lo <= at.lo).max_by_key(|t| t.1.lo).map(|t| t.0.as_str())
    }

    /// What the name at this place is, if dyno knows it.
    fn is(&self, span: Span, word: &str) -> Option<Is<'_>> {
        let text = self.text(span.file);
        let (lo, hi) = (span.lo as usize, span.hi as usize);
        let vars = self.vars_at(span);
        if !vars.is_empty() {
            return Some(Is::Var(vars));
        }
        if parser::KEYWORDS.contains(&word) {
            return None;
        }
        // where it is declared
        if let Some(t) = self.tops.iter().find(|t| t.1 == span) {
            return Some(Is::Top(t));
        }
        if self.parts.iter().any(|p| p.2 == span) {
            return Some(Is::Part(span));
        }
        let line = text[..lo].rfind('\n').map_or(0, |p| p + 1);
        if &text[line..lo] == "use " {
            let path = Path::new(&self.src.files[span.file as usize].0).with_file_name(format!("{word}.dy")).display().to_string();
            return self.src.files.iter().position(|f| f.0 == path).map(|f| Is::File(f as u32));
        }
        if let Some(name) = self.call_at(span, word) {
            if let Some(t) = self.top(name) {
                return Some(Is::Top(t));
            }
            // an action of a machine
            let (owner, action) = name.split_once('.')?;
            return self.parts.iter().find(|p| p.0 == owner && p.1 == action).map(|p| Is::Action(name, p.2));
        }
        let part = |owner: &str| self.parts.iter().find(|p| p.0 == owner && p.1 == word).map(|p| Is::Part(p.2));
        // the name a type starts with: `Wheel` of `Wheel?`
        let head = |ty: &str| ty[..ty.bytes().position(|b| !is_word(b)).unwrap_or(ty.len())].to_string();
        if lo > 0 && text.as_bytes()[lo - 1] == b'.' {
            // a field of what is before the dot, or a variant of the enum that is named there
            let before = self.seen.types.iter().filter(|t| t.0.file == span.file && t.0.hi as usize == lo - 1);
            let owner = word_at(text, lo - 1).map(|(a, b)| &text[a..b]);
            return before.map(|t| head(&t.1)).find_map(|o| part(&o)).or_else(|| owner.and_then(part));
        }
        if let Some(t) = self.top(word) {
            return Some(Is::Top(t));
        }
        // in a machine, a field goes by its bare name
        if let Some(p) = self.around(span).and_then(part) {
            return Some(p);
        }
        if !text[hi..].trim_start().starts_with(':') {
            return None;
        }
        // `Wheel { size: 10cm }`: a field of the struct that is made around it
        let mut made: Vec<&(Span, String)> = self.seen.types.iter().filter(|t| t.0.file == span.file && t.0.lo <= span.lo && span.hi <= t.0.hi).collect();
        made.sort_by_key(|t| t.0.hi - t.0.lo);
        made.iter().find_map(|t| part(&head(&t.1))).or_else(|| {
            // nothing was made, because something in it is wrong
            let mut named = self.parts.iter().filter(|p| p.1 == word);
            named.next().filter(|_| named.next().is_none()).map(|p| Is::Part(p.2))
        })
    }

    /// The name at a place in a file, unless it is in a comment or in the words of a text.
    fn name_at(&self, file: u32, at: usize) -> Option<(Span, &str)> {
        let text = self.text(file);
        let (lo, hi) = word_at(text, at).filter(|_| !quiet(text, at))?;
        Some((Span { file, lo: lo as u32, hi: hi as u32 }, &text[lo..hi]))
    }

    /// What to say about the place, and the piece of text it is about.
    fn hover(&self, file: u32, at: usize) -> Option<(String, Span)> {
        let text = self.text(file);
        let code = |lines: Vec<String>| format!("```dyno\n{}\n```", lines.join("\n"));
        let Some((span, word)) = self.name_at(file, at) else {
            // on a sign, the expression it makes
            let sign = !quiet(text, at) && text.as_bytes().get(at).is_some_and(|b| b"+-*/%<>=!&|^".contains(b));
            let here = Span { file, lo: at as u32, hi: at as u32 };
            let types = self.types_at(here, at);
            return (sign && !types.is_empty()).then(|| (code(types), Span { file, lo: at as u32, hi: at as u32 + 1 }));
        };
        let types = self.types_at(span, at);
        let named = |types: Vec<String>| code(types.iter().map(|t| format!("{word}: {t}")).collect());
        let says = match self.is(span, word) {
            Some(Is::Var(vars)) => {
                let mut types: Vec<String> = vec![];
                for v in vars {
                    let t = &self.seen.vars[v].2;
                    if !types.contains(t) {
                        types.push(t.clone());
                    }
                }
                named(types)
            }
            Some(Is::Top(t)) => self.shown(&t.0, t.1, &t.2),
            Some(Is::Action(name, at)) => self.shown(name, at, &Kind::Fn),
            Some(Is::Part(at)) if at != span && !types.is_empty() => named(types),
            // where it is declared, or a field where it gets its value: the line that declares it
            Some(Is::Part(at)) => {
                let text = self.text(at.file);
                let line = text[..at.lo as usize].rfind('\n').map_or(0, |p| p + 1);
                let line = text[line..].lines().next().unwrap_or("").split("//").next().unwrap().trim();
                code(vec![if line.starts_with("on ") { line.split('{').next().unwrap().trim() } else { line }.to_string()])
            }
            Some(Is::File(_)) => return None,
            None if types.is_empty() || types == ["nothing"] => return None,
            // something that comes with the language: `.length`, `Speed.clamp`
            None if text[..span.lo as usize].ends_with('.') => named(types),
            None => code(types),
        };
        Some((says, span))
    }

    /// Where the name at this place is declared.
    fn definition(&self, file: u32, at: usize) -> Option<Span> {
        let (span, word) = self.name_at(file, at)?;
        match self.is(span, word)? {
            Is::Var(vars) => vars.iter().find_map(|v| self.declared(*v)),
            Is::Top(t) => Some(t.1),
            Is::Action(_, at) | Is::Part(at) => Some(at),
            Is::File(file) => Some(Span { file, lo: 0, hi: 0 }),
        }
    }
}

// ---- the server ----

/// The mistakes in one file: its path, and each mistake as it is sent, with
/// its line and column to sort by.
type Mistakes = (PathBuf, Vec<(usize, usize, String)>);

struct Server {
    out: std::io::Stdout,
    /// the text the editor has, where it is not what is on the disk
    open: HashMap<PathBuf, String>,
    /// what the editor calls each file it has open
    uris: HashMap<PathBuf, String>,
    /// what was found, for each open file
    found: HashMap<PathBuf, Found>,
    /// what looking at each open file gave, for each file the mistakes are in
    told: HashMap<PathBuf, HashMap<PathBuf, Mistakes>>,
    /// the list the editor has for each file
    sent: HashMap<PathBuf, String>,
    shut: bool,
}

fn mistake(src: &Sources, d: &Diag) -> (usize, usize, String) {
    let text = &src.files[d.span.file as usize].1;
    let lo = (d.span.lo as usize).min(text.len());
    let mut hi = (d.span.hi as usize).min(text.len());
    if hi <= lo {
        // one character, so that there is something to underline
        hi = lo + text[lo..].chars().next().map_or(0, |c| if c == '\n' { 0 } else { c.len_utf8() });
    }
    let mut message = d.msg.clone();
    if let Some(h) = &d.hint {
        message += &format!("\n{h}");
    }
    for n in &d.notes {
        message += &format!("\n{n}");
    }
    let mut m = vec![("range".to_string(), range(text, lo, hi)), ("severity".to_string(), J::Num(1.0)), ("source".to_string(), self::text("dyno")), ("message".to_string(), self::text(&message))];
    if !d.code.is_empty() {
        m.push(("code".to_string(), self::text(d.code)));
    }
    let mut s = String::new();
    J::Map(m).write(&mut s);
    let (line, col) = place(text, lo);
    (line, col, s)
}

impl Server {
    fn uri(&self, path: &Path) -> String {
        self.uris.get(&key(path)).cloned().unwrap_or_else(|| uri_of(path))
    }

    /// Looks at an open file again. Gives the files that it said something
    /// about before or says something about now.
    fn check(&mut self, root: &Path) -> Vec<(PathBuf, PathBuf)> {
        // on a thread of its own: if dyno breaks on a file the editor should
        // still get answers. The compiler goes one call deeper for each level
        // of nesting, and text that is nothing but nesting should not end the
        // server, so the thread gets all the room it can have. Only what is
        // used of it becomes memory.
        let open = &self.open;
        let found = std::thread::scope(|s| {
            let work = [1024, 64, 8].iter().find_map(|mb| std::thread::Builder::new().stack_size(mb << 20).spawn_scoped(s, || look(root, open)).ok());
            work.and_then(|w| w.join().ok())
        });
        let found = found.unwrap_or_else(|| Found { failed: Some("dyno broke on this file. That is a bug in dyno".into()), ..Found::default() });
        let mut now: HashMap<PathBuf, Mistakes> = HashMap::new();
        now.insert(key(root), (root.to_path_buf(), vec![]));
        for d in &found.errors {
            let path = PathBuf::from(&found.src.files[d.span.file as usize].0);
            now.entry(key(&path)).or_insert_with(|| (path, vec![])).1.push(mistake(&found.src, d));
        }
        if let Some(m) = &found.failed {
            let mut s = String::new();
            map([("range", range("", 0, 0)), ("severity", J::Num(1.0)), ("source", text("dyno")), ("message", text(m))]).write(&mut s);
            now.get_mut(&key(root)).unwrap().1.push((0, 0, s));
        }
        let k = key(root);
        let before = self.told.insert(k.clone(), now).unwrap_or_default();
        self.found.insert(k.clone(), found);
        before.iter().chain(&self.told[&k]).map(|(k, v)| (k.clone(), v.0.clone())).collect()
    }

    /// Tells the editor everything that is wrong in one file, whichever open
    /// file showed it, unless the editor has just that list already.
    fn publish(&mut self, file: &Path, path: &Path) {
        let mut all: Vec<&(usize, usize, String)> = vec![];
        for by_file in self.told.values() {
            for m in by_file.get(file).iter().flat_map(|x| &x.1) {
                if !all.contains(&m) {
                    all.push(m);
                }
            }
        }
        all.sort();
        let list = all.iter().map(|m| m.2.as_str()).collect::<Vec<_>>().join(",");
        if self.sent.get(file) == Some(&list) {
            return;
        }
        self.sent.insert(file.to_path_buf(), list.clone());
        let message = format!("{{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/publishDiagnostics\",\"params\":{{\"uri\":{},\"diagnostics\":[{list}]}}}}", quote(&self.uri(path)));
        let _ = write!(self.out, "Content-Length: {}\r\n\r\n{message}", message.len());
        let _ = self.out.flush();
    }

    /// The open files that have this one in them, itself first.
    fn roots_with(&self, file: &Path) -> Vec<PathBuf> {
        let k = key(file);
        let mut v = vec![];
        if self.uris.contains_key(&k) {
            v.push(file.to_path_buf());
        }
        for (root, found) in &self.found {
            if *root != k && found.src.files.iter().any(|f| key(Path::new(&f.0)) == k) {
                v.push(PathBuf::from(&found.src.files[0].0));
            }
        }
        v
    }

    /// A file is not what it was: every open file that has it in it is looked
    /// at again, and then the editor is told, once for each file.
    fn changed(&mut self, file: &Path, mut files: Vec<(PathBuf, PathBuf)>) {
        for root in self.roots_with(file) {
            files.extend(self.check(&root));
        }
        files.sort();
        files.dedup_by(|a, b| a.0 == b.0);
        for (file, path) in files {
            self.publish(&file, &path);
        }
    }

    /// The file and the place in it that a request is about.
    fn asked(&mut self, params: &J) -> Option<(PathBuf, usize)> {
        let path = path_of(params.get("textDocument").get("uri").str()?)?;
        let k = key(&path);
        // nothing is known about a file that isn't open
        let found = self.found.get(&k)?;
        let text = &found.src.files.first()?.1;
        let p = params.get("position");
        Some((k, offset(text, p.get("line").num()? as usize, p.get("character").num()? as usize)))
    }

    fn request(&mut self, method: &str, params: &J) -> Result<J, (i32, String)> {
        match method {
            "initialize" => Ok(map([
                (
                    "capabilities",
                    map([
                        ("positionEncoding", text("utf-16")),
                        ("textDocumentSync", map([("openClose", J::Bool(true)), ("change", J::Num(1.0)), ("save", J::Bool(true))])),
                        ("hoverProvider", J::Bool(true)),
                        ("definitionProvider", J::Bool(true)),
                        ("documentFormattingProvider", J::Bool(true)),
                    ]),
                ),
                ("serverInfo", map([("name", text("dyno")), ("version", text(env!("CARGO_PKG_VERSION")))])),
            ])),
            "shutdown" => {
                self.shut = true;
                Ok(J::Null)
            }
            "textDocument/hover" => {
                let Some((k, at)) = self.asked(params) else { return Ok(J::Null) };
                let found = &self.found[&k];
                Ok(match found.hover(0, at) {
                    Some((value, span)) => map([("contents", map([("kind", text("markdown")), ("value", J::Str(value))])), ("range", range(found.text(0), span.lo as usize, span.hi as usize))]),
                    None => J::Null,
                })
            }
            "textDocument/definition" => {
                let Some((k, at)) = self.asked(params) else { return Ok(J::Null) };
                let found = &self.found[&k];
                Ok(match found.definition(0, at) {
                    Some(span) => {
                        let (path, text) = &found.src.files[span.file as usize];
                        map([("uri", J::Str(self.uri(Path::new(path)))), ("range", range(text, span.lo as usize, span.hi as usize))])
                    }
                    None => J::Null,
                })
            }
            "textDocument/formatting" => {
                let path = params.get("textDocument").get("uri").str().and_then(path_of);
                let Some(text) = path.and_then(|p| self.open.get(&key(&p))) else { return Ok(J::Null) };
                // what `dyno fmt` would leave alone stays: a text that can't be laid out, or that is already
                Ok(J::List(match fmt::layout(text) {
                    Ok(laid) if laid != *text && fmt::same(text, &laid) => vec![map([("range", range(text, 0, text.len())), ("newText", J::Str(laid))])],
                    _ => vec![],
                }))
            }
            _ => Err((-32601, format!("dyno lsp doesn't answer `{method}`"))),
        }
    }

    fn notified(&mut self, method: &str, params: &J) {
        let doc = params.get("textDocument");
        let Some(path) = doc.get("uri").str().and_then(path_of) else { return };
        match method {
            "textDocument/didOpen" => {
                let Some(t) = doc.get("text").str() else { return };
                self.uris.insert(key(&path), doc.get("uri").str().unwrap().to_string());
                self.open.insert(key(&path), t.to_string());
                self.changed(&path, vec![]);
            }
            "textDocument/didChange" => {
                // the whole text comes each time
                let J::List(changes) = params.get("contentChanges") else { return };
                let Some(t) = changes.last().and_then(|c| c.get("text").str()) else { return };
                if !self.uris.contains_key(&key(&path)) {
                    return;
                }
                self.open.insert(key(&path), t.to_string());
                self.changed(&path, vec![]);
            }
            "textDocument/didSave" => self.changed(&path, vec![]),
            "textDocument/didClose" => {
                let k = key(&path);
                self.open.remove(&k);
                self.found.remove(&k);
                self.uris.remove(&k);
                // what other open files say about its files stays, the rest goes
                let before = self.told.remove(&k).unwrap_or_default();
                self.changed(&path, before.into_iter().map(|(k, v)| (k, v.0)).collect());
            }
            _ => {}
        }
    }
}

pub fn serve() -> ! {
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let mut s = Server { out: std::io::stdout(), open: HashMap::new(), uris: HashMap::new(), found: HashMap::new(), told: HashMap::new(), sent: HashMap::new(), shut: false };
    while let Some(body) = read(&mut input) {
        let Some(m) = parse(&body) else {
            send(&mut s.out, &map([("jsonrpc", text("2.0")), ("id", J::Null), ("error", map([("code", J::Num(-32700.0)), ("message", text("this is not JSON"))]))]));
            continue;
        };
        let Some(method) = m.get("method").str() else { continue };
        if method == "exit" {
            std::process::exit(if s.shut { 0 } else { 1 });
        }
        let id = m.get("id");
        if *id == J::Null {
            s.notified(method, m.get("params"));
            continue;
        }
        let answer = match s.request(method, m.get("params")) {
            Ok(result) => ("result", result),
            Err((code, message)) => ("error", map([("code", J::Num(code as f64)), ("message", J::Str(message))])),
        };
        send(&mut s.out, &map([("jsonrpc", text("2.0")), ("id", id.clone()), answer]));
    }
    // the editor went away without saying so
    std::process::exit(if s.shut { 0 } else { 1 })
}
