//! What reaches a program from outside the robot: the helpers of a text, and
//! files. The checker only knows what each takes and gives, and where none of
//! it may stand. What they do is in the runtime, and in run/io.rs.

use super::steady::{slow, Slow};
use super::*;
use crate::hir::visit;

mod net;
pub use net::{is_handle, structs, NET_FNS, TYPES};
use net::{net_fn, on_port, shown};

/// What a text can do. These are written in Dyno below, as the helpers of a
/// list are. `to_float`, `bytes` and `text` are in the runtime.
const TEXT_FNS: &[&str] = &["split", "lines", "trim", "starts_with", "ends_with", "contains", "find", "to_int"];

/// Every method of a text, for the message about one that is not there.
const OF_TEXT: &[&str] = &["slice", "copy", "split", "lines", "trim", "starts_with", "ends_with", "contains", "find", "to_int", "to_float", "bytes"];

/// The functions that use a file. A program for a microcontroller has none.
pub const FILE_FNS: &[&str] = &["read_file", "read_bytes", "write_file", "write_bytes", "append_file", "file_exists"];

/// The names a program can call, for a hint about a name that is nearly one.
pub(super) const NAMES: &[&str] = &["read_file", "read_bytes", "write_file", "write_bytes", "append_file", "file_exists", "written", "udp_open", "tcp_connect", "tcp_listen", "serial_open", "sent_to"];

const TEXTS: &str = "
fn starts_with(s: str, p: str) -> bool {
    if p.len > s.len {
        return false
    }
    for i in 0..p.len {
        if s[i] != p[i] {
            return false
        }
    }
    true
}

fn ends_with(s: str, p: str) -> bool {
    if p.len > s.len {
        return false
    }
    let from = s.len - p.len
    for i in 0..p.len {
        if s[from + i] != p[i] {
            return false
        }
    }
    true
}

fn find(s: str, p: str) -> int? {
    if p.len > s.len {
        return none
    }
    for at in 0..s.len - p.len + 1 {
        var same = true
        for i in 0..p.len {
            if s[at + i] != p[i] {
                same = false
                break
            }
        }
        if same {
            return at
        }
    }
    none
}

fn contains(s: str, p: str) -> bool {
    match s.find(p) {
        some(_) => true
        none => false
    }
}

fn trim(s: str) -> str {
    var a = 0
    for i in 0..s.len {
        let c = s[i]
        if c != 32 && c != 9 && c != 10 && c != 13 {
            break
        }
        a = i + 1
    }
    var b = s.len
    for i in 0..s.len - a {
        let c = s[s.len - 1 - i]
        if c != 32 && c != 9 && c != 10 && c != 13 {
            break
        }
        b = s.len - 1 - i
    }
    s.slice(a, b)
}

fn split(s: str, sep: str) -> [str] {
    var out: [str] = []
    if sep.len == 0 || sep.len > s.len {
        out.push(s.copy())
        return out
    }
    var from = 0
    var at = 0
    for step in 0..s.len {
        if at + sep.len > s.len {
            break
        }
        var same = true
        for i in 0..sep.len {
            if s[at + i] != sep[i] {
                same = false
                break
            }
        }
        if same {
            out.push(s.slice(from, at))
            at += sep.len
            from = at
        } else {
            at += 1
        }
    }
    out.push(s.slice(from, s.len))
    out
}

fn lines(s: str) -> [str] {
    var out: [str] = []
    var from = 0
    for at in 0..s.len {
        if s[at] == 10 {
            var end = at
            if end > from && s[end - 1] == 13 {
                end -= 1
            }
            out.push(s.slice(from, end))
            from = at + 1
        }
    }
    if from < s.len {
        out.push(s.slice(from, s.len))
    }
    out
}

fn to_int(s: str) -> int? {
    var at = 0
    var minus = false
    if s.len > 0 && (s[0] == 45 || s[0] == 43) {
        minus = s[0] == 45
        at = 1
    }
    if at == s.len {
        return none
    }
    // counted below zero, where there is room for one number more
    var v = 0
    for i in at..s.len {
        let c = s[i]
        if c < 48 || c > 57 {
            return none
        }
        let d = int(c) - 48
        if v < (-9223372036854775808 + d) / 10 {
            return none
        }
        v = v * 10 - d
    }
    if minus {
        return v
    }
    if v == -9223372036854775808 {
        return none
    }
    0 - v
}
";

fn bytes() -> Ty {
    Ty::List(Rc::new(Ty::Int(IK { bits: 8, signed: false })))
}

/// The built-in function that a node is, if it is one of these.
fn file_fn(e: &TE) -> Option<&'static str> {
    match &e.kind {
        E::Prim(p, _) => FILE_FNS.iter().find(|f| *f == p).copied(),
        _ => None,
    }
}

