//! The network, run here with the sockets of Rust. A wait looks every
//! millisecond, where the built program lets the system wake it: a packet is
//! noticed up to a millisecond later here.

use super::super::*;
use super::{fail, fine, list};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::Duration;

pub(in super::super) const PRIMS: &[&str] = &["udp_open", "tcp_listen", "tcp_connect", "udp_send", "tcp_send", "udp_receive", "tcp_receive", "accept", "close", "given_net", "sent_to", "serial_open", "serial_clear"];

/// What a handle of the program stands for. It closes when the last value
/// that holds it is let go of, or at `close()`.
#[derive(Debug)]
pub struct Handle(RefCell<Port>);

#[derive(Debug)]
enum Port {
    Closed,
    Udp(UdpSocket),
    Tcp(TcpStream, bool),
    Listener(TcpListener),
    /// In a test: the packets that stand-ins answered with.
    TestUdp(VecDeque<(Vec<u8>, Vec<u8>)>),
    /// In a test: which stand-in answers, and what it answered so far. A
    /// serial port is one of these too, as only a test has one here.
    TestTcp(usize, VecDeque<u8>),
    TestListener,
}

/// What a test gave for an address, and what the program sent there.
pub(in super::super) struct Stand {
    kind: u8,
    addr: Vec<u8>,
    f: V,
    sent: Vec<u8>,
}

#[cfg(target_os = "linux")]
const EMSGSIZE: i32 = 90;
#[cfg(windows)]
const EMSGSIZE: i32 = 10040;
#[cfg(not(any(target_os = "linux", windows)))]
const EMSGSIZE: i32 = 40;

/// Why it went wrong, in the words of the runtime.
const NO_NETWORK: &str = "no network here";

fn why(e: &std::io::Error) -> &'static str {
    match e.kind() {
        ErrorKind::ConnectionRefused => "refused",
        ErrorKind::TimedOut => "no answer in time",
        ErrorKind::NetworkUnreachable | ErrorKind::HostUnreachable | ErrorKind::NetworkDown => "no way there",
        ErrorKind::PermissionDenied => "not allowed",
        ErrorKind::AddrInUse => "taken",
        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::NotConnected | ErrorKind::BrokenPipe => "the other side closed",
        // as WebAssembly in a browser
        ErrorKind::Unsupported => NO_NETWORK,
        _ if e.raw_os_error() == Some(EMSGSIZE) => "too large",
        _ => "failed",
    }
}

fn error(what: &str, of: &[u8], why: &str) -> Vec<u8> {
    let mut v = what.as_bytes().to_vec();
    v.extend_from_slice(of);
    v.extend_from_slice(b": ");
    v.extend_from_slice(why.as_bytes());
    v
}

/// "192.168.1.20:502" as four numbers and a port. `dy_addr_numbers` of the runtime.
fn numbers(s: &[u8]) -> Option<SocketAddrV4> {
    let (mut part, mut k, mut digits) = ([0u32; 5], 0, 0);
    for c in s {
        if c.is_ascii_digit() {
            digits += 1;
            if digits > (if k == 4 { 5 } else { 3 }) || (digits == 2 && part[k] == 0) {
                return None;
            }
            part[k] = part[k] * 10 + (c - b'0') as u32;
        } else if digits > 0 && ((*c == b'.' && k < 3) || (*c == b':' && k == 3)) {
            k += 1;
            digits = 0;
        } else {
            return None;
        }
    }
    let good = k == 4 && digits > 0 && part[..4].iter().all(|p| *p < 256) && part[4] > 0 && part[4] < 65536;
    good.then(|| SocketAddrV4::new(Ipv4Addr::new(part[0] as u8, part[1] as u8, part[2] as u8, part[3] as u8), part[4] as u16))
}

/// The host and the port of an address with a name in it.
const NO_HOST_PORT: &str = "the address has to be a host and a port, as in 192.168.1.20:502";

fn named(s: &[u8]) -> Option<(Vec<u8>, u16)> {
    let colon = s.iter().rposition(|c| *c == b':')?;
    let (host, port) = (&s[..colon], &s[colon + 1..]);
    if host.is_empty() || host.contains(&0) || host.contains(&b':') || port.is_empty() || port.len() > 5 || !port.iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let port: u32 = std::str::from_utf8(port).ok()?.parse().ok()?;
    (1..65536).contains(&port).then(|| (host.to_vec(), port as u16))
}

