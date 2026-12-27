//! The network and serial ports: UDP sockets, TCP connections, listeners and
//! ports. A handle is a struct of the program with a number that only the
//! runtime reads. It can't be copied, so the one variable that holds it closes
//! it when it ends.
//!
//! A serial port is a row of bytes in and out, like a connection, so its `send`
//! and `receive` are the ones of a `Tcp` from here on.

use super::super::*;
use super::bytes;
use crate::hir::visit;

/// The types that close something when their variable ends.
pub const HANDLES: &[&str] = &["Udp", "Tcp", "Listener", "Serial"];

/// The names of types that a program can't declare again.
pub const TYPES: &[&str] = &["Udp", "Tcp", "Listener", "Serial", "Packet"];

/// The built-in functions of the network, as the checked program has them.
pub const NET_FNS: &[&str] = &["udp_open", "tcp_connect", "tcp_listen", "udp_send", "udp_receive", "tcp_send", "tcp_receive", "accept", "serial_open", "serial_clear"];

/// The speeds that a serial port can be asked for, on every system and in a test.
pub const SPEEDS: &[i64] = &[
    300, 600, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200, 230400, 460800, 500000, 576000, 921600, 1000000, 1152000, 1500000, 2000000, 2500000, 3000000, 3500000,
    4000000,
];

/// What a program calls it: `send`, not `udp_send`.
pub fn shown(p: &str) -> &str {
    match p {
        "udp_send" | "tcp_send" => "send",
        "udp_receive" | "tcp_receive" => "receive",
        "serial_clear" => "clear",
        p => p,
    }
}

/// The built-in function of the network that this node is, if it is one.
pub fn net_fn(e: &TE) -> Option<&'static str> {
    match e.kind {
        E::Prim(p, _) => NET_FNS.iter().find(|f| **f == p).copied(),
        _ => None,
    }
}

/// Is this a call on a serial port, and not on the network?
pub fn on_port(e: &TE) -> bool {
    match &e.kind {
        E::Prim("serial_open" | "serial_clear", _) => true,
        E::Prim("tcp_send" | "tcp_receive" | "close", a) => is_handle(&a[0].ty) == Some("Serial"),
        _ => false,
    }
}

pub fn is_handle(t: &Ty) -> Option<&'static str> {
    match t {
        Ty::Named(n, _) => HANDLES.iter().find(|h| **h == &**n).copied(),
        _ => None,
    }
}

/// The structs behind them. `id` is the place in the runtime's row of open
/// sockets, and no program can read or write it.
pub fn structs() -> Vec<Struct> {
    let sp = Span::default();
    let name = |n: &str| TyEx::Name(n.into(), vec![], sp);
    let mk = |n: &str, fields: Vec<(&str, TyEx)>| Struct {
        name: n.into(),
        generics: vec![],
        fields: fields.into_iter().map(|(f, t)| (f.to_string(), t, sp)).collect(),
        span: sp,
        machine: false,
        columns: false,
    };
    vec![
        mk("Packet", vec![("from", name("str")), ("data", TyEx::List(Box::new(name("u8"))))]),
        mk("Udp", vec![("port", name("int")), ("id", name("int"))]),
        mk("Tcp", vec![("id", name("int"))]),
        mk("Listener", vec![("port", name("int")), ("id", name("int"))]),
        mk("Serial", vec![("id", name("int"))]),
    ]
}

fn named(n: &str) -> Ty {
    Ty::Named(n.into(), Rc::from(vec![]))
}

/// What a stand-in of a test is: it gets what the program sends, and gives what comes back.
fn stand_in() -> Ty {
    Ty::Fn(Rc::from(vec![bytes()]), Rc::new(bytes()))
}

const ONE_THREAD: &str = "do the sending and receiving before the loop or after it, and work the values out in the loop";