impl Checker {
    /// Adds the helpers of a text. Their names end in `'text`, which nobody can type.
    pub(super) fn text_fns(&mut self) {
        let mut p = Program::default();
        let mut units = crate::parser::Units::default();
        let r = crate::parser::Parser::new(TEXTS, 0, &mut units).and_then(|mut x| x.program(&mut p));
        if let Err(e) = r {
            unreachable!("the text helpers don't parse: {}", e.msg);
        }
        for mut f in p.funcs {
            f.name = format!("{}'text", f.name);
            self.funcs.insert(f.name.clone(), Rc::new(f));
        }
    }

    /// Is `n` something that only this file knows of a value of this type?
    pub(super) fn is_text_method(&self, t: &Ty, n: &str) -> bool {
        match t {
            Ty::Str => !matches!(n, "slice" | "copy" | "len"),
            Ty::List(_) => n == "text",
            t => self.is_net_method(t, n),
        }
    }

    pub(super) fn text_method(&mut self, recv: TE, n: &str, args: &[(bool, Expr)], h: H, span: Span) -> Res<TE> {
        if is_handle(&recv.ty).is_some() {
            return self.net_method(recv, n, args, span);
        }
        if TEXT_FNS.contains(&n) {
            let d = self.funcs[&format!("{n}'text")].clone();
            return self.call_fn(&d, Some(recv), args, h, span);
        }
        let gives = match (n, &recv.ty) {
            ("to_float", Ty::Str) => Ty::option(Ty::F64),
            ("bytes", Ty::Str) => bytes(),
            ("text", t) if *t == bytes() => Ty::option(Ty::Str),
            ("text", t @ Ty::List(_)) => {
                return err_hint("D017", span, format!("`{t}` has no method `text`"), "`text` turns bytes into a `str`, and bytes are a `[u8]`. Say so where the list is made: `let b: [u8] = [104, 105]`");
            }
            _ => {
                let fix = match n {
                    "parse" | "to_i" | "int" | "to_number" | "atoi" => "`to_int()` and `to_float()` give the number, or `none` when the text is not one".to_string(),
                    "strip" => "it is called `trim`".to_string(),
                    "startswith" | "has_prefix" => "it is called `starts_with`".to_string(),
                    "endswith" | "has_suffix" => "it is called `ends_with`".to_string(),
                    "index" | "index_of" | "indexOf" => "it is called `find`, and gives `none` when the piece is not there".to_string(),
                    "text" => "a `str` is a text already".to_string(),
                    _ => match OF_TEXT.iter().find(|c| close(c, n)) {
                        Some(c) => format!("did you mean `{c}`?"),
                        None => format!("it has {}", OF_TEXT.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")),
                    },
                };
                return err_hint("D017", span, format!("`{}` has no method `{n}`", recv.ty), fix);
            }
        };
        if !args.is_empty() {
            return err("D018", span, format!("`{n}` takes 0 values, found {}", args.len()));
        }
        Ok(te(E::Prim(if n == "to_float" { "to_float" } else if n == "bytes" { "bytes" } else { "text" }, vec![recv]), gives, span))
    }

    /// A value that a built-in function only looks at.
    fn lent(&mut self, n: &str, a: &(bool, Expr), t: &Ty) -> Res<TE> {
        if a.0 {
            return err("D043", a.1.span, format!("`{n}` doesn't change this value, so leave out `mut`"));
        }
        let v = self.check(&a.1, H::Ty(t))?;
        self.coerce(v, t)
    }

    /// A call of one of the built-in functions of this file, if `n` is one.
    pub(super) fn io_call(&mut self, n: &str, args: &[(bool, Expr)], span: Span) -> Option<Res<TE>> {
        if let Some(known) = ["udp_open", "tcp_connect", "tcp_listen", "serial_open", "sent_to", "tcp'given", "udp'given", "serial'given"].into_iter().find(|f| *f == n) {
            return Some(self.net_call(known, args, span));
        }
        let known = FILE_FNS.iter().chain(&["written", "file'given"]).find(|f| **f == n).copied()?;
        Some(self.io_fn(known, args, span))
    }

    fn io_fn(&mut self, n: &'static str, args: &[(bool, Expr)], span: Span) -> Res<TE> {
        let text = Ty::Str;
        if n == "file'given" {
            // the parser puts the value and the times of `after` and `late` behind what stands in the brackets
            let [path, value, later, late] = args else {
                return err_hint("D090", span, "`given file` takes the path of one file", "say which file and what it holds: `given file(\"limits.txt\") = \"max 40\\n\"`");
            };
            if !matches!(later.1.kind, EK::Qty(v, _) if v == 0.0) {
                return err_hint("D090", later.1.span, "a file that a test gives is there from then on, and not later", "leave out `after`, and write the `given` where the file should appear");
            }
            if !matches!(late.1.kind, EK::Qty(v, _) if v == 0.0) {
                return err_hint("D096", late.1.span, "a file is not a reading, so it can't come late", "`late` is for a sensor with `fresh`: that one counts from when a reading was taken");
            }
            let path = self.lent("given file", path, &text)?;
            let list = bytes();
            let hint = if matches!(value.1.kind, EK::List(_) | EK::Repeat(..)) { H::Ty(&list) } else { H::Ty(&text) };
            let v = self.check(&value.1, hint)?;
            if v.ty != text && v.ty != list {
                return err_hint("D090", v.span, format!("a file holds a text or bytes, found `{}`", v.ty), "give it a `str`, or a `[u8]` for a file that is read with `read_bytes`");
            }
            return Ok(te(E::Prim("given_file", vec![path, v]), Ty::Unit, span));
        }
        let (takes, gives) = match n {
            "read_file" => (1, Ty::result(Ty::Str, Ty::Str)),
            "read_bytes" => (1, Ty::result(bytes(), Ty::Str)),
            "file_exists" => (1, Ty::Bool),
            "written" => (1, Ty::Str),
            _ => (2, Ty::result(Ty::Unit, Ty::Str)),
        };
        if args.len() != takes {
            let fix = match n {
                "write_file" | "append_file" => format!("it takes the path and the text: `{n}(\"log.txt\", line)?`"),
                "write_bytes" => "it takes the path and the bytes: `write_bytes(\"shot.bin\", data)?`".to_string(),
                "written" => "it takes the path that the program wrote to: `written(\"log.txt\")`".to_string(),
                _ => format!("it takes the path of the file: `{n}(\"limits.txt\")`"),
            };
            return err_hint("D018", span, format!("`{n}` takes {takes} value{}, found {}", if takes == 1 { "" } else { "s" }, args.len()), fix);
        }
        if n == "written" && !self.cx.is_test {
            return err_hint("D061", span, "`written` is for tests", "in a test it is what the program wrote to a file. Outside of one, read the file: `read_file(\"log.txt\")?`");
        }
        if self.cx.par.is_some() {
            return err_hint("D053", span, format!("a parallel loop can't use `{n}`, a file belongs to one thread"), "read the file before the loop and write after it, and work the values out in the loop");
        }
        let mut v = vec![self.lent(n, &args[0], &text)?];
        if takes == 2 {
            let list = bytes();
            v.push(self.lent(n, &args[1], if n == "write_bytes" { &list } else { &text })?);
        }
        Ok(te(E::Prim(n, v), gives, span))
    }

    /// A function that is called from a parallel loop gets to a file.
    pub(super) fn check_io_threads(&mut self) {
        // the name, and what it belongs to
        let uses: Vec<Option<(&'static str, &'static str)>> = self
            .insts
            .iter()
            .map(|f| {
                let mut found = None;
                visit(&f.body, &mut |e| {
                    found = found.or(file_fn(e).map(|n| (n, "file"))).or(net_fn(e).map(|n| (n, if on_port(e) { "port" } else { "connection" })));
                    found.is_none()
                });
                found
            })
            .collect();
        for i in 0..self.insts.len() {
            for (g, span) in self.hang[i].shared.clone() {
                let mut all: Vec<usize> = self.reach(g).into_iter().chain([g]).filter(|f| uses[*f].is_some()).collect();
                all.sort();
                if let Some(f) = all.first() {
                    let (n, of) = uses[*f].unwrap();
                    let mut d = if NET_FNS.contains(&n) {
                        diag_hint("D053", span, format!("a parallel loop can't use `{}`, a {of} belongs to one thread", shown(n)), "do the sending and receiving before the loop or after it, and work the values out in the loop")
                    } else {
                        diag_hint("D053", span, format!("a parallel loop can't use `{n}`, a file belongs to one thread"), "read the file before the loop and write after it, and work the values out in the loop")
                    };
                    d.notes.extend(self.via_note(span, g));
                    self.errors.push(*d);
                }
            }
        }
        self.check_net_rows();
    }

    /// `dyno mcu`: what the program has that needs an operating system.
    pub fn needs_system(&self) -> Vec<Diag> {
        let mut out = vec![];
        for f in self.insts.iter().filter(|f| !f.test) {
            visit(&f.body, &mut |e| {
                if let Some(n) = file_fn(e) {
                    out.push(*diag_hint("D089", e.span, format!("`{n}` needs a file system, and a microcontroller has none"), "keep the values in the program, or let the firmware hand them over through an `extern fn`"));
                }
                if let (Some(n), true) = (net_fn(e), on_port(e)) {
                    out.push(*diag_hint("D089", e.span, format!("`{}` needs the serial ports of an operating system, and a microcontroller has none", shown(n)), "the firmware has the port of the chip: let it hand the bytes over through an `extern fn`"));
                } else if let Some(n) = net_fn(e) {
                    out.push(*diag_hint("D089", e.span, format!("`{}` needs the network of an operating system, and a microcontroller has none", shown(n)), "let the firmware talk to the network, and hand the bytes over through an `extern fn`"));
                }
                true
            });
        }
        out
    }

    /// A build for Windows: what the program has that is not there yet.
    pub fn needs_unix(&self) -> Vec<Diag> {
        let mut out = vec![];
        for f in self.insts.iter().filter(|f| !f.test) {
            visit(&f.body, &mut |e| {
                if let E::Prim("serial_open", _) = e.kind {
                    out.push(*diag_hint("D092", e.span, "a program that opens a serial port doesn't build for Windows yet", "build it on Linux or macOS. The tests run on Windows too, as a test opens no port"));
                }
                true
            });
        }
        out
    }

    /// What a `steady` round can't have of this file.
    pub(super) fn slow_io(&mut self, e: &TE) -> Option<Slow> {
        const WAIT: &str = "can't wait";
        const MEMORY: &str = "can't ask for memory";
        let text = "put the text together outside this loop";
        match &e.kind {
            E::Prim("bytes", _) => slow(e.span, "`bytes`", "makes a new list, which needs memory", MEMORY, "make the list before the loop. `s[i]` reads one byte of a text and copies nothing"),
            E::Prim("text", _) => slow(e.span, "`text`", "makes a new text, which needs memory", MEMORY, text),
            E::Prim("read_file" | "read_bytes" | "file_exists", _) => slow(e.span, format!("`{}`", file_fn(e).unwrap()), "waits for the disk", WAIT, "read the file before the loop"),
            E::Prim("write_file" | "write_bytes" | "append_file", _) => slow(e.span, format!("`{}`", file_fn(e).unwrap()), "waits for the disk", WAIT, "keep the values, and write them from a loop that is not `steady`"),
            E::Prim("serial_open", _) => slow(e.span, "`serial_open`", "goes through the system, which can make it wait", WAIT, "open it before the loop"),
            E::Prim("serial_clear", _) => slow(e.span, "`clear`", "goes through the system, which can make it wait", WAIT, "clear it before the loop"),
            E::Prim("tcp_receive", _) if on_port(e) => slow(e.span, "`receive`", "waits for the port", WAIT, "receive in a loop that is not `steady`, and hand the values over"),
            E::Prim("udp_open" | "tcp_listen" | "tcp_connect", _) => slow(e.span, format!("`{}`", net_fn(e).unwrap()), "waits for the network", WAIT, "open it before the loop"),
            E::Prim("udp_receive" | "tcp_receive" | "accept", _) => slow(e.span, format!("`{}`", shown(net_fn(e).unwrap())), "waits for the network", WAIT, "receive in a loop that is not `steady`, and hand the values over"),
            E::Prim("udp_send" | "tcp_send", _) => slow(e.span, "`send`", "goes through the system, which can make it wait", WAIT, "keep the values, and send them from a loop that is not `steady`"),
            E::Prim("close", _) => slow(e.span, "`close`", "goes through the system, which can make it wait", WAIT, "close it after the loop"),
            E::Call(g, _) => match self.insts[*g].name.strip_suffix("'text")? {
                n @ ("split" | "lines") => slow(e.span, format!("`{n}`"), "makes a new list, which needs memory", MEMORY, "split the text before the loop"),
                "trim" => slow(e.span, "`trim`", "makes a new text, which needs memory", MEMORY, text),
                _ => None,
            },
            _ => None,
        }
    }

    /// And what the rule of a motor can't have.
    pub(super) fn rule_io(&mut self, e: &TE) -> Option<Slow> {
        if let (Some(n), true) = (net_fn(e), on_port(e)) {
            return slow(e.span, format!("calls `{}`", shown(n)), "", "can't use a serial port", "a rule is looked at every few milliseconds, also when nobody calls the motor. Receive in the program, keep what came, and give the motor a value that fits");
        }
        if let Some(n) = net_fn(e) {
            return slow(e.span, format!("calls `{}`", shown(n)), "", "can't use the network", "a rule is looked at every few milliseconds, also when nobody calls the motor. Receive in the program, keep what came, and give the motor a value that fits");
        }
        let n = file_fn(e)?;
        slow(e.span, format!("calls `{n}`"), "", "can't use a file", "a rule is looked at every few milliseconds, also when nobody calls the motor. Read the file once in the program, and give the motor a value that fits")
    }
}
