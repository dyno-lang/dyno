#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub file: u32,
    pub lo: u32,
    pub hi: u32,
}

impl Span {
    pub fn to(self, o: Span) -> Span {
        Span { file: self.file, lo: self.lo, hi: o.hi.max(self.hi) }
    }
}

#[derive(Clone, Debug)]
pub struct Diag {
    pub code: &'static str,
    pub msg: String,
    pub span: Span,
    pub hint: Option<String>,
    pub notes: Vec<String>,
}

pub type Res<T> = Result<T, Box<Diag>>;

pub fn diag(code: &'static str, span: Span, msg: impl Into<String>) -> Box<Diag> {
    Box::new(Diag { code, msg: msg.into(), span, hint: None, notes: vec![] })
}

pub fn err<T>(code: &'static str, span: Span, msg: impl Into<String>) -> Res<T> {
    Err(diag(code, span, msg))
}

pub fn diag_hint(code: &'static str, span: Span, msg: impl Into<String>, hint: impl Into<String>) -> Box<Diag> {
    let mut d = diag(code, span, msg);
    d.hint = Some(hint.into());
    d
}

pub fn err_hint<T>(code: &'static str, span: Span, msg: impl Into<String>, hint: impl Into<String>) -> Res<T> {
    let mut d = diag(code, span, msg);
    d.hint = Some(hint.into());
    Err(d)
}

#[derive(Default)]
pub struct Sources {
    pub files: Vec<(String, String)>,
}

impl Sources {
    pub fn line_col(&self, s: Span) -> (usize, usize) {
        let text = &self.files[s.file as usize].1;
        let lo = (s.lo as usize).min(text.len());
        let before = &text.as_bytes()[..lo];
        let line = before.iter().filter(|b| **b == b'\n').count() + 1;
        let start = before.iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1);
        (line, String::from_utf8_lossy(&before[start..]).chars().count() + 1)
    }

    /// A note with its places as line numbers: `@120@` is a place in the file
    /// of the mistake, `@2:120@` one in another file.
    pub fn places(&self, note: &str, by: Span) -> String {
        let mut parts = note.split('@');
        let mut out = parts.next().unwrap_or("").to_string();
        while let (Some(place), rest) = (parts.next(), parts.next()) {
            let (file, lo) = match place.split_once(':') {
                Some((f, lo)) => (f.parse().ok(), lo.parse().ok()),
                None => (Some(by.file), place.parse().ok()),
            };
            match (file, lo) {
                (Some(file), Some(lo)) => out += &self.loc(Span { file, lo, hi: lo }),
                _ => out += place,
            }
            out += rest.unwrap_or("");
        }
        out
    }

    pub fn loc(&self, s: Span) -> String {
        format!("{}:{}", self.files[s.file as usize].0, self.line_col(s).0)
    }

    pub fn render(&self, d: &Diag) -> String {
        let (path, text) = &self.files[d.span.file as usize];
        let (line, col) = self.line_col(d.span);
        let src = text.lines().nth(line - 1).unwrap_or("");
        let width = text.get(d.span.lo as usize..d.span.hi as usize).map_or(1, |t| {
            t.lines().next().unwrap_or("").chars().count().max(1)
        });
        let gutter = line.to_string().len();
        let pad = " ".repeat(gutter);
        // keep tabs so the caret lines up with the source line
        let lead: String = src.chars().take(col - 1).map(|c| if c == '\t' { '\t' } else { ' ' }).collect();
        let mut out = format!("error[{}]: {}\n", d.code, d.msg);
        out += &format!("{pad}--> {path}:{line}:{col}\n");
        out += &format!("{pad} |\n{line} | {src}\n{pad} | {lead}{}\n", "^".repeat(width));
        for n in &d.notes {
            out += &format!("{pad} = {}\n", n.replace('\n', &format!("\n{pad}   ")));
        }
        if let Some(h) = &d.hint {
            out += &format!("{pad} = fix: {h}\n");
        }
        out
    }

    pub fn json(&self, d: &Diag) -> String {
        let (line, col) = self.line_col(d.span);
        // where it ends, for an editor that underlines it
        let (end_line, end_col) = self.line_col(Span { lo: d.span.hi.max(d.span.lo), ..d.span });
        let notes: Vec<String> = d.notes.iter().map(|n| quote(n)).collect();
        format!(
            "{{\"code\":{},\"message\":{},\"file\":{},\"line\":{line},\"col\":{col},\"end_line\":{end_line},\"end_col\":{end_col},\"fix\":{},\"notes\":[{}]}}",
            quote(d.code),
            quote(&d.msg),
            quote(&self.files[d.span.file as usize].0),
            d.hint.as_ref().map_or("null".into(), |h| quote(h)),
            notes.join(",")
        )
    }
}

pub fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o += "\\\"",
            '\\' => o += "\\\\",
            '\n' => o += "\\n",
            '\t' => o += "\\t",
            c if (c as u32) < 32 => o += &format!("\\u{:04x}", c as u32),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
