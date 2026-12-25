//! The C for the network. The sockets, the waits and what a test or a
//! recording has in their place are in the runtime, under "the network".
use super::super::*;
use std::rc::Rc;

macro_rules! ln {
    ($g:expr, $($t:tt)*) => { writeln!($g.out, $($t)*).unwrap() };
}

pub(in super::super) const PRIMS: &[&str] = &["udp_open", "tcp_listen", "tcp_connect", "udp_send", "tcp_send", "udp_receive", "tcp_receive", "accept", "close", "given_net", "sent_to", "serial_open", "serial_clear"];

/// Does the program use the network? Then the runtime brings its part for it.
pub(in super::super) fn uses_net(ck: &Checker, tests: bool) -> bool {
    ck.insts.iter().filter(|f| tests || !f.test).any(|f| f.vars.iter().any(|v| ck.handle_of(&v.ty).is_some()) || {
        let mut found = false;
        visit(&f.body, &mut |e| {
            found |= matches!(e.kind, E::Prim(p, _) if PRIMS.contains(&p));
            !found
        });
        found
    })
}

/// Does it have a serial port? `real` asks for one that the program itself
/// opens, and not only its tests, where a stand-in is the port.
pub(in super::super) fn uses_serial(ck: &Checker, tests: bool, real: bool) -> bool {
    ck.insts.iter().filter(|f| if real { !f.test && !tests } else { tests || !f.test }).any(|f| (!real && f.vars.iter().any(|v| ck.handle_of(&v.ty) == Some("Serial"))) || {
        let mut found = false;
        visit(&f.body, &mut |e| {
            found |= matches!(e.kind, E::Prim("serial_open", _));
            !found
        });
        found
    })
}

fn bytes() -> Ty {
    Ty::List(Rc::new(Ty::Int(IK { bits: 8, signed: false })))
}