fn handle(p: Port) -> V {
    V::H(Rc::new(Handle(RefCell::new(p))))
}

fn bytes(v: &V) -> Vec<u8> {
    match v {
        V::L(items) => items.iter().map(|v| if let V::I(b) = v { *b as u8 } else { 0 }).collect(),
        V::S(s) => s.to_vec(),
        v => unreachable!("bytes of {v:?}"),
    }
}

impl<'a> Run<'a> {
    /// Which variables of each function hold a handle: they let go of it
    /// where their block ends, as the built program does.
    pub(in super::super) fn net_setup(&mut self) {
        let fns = self.fns;
        self.io.holds = fns.iter().map(|f| f.vars.iter().map(|v| self.ck.holds_handle(&v.ty)).collect()).collect();
        self.io.handles = self.io.holds.iter().any(|f: &Vec<bool>| f.contains(&true));
    }

    /// The variables of a block that ends.
    pub(in super::super) fn let_go(&mut self, fr: &mut Frame, b: &HB) {
        for s in &b.stmts {
            if let HS::Let(v, _) = s {
                if self.io.holds[fr.f][*v] {
                    fr.vars[*v] = V::Unit;
                }
            }
        }
    }

    /// And the ones that a pattern gave their values.
    pub(in super::super) fn unbind(&mut self, fr: &mut Frame, p: &HP) {
        match p {
            HP::Bind(x) if self.io.holds[fr.f][*x] => fr.vars[*x] = V::Unit,
            HP::Variant(_, subs) | HP::Or(subs) => subs.iter().for_each(|p| self.unbind(fr, p)),
            _ => {}
        }
    }

    pub(in super::super) fn net_reset(&mut self) {
        self.io.stands.clear();
        self.io.made = 0;
    }

    /// The handle in a `Udp`, a `Tcp` or a `Listener`: its last field.
    fn port(&mut self, fr: &mut Frame, e: &'a TE) -> R<Rc<Handle>> {
        match self.eval(fr, e)? {
            V::R(f) => match f.last() {
                Some(V::H(h)) => Ok(h.clone()),
                v => unreachable!("a handle that is {v:?}"),
            },
            v => unreachable!("a handle that is {v:?}"),
        }
    }

    /// The longest wait of a call. It ends at the limit of a `within` around it.
    fn wait_of(&mut self, fr: &mut Frame, e: &'a TE) -> R<f64> {
        let mut d = self.float(fr, e)?;
        for i in 0..fr.ends.len() {
            let left = fr.ends[i] - self.clock();
            d = if left < d { left } else { d };
        }
        Ok(d)
    }

    /// One round of a wait: the clock, the rules of the motors, and whether the time is up.
    fn wait_round(&mut self, end: f64) -> R<bool> {
        let left = end - self.clock();
        if self.has_motors && self.world.any_on() {
            self.check()?;
        }
        Ok(!(left > 0.0))
    }