impl Checker {
    /// The name of the handle that this type is, if it is one.
    pub fn handle_of(&self, t: &Ty) -> Option<&'static str> {
        is_handle(t)
    }

    /// Is this a speed that a serial port can be asked for?
    pub fn serial_speed(&self, v: i128) -> bool {
        SPEEDS.iter().any(|s| *s as i128 == v)
    }

    /// Does a value of this type have a handle somewhere in it?
    pub fn holds_handle(&mut self, t: &Ty) -> bool {
        fn go(c: &mut Checker, t: &Ty, seen: &mut HashSet<Ty>) -> bool {
            match t {
                Ty::List(x) | Ty::Array(x, _) => go(c, x, seen),
                Ty::Map(k, v) => go(c, k, seen) || go(c, v, seen),
                Ty::Named(..) => is_handle(t).is_some() || (seen.insert(t.clone()) && c.parts(t).unwrap_or_default().iter().any(|p| go(c, p, seen))),
                _ => false,
            }
        }
        go(self, t, &mut HashSet::new())
    }

    /// What to do about a value that was given away: take a copy, unless
    /// there is a handle in it.
    pub fn gone_hint(&mut self, n: &str, t: &Ty) -> String {
        if self.holds_handle(t) {
            format!("a `{}` can't be copied. Use it before it is closed or given away, or lend it to a function as it is", self.handle_in(t))
        } else {
            format!("use `{n}.copy()` where it is given away")
        }
    }

    /// The handle in it, for a message.
    fn handle_in(&mut self, t: &Ty) -> &'static str {
        HANDLES.iter().find(|h| *t == named(h)).copied().unwrap_or_else(|| HANDLES.iter().find(|h| self.holds_one(t, h)).copied().unwrap_or("Tcp"))
    }

    fn holds_one(&mut self, t: &Ty, h: &str) -> bool {
        fn go(c: &mut Checker, t: &Ty, h: &str, seen: &mut HashSet<Ty>) -> bool {
            match t {
                Ty::List(x) | Ty::Array(x, _) => go(c, x, h, seen),
                Ty::Map(k, v) => go(c, k, h, seen) || go(c, v, h, seen),
                Ty::Named(n, _) => &**n == h || (seen.insert(t.clone()) && c.parts(t).unwrap_or_default().iter().any(|p| go(c, p, h, seen))),
                _ => false,
            }
        }
        go(self, t, h, &mut HashSet::new())
    }

    /// A list, an array or a map with a handle in it, anywhere in this type.
    fn rows_handle(&mut self, t: &Ty, seen: &mut HashSet<Ty>) -> bool {
        match t {
            Ty::List(x) | Ty::Array(x, _) => self.holds_handle(x),
            Ty::Map(k, v) => self.holds_handle(k) || self.holds_handle(v),
            Ty::Named(..) => seen.insert(t.clone()) && self.parts(t).unwrap_or_default().iter().any(|p| self.rows_handle(p, seen)),
            _ => false,
        }
    }

    /// `x.copy()`, or a function value that would take its own copy.
    pub(in super::super) fn no_copy(&mut self, t: &Ty, span: Span, held: Option<&str>) -> Res<()> {
        if !self.holds_handle(t) {
            return Ok(());
        }
        let h = self.handle_in(t);
        let what = if is_handle(t).is_some() { format!("a `{h}`") } else { format!("a `{t}` holds a `{h}`, and that") };
        match held {
            Some(n) => err_hint("D088", span, format!("a function value takes its own copy of `{n}`, and {what} can't be copied"), format!("there is one of it, and it closes when its variable ends. Use `{n}` in a function with a name, and pass it there")),
            None => err_hint("D088", span, format!("{what} can't be copied"), "there is one of it, and it closes when its variable ends. Lend it to a function as it is, or give it away for good with `own`"),
        }
    }

    /// `a == b`
    pub(in super::super) fn no_compare(&mut self, t: &Ty, span: Span) -> Res<()> {
        if !self.holds_handle(t) {
            return Ok(());
        }
        let h = self.handle_in(t);
        let what = if is_handle(t).is_some() { format!("a `{h}` can't be compared") } else { format!("a `{t}` holds a `{h}`, and that can't be compared") };
        err_hint("D091", span, what, "no two of them are the same one. Compare the other fields")
    }

    /// `Tcp { id: 3 }`
    pub(in super::super) fn no_handle_by_hand(&self, n: &str, span: Span) -> Res<()> {
        let from = match n {
            "Udp" => "udp_open(9000)?",
            "Tcp" => "tcp_connect(\"192.168.1.20:502\", 1s)?",
            "Listener" => "tcp_listen(8080)?",
            "Serial" => "serial_open(\"/dev/ttyUSB0\", 115200)?",
            _ => return Ok(()),
        };
        err_hint("D091", span, format!("a `{n}` can't be put together by hand"), format!("it comes from `{from}`"))
    }

    /// The field that only the runtime reads.
    pub(in super::super) fn no_handle_field(&self, t: &Ty, n: &str, span: Span) -> Res<()> {
        let (Some(h), "id") = (is_handle(t), n) else { return Ok(()) };
        let has = if h == "Tcp" || h == "Serial" { "it has no fields".to_string() } else { "it has `port`".to_string() };
        err_hint("D017", span, format!("`{h}` has no field `{n}`"), has)
    }

    pub(super) fn is_net_method(&self, t: &Ty, n: &str) -> bool {
        match is_handle(t) {
            Some(h) => matches!(n, "send" | "receive" | "accept" | "clear" | "close") || !self.funcs.contains_key(&format!("{h}.{n}")),
            None => false,
        }
    }

    fn net_guard(&mut self, n: &str, port: bool, span: Span) -> Res<()> {
        if self.cx.par.is_some() {
            return err_hint("D053", span, format!("a parallel loop can't use `{n}`, a {} belongs to one thread", if port { "port" } else { "connection" }), ONE_THREAD);
        }
        Ok(())
    }

    /// The longest wait of a call, which stands last. A call without one is the mistake to expect.
    fn net_wait(&mut self, n: &str, args: &[(bool, Expr)], takes: usize, span: Span, example: &str) -> Res<TE> {
        if args.len() + 1 == takes {
            return err_hint("D087", span, format!("`{n}` waits, and a wait needs its longest time"), format!("say how long at most: `{example}`. With `0s` it only looks at what is there"));
        }
        if args.len() != takes {
            return err_hint("D018", span, format!("`{n}` takes {takes} value{}, found {}", if takes == 1 { "" } else { "s" }, args.len()), format!("as in `{example}`"));
        }
        let last = &args[takes - 1];
        if last.0 {
            return err("D043", last.1.span, format!("`{n}` doesn't change this value, so leave out `mut`"));
        }
        self.duration(&last.1, "a wait")
    }

    /// What goes out: bytes, or a text as its bytes.
    fn net_data(&mut self, a: &(bool, Expr)) -> Res<TE> {
        if a.0 {
            return err("D043", a.1.span, "`send` doesn't change this value, so leave out `mut`");
        }
        let list = bytes();
        let hint = if matches!(a.1.kind, EK::List(_) | EK::Repeat(..)) { H::Ty(&list) } else { H::None };
        let v = self.check(&a.1, hint)?;
        if v.ty != Ty::Str && v.ty != list {
            return err_hint("D010", v.span, format!("`send` takes bytes or a text, found `{}`", v.ty), "bytes are a `[u8]`, as in `let frame: [u8] = [1, 3, 0, 0]`, and a `str` goes out as its bytes");
        }
        Ok(v)
    }

    pub(super) fn net_method(&mut self, recv: TE, n: &str, args: &[(bool, Expr)], span: Span) -> Res<TE> {
        let h = is_handle(&recv.ty).unwrap();
        let has = match h {
            "Udp" => "it has `send`, `receive` and `close`, and the field `port`",
            "Tcp" => "it has `send`, `receive` and `close`",
            "Serial" => "it has `send`, `receive`, `clear` and `close`",
            _ => "it has `accept` and `close`, and the field `port`",
        };
        let known = match (h, n) {
            ("Udp" | "Tcp" | "Serial", "send" | "receive") | ("Listener", "accept") | ("Serial", "clear") | (_, "close") => true,
            _ => false,
        };
        if !known {
            let fix = match (h, n) {
                ("Listener", "receive" | "send") => "a listener only takes callers. `accept` gives the connection, and that one sends and receives".to_string(),
                (_, "recv" | "read" | "recv_from" | "receive_from" | "read_exact") if h != "Listener" => "it is called `receive`".to_string(),
                (_, "write" | "send_to" | "sendto" | "write_all") if h != "Listener" => "it is called `send`".to_string(),
                ("Tcp" | "Udp", "accept") => "`accept` is for what `tcp_listen` gives".to_string(),
                ("Serial", "reset_input_buffer" | "flush_input" | "discard" | "purge") => "it is called `clear`".to_string(),
                ("Serial", "flush" | "drain") => "`clear` drops what is waiting to be read. Nothing waits to be written: `send` hands the bytes to the system at once".to_string(),
                _ => has.to_string(),
            };
            return err_hint("D017", span, format!("`{h}` has no method `{n}`"), fix);
        }
        self.net_guard(n, h == "Serial", span)?;
        let text = Ty::Str;
        Ok(match (h, n) {
            (_, "close") => {
                if !args.is_empty() {
                    return err_hint("D018", span, format!("`close` takes 0 values, found {}", args.len()), "it takes none");
                }
                // closing is giving it away to nobody
                if let Some((v, _)) = root(&recv) {
                    let var = &self.cx.vars[v];
                    if !matches!(recv.kind, E::Var(_)) || !var.owned {
                        let name = var.name.clone();
                        let why = if matches!(recv.kind, E::Var(_)) { format!("`{name}` is borrowed, so it can't be closed here") } else { format!("this `{h}` is a part of `{name}`, so it can't be closed by itself") };
                        return err_hint("D041", span, why, format!("it closes when the variable that holds it ends. To close it earlier, take it as `own {name}` or end that variable's block"));
                    }
                }
                let v = self.consume(recv)?;
                te(E::Prim("close", vec![v]), Ty::Unit, span)
            }
            ("Udp", "send") => {
                let [to, data] = args else {
                    return err_hint("D018", span, format!("`send` takes 2 values, found {}", args.len()), "a packet needs to know where it goes: `sock.send(\"192.168.1.20:9000\", bytes)?`");
                };
                let to = self.lent("send", to, &text)?;
                let data = self.net_data(data)?;
                te(E::Prim("udp_send", vec![recv, to, data]), Ty::result(Ty::Unit, Ty::Str), span)
            }
            ("Serial", "clear") => {
                if !args.is_empty() {
                    return err_hint("D018", span, format!("`clear` takes 0 values, found {}", args.len()), "it drops everything that is waiting to be read: `port.clear()`");
                }
                te(E::Prim("serial_clear", vec![recv]), Ty::Unit, span)
            }
            ("Tcp" | "Serial", "send") => {
                let [data] = args else {
                    let fix = if h == "Tcp" { "a connection has its other side already: `conn.send(bytes)?`" } else { "it takes the bytes: `port.send(bytes)?`" };
                    return err_hint("D018", span, format!("`send` takes 1 value, found {}", args.len()), fix);
                };
                let data = self.net_data(data)?;
                te(E::Prim("tcp_send", vec![recv, data]), Ty::result(Ty::Unit, Ty::Str), span)
            }
            ("Udp", _) => {
                let d = self.net_wait("receive", args, 1, span, "sock.receive(50ms)")?;
                te(E::Prim("udp_receive", vec![recv, d]), Ty::option(named("Packet")), span)
            }
            ("Tcp" | "Serial", _) => {
                let d = self.net_wait("receive", args, 2, span, if h == "Tcp" { "conn.receive(64, 200ms)" } else { "port.receive(8, 20ms)" })?;
                let max = self.lent("receive", &args[0], &Ty::Int(INT))?;
                te(E::Prim("tcp_receive", vec![recv, max, d]), Ty::result(bytes(), Ty::Str), span)
            }
            _ => {
                let d = self.net_wait("accept", args, 1, span, "server.accept(1s)")?;
                te(E::Prim("accept", vec![recv, d]), Ty::option(named("Tcp")), span)
            }
        })
    }

    /// `udp_open`, `tcp_connect`, `tcp_listen`, and what a test has for them.
    pub(super) fn net_call(&mut self, n: &'static str, args: &[(bool, Expr)], span: Span) -> Res<TE> {
        let (text, int) = (Ty::Str, Ty::Int(INT));
        if let Some(kind) = n.strip_suffix("'given") {
            let (what, example) = if kind == "serial" { ("port", "/dev/ttyUSB0") } else { ("address", "192.168.1.20:502") };
            let shape = format!("write `given {kind}(\"{example}\") = fn(sent: [u8]) -> [u8] {{ ... }}`. The function gets what the program sends there, and gives what comes back");
            let [addr, value, later, late] = args else {
                return err_hint("D090", span, format!("`given {kind}` takes one {what}"), shape);
            };
            if !matches!(later.1.kind, EK::Qty(v, _) if v == 0.0) {
                return err_hint("D090", later.1.span, "a stand-in is there from then on, and not later", "leave out `after`, and write the `given` where it should start");
            }
            if !matches!(late.1.kind, EK::Qty(v, _) if v == 0.0) {
                return err_hint("D096", late.1.span, "a stand-in is not a reading, so it can't come late", "`late` is for a sensor with `fresh`: that one counts from when a reading was taken");
            }
            if self.cx.arena.is_some() {
                return err_hint("D090", span, "a stand-in is kept for the whole test, and an `arena` frees what is made in it", "write the `given` outside the `arena`");
            }
            let addr = self.lent("given", addr, &text)?;
            let want = stand_in();
            let v = self.check(&value.1, H::Ty(&want))?;
            if v.ty != want {
                return err_hint("D090", v.span, format!("the stand-in of {} {what} is a `{want}`, found `{}`", if what == "port" { "a" } else { "an" }, v.ty), shape);
            }
            let v = self.consume(v)?;
            let kind = te(E::Int(kind.as_bytes()[0] as i128), int, span);
            return Ok(te(E::Prim("given_net", vec![kind, addr, v]), Ty::Unit, span));
        }
        if n == "sent_to" {
            let [addr] = args else {
                return err_hint("D018", span, format!("`sent_to` takes 1 value, found {}", args.len()), "it takes the address: `sent_to(\"192.168.1.20:502\")`");
            };
            if !self.cx.is_test {
                return err_hint("D061", span, "`sent_to` is for tests", "in a test it is every byte the program sent to an address or a port that has a stand-in");
            }
            let addr = self.lent(n, addr, &text)?;
            return Ok(te(E::Prim("sent_to", vec![addr]), bytes(), span));
        }
        self.net_guard(n, n == "serial_open", span)?;
        if n == "serial_open" {
            let [path, speed] = args else {
                return err_hint("D018", span, format!("`serial_open` takes 2 values, found {}", args.len()), "it takes the port and its speed: `serial_open(\"/dev/ttyUSB0\", 115200)?`");
            };
            if let EK::Int(v) = speed.1.kind {
                if !self.serial_speed(v as i128) {
                    return err_hint("D093", speed.1.span, format!("{v} is not a speed that a serial port has"), "the usual ones are 9600, 57600, 115200 and 1000000. The guide has all of them under \"Files, the network and serial ports\"");
                }
            }
            let path = self.lent(n, path, &text)?;
            let speed = self.lent(n, speed, &int)?;
            return Ok(te(E::Prim(n, vec![path, speed]), Ty::result(named("Serial"), Ty::Str), span));
        }
        if n == "tcp_connect" {
            let d = self.net_wait(n, args, 2, span, "tcp_connect(\"192.168.1.20:502\", 1s)")?;
            let addr = self.lent(n, &args[0], &text)?;
            return Ok(te(E::Prim(n, vec![addr, d]), Ty::result(named("Tcp"), Ty::Str), span));
        }
        let [port] = args else {
            let fix = if n == "udp_open" { "it takes the port to receive on, and `0` for any free one: `udp_open(9000)?`" } else { "it takes the port to listen on: `tcp_listen(8080)?`" };
            return err_hint("D018", span, format!("`{n}` takes 1 value, found {}", args.len()), fix);
        };
        let port = self.lent(n, port, &int)?;
        Ok(te(E::Prim(n, vec![port]), Ty::result(named(if n == "udp_open" { "Udp" } else { "Listener" }), Ty::Str), span))
    }

    /// After every body is checked: a list or a map with a handle in it. The
    /// helpers of a list copy items, and a handle can't be copied.
    pub(super) fn check_net_rows(&mut self) {
        let mut memo: HashMap<Ty, bool> = HashMap::new();
        for i in 0..self.insts.len() {
            let tys: Vec<Ty> = self.insts[i].vars.iter().map(|v| v.ty.clone()).collect();
            if !tys.iter().any(|t| self.holds_handle(t)) {
                continue;
            }
            let mut all: Vec<(Ty, Span)> = vec![];
            visit(&self.insts[i].body, &mut |e| {
                all.push((e.ty.clone(), e.span));
                true
            });
            for (t, span) in all {
                let bad = match memo.get(&t) {
                    Some(b) => *b,
                    None => {
                        let b = self.rows_handle(&t, &mut HashSet::new());
                        memo.insert(t.clone(), b);
                        b
                    }
                };
                if bad {
                    let h = self.handle_in(&t);
                    self.errors.push(*diag_hint("D091", span, format!("a list or a map can't hold a `{h}` yet"), "keep each one in a variable or in a field of its own"));
                    break;
                }
            }
        }
    }
}