impl Gen<'_> {
    /// The longest wait of a call. It ends at the limit of a `within` around it, as `sleep` does.
    fn wait(&mut self, d: &str) -> String {
        let mut d = d.to_string();
        let ends: Vec<String> = self.scopes.iter().filter_map(|s| if let Kind::Within { end, .. } = &s.kind { Some(end.clone()) } else { None }).collect();
        for e in &ends {
            d = format!("dy_min_f64({d}, {e} - dy_now())");
        }
        let t = self.name();
        ln!(self, "double {t} = {d};");
        t
    }

    /// In a test the stand-in gets what goes out, and what it gives is fed back.
    fn stand_in(&mut self, s: &str, at: &str, n: &str, feed: &str) {
        let (list, a) = (self.cty(&bytes()), self.name());
        ln!(self, "{list} {a} = (({list} (*)(void *, {list}))({s}->call))({s}->env, ({list}){{(uint8_t *){at}, {n}, {n}}});");
        ln!(self, "{feed}(const char *){a}.p, {a}.len);");
        let d = self.drop_call(&bytes(), &a);
        ln!(self, "{d}");
    }

    pub(in super::super) fn net_prim(&mut self, p: &str, args: &[TE], e: &TE) -> Option<String> {
        let list = self.cty(&bytes());
        Some(match p {
            "udp_open" | "tcp_listen" => {
                let c = self.val(&args[0]);
                let (r, o, id, port) = (self.blank(&e.ty), self.name(), self.name(), self.name());
                ln!(self, "dy_str {o} = {{0}};\nint64_t {id} = 0, {port} = 0;");
                ln!(self, "{r}.tag = dy_net_open({}, {c}, &{id}, &{port}, &{o});", p == "udp_open");
                ln!(self, "if ({r}.tag) {r}.u.v1.a0 = {o}; else {{ {r}.u.v0.a0.f_port = {port}; {r}.u.v0.a0.f_id = {id}; }}");
                self.hold(&r, &e.ty);
                r
            }
            "tcp_connect" => {
                let v = self.vals(&[&args[0], &args[1]]);
                let t = self.wait(&v[1]);
                let (r, o, id, at) = (self.blank(&e.ty), self.name(), self.name(), self.loc(e.span));
                ln!(self, "dy_str {o} = {{0}};\nint64_t {id} = 0;\n{r}.tag = dy_tcp_connect({}, {t}, {at}, &{id}, &{o});", v[0]);
                ln!(self, "if ({r}.tag) {r}.u.v1.a0 = {o}; else {r}.u.v0.a0.f_id = {id};");
                self.hold(&r, &e.ty);
                self.checkpoint();
                r
            }
            "serial_open" => {
                let v = self.vals(&[&args[0], &args[1]]);
                let (r, o, id, at) = (self.blank(&e.ty), self.name(), self.name(), self.loc(e.span));
                ln!(self, "dy_str {o} = {{0}};\nint64_t {id} = 0;\n{r}.tag = dy_serial_open({}, {}, {at}, &{id}, &{o});", v[0], v[1]);
                ln!(self, "if ({r}.tag) {r}.u.v1.a0 = {o}; else {r}.u.v0.a0.f_id = {id};");
                self.hold(&r, &e.ty);
                r
            }
            "serial_clear" => {
                let c = self.val(&args[0]);
                ln!(self, "dy_serial_clear({c}.f_id);");
                "0".into()
            }
            "udp_send" => {
                let v = self.vals(&[&args[0], &args[1], &args[2]]);
                let to = self.steady(&args[1], &v[1]);
                let (at, n) = self.span_of(&args[2], &v[2]);
                let (r, o, s, loc) = (self.blank(&e.ty), self.name(), self.name(), self.loc(e.span));
                ln!(self, "dy_str {o} = {{0}};\ndy_fn *{s} = dy_udp_stand({to}, {at}, {n}, {loc});\nif ({s}) {{");
                self.stand_in(&s, &at, &n, &format!("dy_udp_feed({}.f_id, {to}, ", v[0]));
                ln!(self, "{r}.tag = 0;\n}} else {r}.tag = dy_udp_send({}.f_id, {to}, {at}, {n}, &{o});", v[0]);
                ln!(self, "if ({r}.tag) {r}.u.v1.a0 = {o}; else {r}.u.v0.a0 = 0;");
                self.hold(&r, &e.ty);
                r
            }
            "tcp_send" => {
                let v = self.vals(&[&args[0], &args[1]]);
                let (at, n) = self.span_of(&args[1], &v[1]);
                let (r, o, s) = (self.blank(&e.ty), self.name(), self.name());
                ln!(self, "dy_str {o} = {{0}};\ndy_fn *{s} = dy_tcp_stand({}.f_id, {at}, {n});\nif ({s}) {{", v[0]);
                self.stand_in(&s, &at, &n, &format!("dy_tcp_feed({}.f_id, ", v[0]));
                ln!(self, "{r}.tag = 0;\n}} else {r}.tag = dy_tcp_send({}.f_id, {at}, {n}, &{o});", v[0]);
                ln!(self, "if ({r}.tag) {r}.u.v1.a0 = {o}; else {r}.u.v0.a0 = 0;");
                self.hold(&r, &e.ty);
                r
            }
            "udp_receive" => {
                let v = self.vals(&[&args[0], &args[1]]);
                let t = self.wait(&v[1]);
                let (r, from, data) = (self.blank(&e.ty), self.name(), self.name());
                ln!(self, "dy_str {from} = {{0}}, {data} = {{0}};");
                ln!(self, "if (dy_udp_receive({}.f_id, {t}, &{from}, &{data})) {{ {r}.tag = 0; {r}.u.v0.a0.f_from = {from}; {r}.u.v0.a0.f_data = ({list}){{(uint8_t *){data}.p, {data}.len, {data}.cap}}; }} else {r}.tag = 1;", v[0]);
                self.hold(&r, &e.ty);
                self.checkpoint();
                r
            }
            "tcp_receive" => {
                let v = self.vals(&[&args[0], &args[1], &args[2]]);
                let t = self.wait(&v[2]);
                let (r, o) = (self.blank(&e.ty), self.name());
                ln!(self, "dy_str {o} = {{0}};\n{r}.tag = dy_tcp_receive({}.f_id, {}, {t}, &{o});", v[0], v[1]);
                ln!(self, "if ({r}.tag) {r}.u.v1.a0 = {o}; else {r}.u.v0.a0 = ({list}){{(uint8_t *){o}.p, {o}.len, {o}.cap}};");
                self.hold(&r, &e.ty);
                self.checkpoint();
                r
            }
            "accept" => {
                let v = self.vals(&[&args[0], &args[1]]);
                let t = self.wait(&v[1]);
                let (r, c) = (self.blank(&e.ty), self.name());
                ln!(self, "int64_t {c} = 0;\nif (dy_tcp_accept({}.f_id, {t}, &{c})) {{ {r}.tag = 0; {r}.u.v0.a0.f_id = {c}; }} else {r}.tag = 1;", v[0]);
                self.hold(&r, &e.ty);
                self.checkpoint();
                r
            }
            "close" => {
                let c = self.own(&args[0]);
                ln!(self, "dy_port_close({c}.f_id);");
                "0".into()
            }
            "given_net" => {
                let v = self.vals(&[&args[0], &args[1], &args[2]]);
                self.release(&v[2]);
                ln!(self, "dy_net_given((char){}, {}, {});", v[0], v[1], v[2]);
                "0".into()
            }
            "sent_to" => {
                let c = self.val(&args[0]);
                let o = self.name();
                ln!(self, "dy_str {o} = dy_net_sent_to({c});");
                self.temp(&e.ty, &format!("{{(uint8_t *){o}.p, {o}.len, {o}.cap}}"))
            }
            _ => return None,
        })
    }

    /// A handle closes what it stands for when it is let go of.
    pub(in super::super) fn handle_drop(&mut self, t: &Ty, c: &str) -> Option<String> {
        self.ck.handle_of(t).map(|_| format!("dy_port_close({c}.f_id);"))
    }

    /// There is nothing of a handle to show but what it is.
    pub(in super::super) fn handle_show(&mut self, t: &Ty, b: &str) -> Option<String> {
        self.ck.handle_of(t).map(|n| format!("dy_str_put({b}, {}, {});", c_text(n), n.len()))
    }
}