    /// Waits for `ready` to give something, and looks every millisecond.
    fn poll<T>(&mut self, d: f64, mut ready: impl FnMut() -> Option<T>) -> R<Option<T>> {
        let end = self.clock() + d;
        self.flush();
        loop {
            let last = self.wait_round(end)?;
            if let Some(v) = ready() {
                return Ok(Some(v));
            }
            if last {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn stand(&self, kind: u8, addr: &[u8]) -> Option<usize> {
        self.io.stands.iter().position(|s| s.kind == kind && s.addr == addr)
    }

    fn no_stand(&mut self, span: Span, kind: &str, addr: &[u8]) -> Flow {
        let a = String::from_utf8_lossy(&addr[..addr.len().min(120)]).into_owned();
        self.panic(span, &format!("this test gave `{a}` no stand-in. Write `given {kind}(\"{a}\") = fn(sent: [u8]) -> [u8] {{ ... }}` first"))
    }

    /// The stand-in gets what the program sends, and gives what comes back.
    fn answer(&mut self, i: usize, sent: &[u8]) -> R<Vec<u8>> {
        self.io.stands[i].sent.extend_from_slice(sent);
        let V::Fn(f, has) = self.io.stands[i].f.clone() else { unreachable!() };
        let mut vals: Vec<V> = has.map_or(vec![], |h| h.iter().cloned().collect());
        vals.push(list(sent));
        Ok(bytes(&self.invoke(f, vals)?.0))
    }

    fn open(&mut self, udp: bool, port: i128) -> Result<(i128, Port), &'static str> {
        if !(0..65536).contains(&port) {
            return Err("not a port");
        }
        if self.testing {
            let got = if port == 0 { 49152 + self.io.made } else { port };
            self.io.made += (port == 0) as i128;
            return Ok((got, if udp { Port::TestUdp(VecDeque::new()) } else { Port::TestListener }));
        }
        let at = (Ipv4Addr::UNSPECIFIED, port as u16);
        if udp {
            let s = UdpSocket::bind(at).map_err(|e| why(&e))?;
            s.set_nonblocking(true).map_err(|e| why(&e))?;
            Ok((s.local_addr().map_err(|e| why(&e))?.port() as i128, Port::Udp(s)))
        } else {
            // macOS and Windows give out a port that another program has at 127.0.0.1, as in the C
            if cfg!(any(target_os = "macos", windows)) && port != 0 {
                match TcpListener::bind((Ipv4Addr::LOCALHOST, port as u16)) {
                    Err(e) if e.kind() == ErrorKind::AddrInUse => return Err(why(&e)),
                    _ => {}
                }
            }
            let s = TcpListener::bind(at).map_err(|e| why(&e))?;
            s.set_nonblocking(true).map_err(|e| why(&e))?;
            Ok((s.local_addr().map_err(|e| why(&e))?.port() as i128, Port::Listener(s)))
        }
    }

    fn connect(&mut self, addr: &[u8], d: f64) -> R<Result<TcpStream, &'static str>> {
        let end = self.clock() + d;
        self.flush();
        let to = match (numbers(addr), named(addr)) {
            (Some(a), _) => Ok(a),
            (None, Some(n)) => Err(n),
            (None, None) => {
                self.wait_round(end)?;
                return Ok(Err(NO_HOST_PORT));
            }
        };
        // The thread looks the name up and connects. When the time is up
        // nobody waits for it any more, and what it gets is closed again.
        let (tx, rx) = std::sync::mpsc::channel();
        let most = Duration::from_secs_f64(if d > 0.001 && d < 1e9 { d } else if d > 0.001 { 1e9 } else { 0.001 });
        let thread = std::thread::Builder::new().spawn(move || {
            let to = match to {
                Ok(a) => Ok(a),
                Err((host, port)) => match std::str::from_utf8(&host).map(|h| (h, port).to_socket_addrs()) {
                    Ok(Ok(mut all)) => all.find_map(|a| if let SocketAddr::V4(a) = a { Some(a) } else { None }).ok_or("no such host"),
                    _ => Err("no such host"),
                },
            };
            let _ = tx.send(to.and_then(|a| TcpStream::connect_timeout(&SocketAddr::V4(a), most).map_err(|e| why(&e))));
        });
        if thread.is_err() {
            // no threads: as WebAssembly, where there is no network either
            self.wait_round(end)?;
            return Ok(Err(if cfg!(target_family = "wasm") { NO_NETWORK } else { "failed" }));
        }
        loop {
            let last = self.wait_round(end)?;
            match rx.recv_timeout(Duration::from_millis(if last { 0 } else { 2 })) {
                Ok(Ok(s)) => {
                    let tuned = s.set_nonblocking(true).and_then(|_| s.set_nodelay(true));
                    return Ok(tuned.map(|_| s).map_err(|e| why(&e)));
                }
                Ok(Err(e)) => return Ok(Err(e)),
                Err(_) if last => return Ok(Err("no answer in time")),
                Err(_) => {}
            }
        }
    }

    pub(in super::super) fn net_prim(&mut self, fr: &mut Frame, p: &str, args: &'a [TE], e: &'a TE) -> R {
        Ok(match p {
            "udp_open" | "tcp_listen" => {
                let V::I(port) = self.eval(fr, &args[0])? else { unreachable!() };
                match self.open(p == "udp_open", port) {
                    Ok((got, s)) => fine(V::R(held(vec![V::I(got), handle(s)]))),
                    Err(w) => fail(error(if p == "udp_open" { "can't open port " } else { "can't listen on port " }, port.to_string().as_bytes(), w)),
                }
            }
            "serial_open" => {
                let path = self.bytes_of(fr, &args[0])?;
                let V::I(speed) = self.eval(fr, &args[1])? else { unreachable!() };
                if !self.ck.serial_speed(speed as i128) {
                    return Ok(fail(error("can't open ", &path, "no such speed")));
                }
                // `able` lets a program through only when a test opens the port
                match self.stand(b's', &path) {
                    Some(i) => fine(V::R(held(vec![handle(Port::TestTcp(i, VecDeque::new()))]))),
                    None => return Err(self.no_stand(e.span, "serial", &path)),
                }
            }
            "serial_clear" => {
                let h = self.port(fr, &args[0])?;
                if let Port::TestTcp(_, q) = &mut *h.0.borrow_mut() {
                    q.clear();
                }
                V::Unit
            }
            "tcp_connect" => {
                let addr = self.bytes_of(fr, &args[0])?;
                let d = self.wait_of(fr, &args[1])?;
                let r = if self.testing {
                    match self.stand(b't', &addr) {
                        _ if numbers(&addr).is_none() && named(&addr).is_none() => fail(error("can't connect to ", &addr, NO_HOST_PORT)),
                        Some(i) => fine(V::R(held(vec![handle(Port::TestTcp(i, VecDeque::new()))]))),
                        None => return Err(self.no_stand(e.span, "tcp", &addr)),
                    }
                } else {
                    match self.connect(&addr, d)? {
                        Ok(s) => fine(V::R(held(vec![handle(Port::Tcp(s, false))]))),
                        Err(w) => fail(error("can't connect to ", &addr, w)),
                    }
                };
                self.checkpoint(fr)?;
                r
            }
            "udp_send" => {
                let h = self.port(fr, &args[0])?;
                let to = self.bytes_of(fr, &args[1])?;
                let data = self.bytes_of(fr, &args[2])?;
                let no = match numbers(&to) {
                    None => Some("the address has to be numbers and a port, as in 192.168.1.20:9000"),
                    Some(_) if data.len() > 65507 => Some("too large"),
                    Some(_) => None,
                };
                if let (true, None) = (self.testing, no) {
                    let Some(i) = self.stand(b'u', &to) else { return Err(self.no_stand(e.span, "udp", &to)) };
                    let back = self.answer(i, &data)?;
                    if let (Port::TestUdp(q), false) = (&mut *h.0.borrow_mut(), back.is_empty()) {
                        q.push_back((to.to_vec(), back));
                    }
                    return Ok(fine(V::Unit));
                }
                let sent = match (&*h.0.borrow(), numbers(&to), no) {
                    (Port::Closed, ..) => Err("closed"),
                    (_, _, Some(no)) => Err(no),
                    (Port::Udp(s), Some(a), _) => match s.send_to(&data, a) {
                        Ok(k) if k == data.len() => Ok(()),
                        Ok(_) => Err("failed"),
                        Err(e) if e.kind() == ErrorKind::WouldBlock => Err("the system is not taking it now"),
                        Err(e) => Err(why(&e)),
                    },
                    _ => Err("closed"),
                };
                match sent {
                    Ok(()) => fine(V::Unit),
                    Err(w) => fail(error("can't send to ", &to, w)),
                }
            }
            "tcp_send" => {
                let h = self.port(fr, &args[0])?;
                let data = self.bytes_of(fr, &args[1])?;
                let stand = match &*h.0.borrow() {
                    Port::TestTcp(i, _) => Some(*i),
                    _ => None,
                };
                if let Some(i) = stand {
                    let back = self.answer(i, &data)?;
                    if let Port::TestTcp(_, q) = &mut *h.0.borrow_mut() {
                        q.extend(back);
                    }
                    return Ok(fine(V::Unit));
                }
                let sent = match &mut *h.0.borrow_mut() {
                    Port::Tcp(_, true) | Port::Closed => Err("closed"),
                    Port::Tcp(s, broken) => {
                        let mut done = 0;
                        loop {
                            if done == data.len() {
                                break Ok(());
                            }
                            match s.write(&data[done..data.len().min(done + (1 << 20))]) {
                                Ok(k) if k > 0 => done += k,
                                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                                r => {
                                    // the rest of this one can't follow later, so nothing can
                                    let later = matches!(&r, Err(e) if e.kind() == ErrorKind::WouldBlock);
                                    *broken = done > 0 || !later;
                                    break Err(match r {
                                        Err(e) if !later => why(&e),
                                        Ok(_) => "failed",
                                        _ => "the other side is not reading",
                                    });
                                }
                            }
                        }
                    }
                    _ => Ok(()),
                };
                match sent {
                    Ok(()) => fine(V::Unit),
                    Err(w) => fail(error("can't send", b"", w)),
                }
            }
            "udp_receive" => {
                let h = self.port(fr, &args[0])?;
                let d = self.wait_of(fr, &args[1])?;
                let got = if self.testing {
                    let next = match &mut *h.0.borrow_mut() {
                        Port::TestUdp(q) => q.pop_front(),
                        _ => None,
                    };
                    if next.is_none() {
                        self.nap(d)?;
                    }
                    next
                } else {
                    let mut buf = vec![0u8; 65536];
                    self.poll(d, || match &*h.0.borrow() {
                        Port::Udp(s) => match s.recv_from(&mut buf) {
                            Ok((k, SocketAddr::V4(a))) => Some((a.to_string().into_bytes(), buf[..k].to_vec())),
                            _ => None,
                        },
                        _ => None,
                    })?
                };
                self.checkpoint(fr)?;
                match got {
                    Some((from, data)) => some(V::R(held(vec![V::S(Rc::new(from)), list(&data)]))),
                    None => NONE,
                }
            }
            "tcp_receive" => {
                let h = self.port(fr, &args[0])?;
                let V::I(max) = self.eval(fr, &args[1])? else { unreachable!() };
                let d = self.wait_of(fr, &args[2])?;
                let got: Result<Vec<u8>, &'static str> = if self.testing {
                    let next: Vec<u8> = match &mut *h.0.borrow_mut() {
                        Port::TestTcp(_, q) if max > 0 => {
                            let n = q.len().min(max.min(1 << 40) as usize);
                            q.drain(..n).collect()
                        }
                        _ => vec![],
                    };
                    if next.is_empty() && max > 0 {
                        self.nap(d)?;
                    }
                    Ok(next)
                } else {
                    let mut buf = vec![0u8; max.clamp(0, 65536) as usize];
                    let mut first = true;
                    let r = self.poll(d, || {
                        let closed = matches!(&*h.0.borrow(), Port::Tcp(_, true) | Port::Closed);
                        let empty = buf.is_empty() && std::mem::take(&mut first);
                        match &mut *h.0.borrow_mut() {
                            _ if closed => Some(Err("closed")),
                            _ if empty => Some(Ok(0)),
                            Port::Tcp(s, _) if !buf.is_empty() => match s.read(&mut buf) {
                                Ok(0) => Some(Err("the other side closed")),
                                Ok(k) => Some(Ok(k)),
                                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => None,
                                Err(e) => Some(Err(why(&e))),
                            },
                            _ => None,
                        }
                    })?;
                    r.unwrap_or(Ok(0)).map(|k| buf[..k].to_vec())
                };
                self.checkpoint(fr)?;
                match got {
                    Ok(b) => fine(list(&b)),
                    Err(w) => fail(error("can't receive", b"", w)),
                }
            }
            "accept" => {
                let h = self.port(fr, &args[0])?;
                let d = self.wait_of(fr, &args[1])?;
                let got = if self.testing {
                    self.nap(d)?;
                    None
                } else {
                    self.poll(d, || match &*h.0.borrow() {
                        Port::Listener(l) => l.accept().ok().and_then(|(s, _)| s.set_nonblocking(true).and_then(|_| s.set_nodelay(true)).ok().map(|_| s)),
                        _ => None,
                    })?
                };
                self.checkpoint(fr)?;
                match got {
                    Some(s) => some(V::R(held(vec![handle(Port::Tcp(s, false))]))),
                    None => NONE,
                }
            }
            "close" => {
                if let V::R(f) = self.eval(fr, &args[0])? {
                    if let Some(V::H(h)) = f.last() {
                        *h.0.borrow_mut() = Port::Closed;
                    }
                }
                V::Unit
            }
            "given_net" => {
                let V::I(kind) = self.eval(fr, &args[0])? else { unreachable!() };
                let addr = self.bytes_of(fr, &args[1])?;
                let f = self.eval(fr, &args[2])?;
                match self.stand(kind as u8, &addr) {
                    Some(i) => self.io.stands[i].f = f,
                    None => self.io.stands.push(Stand { kind: kind as u8, addr: addr.to_vec(), f, sent: vec![] }),
                }
                V::Unit
            }
            "sent_to" => {
                let addr = self.bytes_of(fr, &args[0])?;
                let all: Vec<u8> = self.io.stands.iter().filter(|s| s.addr == *addr).flat_map(|s| s.sent.iter().copied()).collect();
                list(&all)
            }
            _ => unreachable!("the built-in function `{p}`"),
        })
    }
}
