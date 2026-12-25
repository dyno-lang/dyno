//! The C for the built-in functions of check/io.rs. What they do is in the
//! runtime, in the part that starts at "a number from a text".
use super::*;

mod net;
pub(super) use net::{uses_net, uses_serial};

macro_rules! ln {
    ($g:expr, $($t:tt)*) => { writeln!($g.out, $($t)*).unwrap() };
}

/// The built-in functions that this file writes. None of them gives the same
/// value twice for sure, or it makes something new.
pub(super) const PRIMS: &[&str] = &[
    "to_float", "bytes", "text", "read_file", "read_bytes", "write_file", "write_bytes", "append_file", "file_exists", "written", "given_file", "udp_open", "tcp_listen", "tcp_connect", "udp_send",
    "tcp_send", "udp_receive", "tcp_receive", "accept", "close", "given_net", "sent_to", "serial_open", "serial_clear",
];

/// Does the program use a file? Then the runtime brings its part for them.
pub(super) fn uses_files(ck: &Checker, tests: bool) -> bool {
    ck.insts.iter().filter(|f| tests || !f.test).any(|f| {
        let mut found = false;
        visit(&f.body, &mut |e| {
            found |= matches!(e.kind, E::Prim(p, _) if PRIMS[3..].contains(&p));
            !found
        });
        found
    })
}

impl Gen<'_> {
    /// The bytes of a text or of a `[u8]` that stays where it is: where they start, and how many.
    fn span_of(&mut self, e: &TE, c: &str) -> (String, String) {
        if e.ty == Ty::Str {
            let s = self.steady(e, c);
            return (format!("{s}.p"), format!("{s}.len"));
        }
        let (q, t) = (self.name(), self.cty(&e.ty));
        ln!(self, "const {t} *{q} = &{c};");
        (format!("(const char *){q}->p"), format!("{q}->len"))
    }

    pub(super) fn io_prim(&mut self, p: &str, args: &[TE], e: &TE) -> Option<String> {
        if net::PRIMS.contains(&p) {
            return self.net_prim(p, args, e);
        }
        Some(match p {
            "to_float" => {
                let c = self.val(&args[0]);
                let r = self.blank(&e.ty);
                ln!(self, "{r}.tag = !dy_to_float({c}, &{r}.u.v0.a0);");
                r
            }
            "bytes" => {
                let c = self.val(&args[0]);
                let (at, n) = self.span_of(&args[0], &c);
                self.temp(&e.ty, &format!("{{dy_bytes({at}, {n}), {n}, {n}}}"))
            }
            "text" => {
                let c = self.val(&args[0]);
                let (at, n) = self.span_of(&args[0], &c);
                let r = self.blank(&e.ty);
                ln!(self, "if (dy_utf8({at}, {n})) {{ {r}.tag = 0; {r}.u.v0.a0 = (dy_str){{dy_bytes({at}, {n}), {n}, {n}}}; }} else {r}.tag = 1;");
                self.hold(&r, &e.ty);
                r
            }
            "read_file" | "read_bytes" => {
                let c = self.val(&args[0]);
                let (r, o) = (self.blank(&e.ty), self.name());
                ln!(self, "dy_str {o} = {{0}};\n{r}.tag = dy_file_read({c}, {}, &{o});", c_text(p));
                if p == "read_file" {
                    ln!(self, "if ({r}.tag) {r}.u.v1.a0 = {o}; else {r}.u.v0.a0 = {o};");
                } else {
                    let t = self.cty(e.ty.as_result().unwrap().0);
                    ln!(self, "if ({r}.tag) {r}.u.v1.a0 = {o}; else {r}.u.v0.a0 = ({t}){{(uint8_t *){o}.p, {o}.len, {o}.cap}};");
                }
                self.hold(&r, &e.ty);
                r
            }
            "write_file" | "write_bytes" | "append_file" => {
                let v = self.vals(&[&args[0], &args[1]]);
                let (at, n) = self.span_of(&args[1], &v[1]);
                let (r, o) = (self.blank(&e.ty), self.name());
                ln!(self, "dy_str {o} = {{0}};\n{r}.tag = dy_file_write({}, {at}, {n}, {}, &{o});", v[0], c_text(p));
                ln!(self, "if ({r}.tag) {r}.u.v1.a0 = {o}; else {r}.u.v0.a0 = 0;");
                self.hold(&r, &e.ty);
                r
            }
            "file_exists" => {
                let c = self.val(&args[0]);
                self.temp(&Ty::Bool, &format!("dy_file_exists({c})"))
            }
            "written" => {
                let c = self.val(&args[0]);
                self.temp(&Ty::Str, &format!("dy_file_written({c})"))
            }
            "given_file" => {
                let v = self.vals(&[&args[0], &args[1]]);
                let (at, n) = self.span_of(&args[1], &v[1]);
                ln!(self, "dy_file_given({}, {at}, {n});", v[0]);
                "0".into()
            }
            _ => return None,
        })
    }
}
