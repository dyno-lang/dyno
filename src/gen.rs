//! Turns the checked program into C.

use crate::ast::Mode;
use crate::check::{is_place, Checker, Const};
use crate::diag::{Sources, Span};
use crate::hir::*;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

#[derive(Clone)]
struct Drop {
    c: String,
    ty: Ty,
    /// Set for variables that are given away on some path.
    flag: Option<String>,
}

#[derive(Clone, PartialEq)]
enum Kind {
    Plain,
    Loop,
    Within { end: String, label: String },
}

struct Scope {
    kind: Kind,
    drops: Vec<Drop>,
}

pub struct Gen<'a> {
    ck: &'a mut Checker,
    src: &'a Sources,
    names: HashMap<Ty, String>,
    order: Vec<Ty>,
    helpers: Vec<(&'static str, Ty)>,
    asked: HashSet<(&'static str, Ty)>,
    out: String,
    fnames: Vec<String>,
    vars: Vec<Var>,
    ret: Ty,
    scopes: Vec<Scope>,
    n: usize,
}

macro_rules! ln {
    ($g:expr, $($t:tt)*) => { writeln!($g.out, $($t)*).unwrap() };
}

fn c_text(s: &str) -> String {
    let mut o = String::from("\"");
    for b in s.bytes() {
        match b {
            b'"' => o += "\\\"",
            b'\\' => o += "\\\\",
            b'\n' => o += "\\n",
            b'?' => o += "\\?",
            32..=126 => o.push(b as char),
            _ => write!(o, "\\{b:03o}").unwrap(),
        }
    }
    o + "\""
}

fn float(f: f64, single: bool) -> String {
    let s = if single { format!("{:?}f", f as f32) } else { format!("{f:?}") };
    if f.is_sign_negative() { format!("({s})") } else { s }
}

fn int(n: i128, k: IK) -> String {
    if k == INT {
        return if n == i64::MIN as i128 {
            "INT64_MIN".into()
        } else if n < 0 {
            format!("({n}LL)")
        } else {
            format!("{n}LL")
        };
    }
    if k.bits == 64 {
        return format!("{n}ULL");
    }
    format!("(({}){n}LL)", c_int(k))
}

fn c_int(k: IK) -> String {
    format!("{}int{}_t", if k.signed { "" } else { "u" }, k.bits)
}

/// Reading this twice, or a little later, gives the same value as long as
/// nothing else runs in between.
fn pure(e: &TE) -> bool {
    match &e.kind {
        E::Unit | E::Int(_) | E::Float(_) | E::Bool(_) | E::Str(_) | E::Var(_) => true,
        E::Field(a, _) | E::Neg(a) | E::Not(a) | E::Cast(a) | E::Retag(a) => pure(a),
        E::Index(a, b) => pure(a) && pure(b),
        E::Bin(_, a, b) => e.ty != Ty::Str && pure(a) && pure(b),
        E::Prim(p, v) => !matches!(*p, "print" | "panic" | "now" | "sleep" | "push" | "pop" | "clear" | "swap" | "slice" | "check") && v.iter().all(pure),
        _ => false,
    }
}

fn constant(e: &TE) -> bool {
    match &e.kind {
        E::Unit | E::Int(_) | E::Float(_) | E::Bool(_) | E::Str(_) => true,
        E::Retag(x) => constant(x),
        _ => false,
    }
}

fn c_name(i: usize, f: &FnInst) -> String {
    format!("f{i}_{}", if f.test { "test".into() } else { f.name.replace('.', "_") })
}

pub fn generate(ck: &mut Checker, src: &Sources, tests: bool) -> String {
    let mut g = Gen {
        ck,
        src,
        names: HashMap::new(),
        order: vec![],
        helpers: vec![],
        asked: HashSet::new(),
        out: String::new(),
        fnames: vec![],
        vars: vec![],
        ret: Ty::Unit,
        scopes: vec![],
        n: 0,
    };
    let insts = std::mem::take(&mut g.ck.insts);
    g.fnames = insts.iter().enumerate().map(|(i, f)| c_name(i, f)).collect();
    let mut protos = String::new();
    let mut code = String::new();
    for (i, f) in insts.iter().enumerate() {
        let sig = g.signature(i, f);
        writeln!(protos, "{sig};").unwrap();
        g.func(f);
        writeln!(code, "{sig} {{\n{}}}\n", std::mem::take(&mut g.out)).unwrap();
    }
    let mut end = String::new();
    if tests {
        let t: Vec<String> = insts
            .iter()
            .enumerate()
            .filter(|(_, f)| f.test)
            .map(|(i, f)| format!("    {{{}, f{i}_test}},\n", c_text(&f.name)))
            .collect();
        write!(end, "static const dy_test tests[] = {{\n{}    {{0}}\n}};\nint main(void) {{ return dy_run_tests(tests, {}); }}\n", t.concat(), t.len()).unwrap();
    } else if let Some((i, f)) = insts.iter().enumerate().find(|(_, f)| f.name == "main" && !f.test) {
        if let Some((_, e)) = f.ret.as_result() {
            let show = g.show(e, "&b", "r.u.v1.a0", false);
            write!(
                end,
                "int main(void) {{\n    {} r = f{i}_main();\n    if (r.tag == 1) {{\n        dy_str b = {{0}};\n        {show}\n        fflush(stdout);\n        fprintf(stderr, \"error: %.*s\\n\", (int)b.len, b.p);\n        return 1;\n    }}\n    return dy_finish();\n}}\n",
                g.cty(&f.ret)
            )
            .unwrap();
        } else {
            write!(end, "int main(void) {{\n    f{i}_main();\n    return dy_finish();\n}}\n").unwrap();
        }
    }
    let helpers = g.helpers();
    let types = g.types();
    g.ck.insts = insts;
    format!("{types}\n{}\n{protos}\n{}{code}{end}", helpers.0, helpers.1)
}

impl Gen<'_> {
    // ---- types ----

    fn cty(&mut self, t: &Ty) -> String {
        match t {
            Ty::Int(k) => return c_int(*k),
            Ty::F64 | Ty::Qty(_) => return "double".into(),
            Ty::F32 => return "float".into(),
            Ty::Bool => return "bool".into(),
            Ty::Str => return "dy_str".into(),
            Ty::Unit | Ty::Never => return "dy_unit".into(),
            Ty::Range(n) => {
                let b = self.ck.ranges[&**n].base.clone();
                return self.cty(&b);
            }
            _ => {}
        }
        if let Some(n) = self.names.get(t) {
            return n.clone();
        }
        if self.ck.plain_enum(t) {
            return "int32_t".into();
        }
        let n = match t {
            Ty::Named(n, _) => format!("T{}_{n}", self.order.len()),
            Ty::List(_) => format!("L{}", self.order.len()),
            _ => format!("A{}", self.order.len()),
        };
        self.names.insert(t.clone(), n.clone());
        self.order.push(t.clone());
        n
    }

    fn types(&mut self) -> String {
        let mut done = HashSet::new();
        let mut defs = String::new();
        let mut i = 0;
        while i < self.order.len() {
            let t = self.order[i].clone();
            self.define(&t, &mut done, &mut defs);
            i += 1;
        }
        let mut out = String::new();
        for t in &self.order {
            let n = &self.names[t];
            writeln!(out, "typedef struct {n} {n};").unwrap();
        }
        out + &defs
    }

    fn define(&mut self, t: &Ty, done: &mut HashSet<Ty>, defs: &mut String) {
        if !matches!(t, Ty::Named(..) | Ty::List(_) | Ty::Array(..)) || self.ck.plain_enum(t) || !done.insert(t.clone()) {
            return;
        }
        let n = self.cty(t);
        let body = match t {
            Ty::List(x) => format!("{} *p; int64_t len, cap;", self.cty(x)),
            Ty::Array(x, k) => {
                self.define(x, done, defs);
                format!("{} a[{k}];", self.cty(x))
            }
            _ => {
                let fields = self.ck.fields(t).unwrap_or_default();
                let variants = self.ck.variants(t).unwrap_or_default();
                let mut s = String::new();
                for (f, x) in &fields {
                    self.define(x, done, defs);
                    write!(s, "{} f_{f}; ", self.cty(x)).unwrap();
                }
                if !variants.is_empty() {
                    s += "int32_t tag; union { ";
                    for (i, (_, xs)) in variants.iter().enumerate().filter(|v| !v.1 .1.is_empty()) {
                        s += "struct { ";
                        for (j, x) in xs.iter().enumerate() {
                            self.define(x, done, defs);
                            write!(s, "{} a{j}; ", self.cty(x)).unwrap();
                        }
                        write!(s, "}} v{i}; ").unwrap();
                    }
                    s += "} u;";
                }
                s
            }
        };
        writeln!(defs, "struct {n} {{ {body} }};").unwrap();
    }

    fn drops(&mut self, t: &Ty) -> bool {
        self.ck.needs_drop(t)
    }

    // ---- helpers for whole values ----

    fn ask(&mut self, what: &'static str, t: &Ty) -> String {
        let n = self.cty(t);
        if self.asked.insert((what, t.clone())) {
            self.helpers.push((what, t.clone()));
        }
        format!("{what}_{n}")
    }

    fn drop_call(&mut self, t: &Ty, c: &str) -> String {
        match t {
            Ty::Str => format!("dy_str_drop(&{c});"),
            _ => format!("{}(&{c});", self.ask("drop", t)),
        }
    }

    fn copy_call(&mut self, t: &Ty, c: &str) -> String {
        if !self.drops(t) {
            return c.into();
        }
        match t {
            Ty::Str => format!("dy_str_copy(&{c})"),
            _ => format!("{}(&{c})", self.ask("copy", t)),
        }
    }

    fn eq_call(&mut self, t: &Ty, a: &str, b: &str) -> String {
        if *t == Ty::Str {
            return format!("dy_str_eq({a}, {b})");
        }
        if self.ck.is_scalar(t) {
            return format!("({a} == {b})");
        }
        format!("{}(&{a}, &{b})", self.ask("eq", t))
    }

    fn show(&mut self, t: &Ty, b: &str, c: &str, nested: bool) -> String {
        match t {
            Ty::Int(k) if k.signed => format!("dy_show_i({b}, {c});"),
            Ty::Int(_) => format!("dy_show_u({b}, {c});"),
            Ty::F64 => format!("dy_show_float({b}, {c}, false);"),
            Ty::F32 => format!("dy_show_float({b}, {c}, true);"),
            Ty::Qty(d) => format!("dy_show_qty({b}, {c}, {});", c_text(&d.name())),
            Ty::Bool => format!("dy_show_bool({b}, {c});"),
            Ty::Str if nested => format!("dy_show_quoted({b}, {c});"),
            Ty::Str => format!("dy_str_put({b}, {c}.p, {c}.len);"),
            Ty::Unit | Ty::Never => format!("dy_str_put({b}, \"()\", 2);"),
            Ty::Range(n) => {
                let x = self.ck.ranges[&**n].base.clone();
                self.show(&x, b, c, nested)
            }
            _ if self.ck.plain_enum(t) => {
                let v: Vec<String> = self.ck.variants(t).unwrap_or_default().iter().map(|v| c_text(&v.0)).collect();
                format!("{{ static const char *const n_[] = {{{}}}; dy_str_put({b}, n_[{c}], (int64_t)strlen(n_[{c}])); }}", v.join(", "))
            }
            _ => format!("{}({b}, &{c});", self.ask("show", t)),
        }
    }

    fn helpers(&mut self) -> (String, String) {
        let (mut protos, mut code) = (String::new(), String::new());
        let mut i = 0;
        while i < self.helpers.len() {
            let (what, t) = self.helpers[i].clone();
            i += 1;
            let n = self.cty(&t);
            let (sig, body) = match what {
                "drop" => (format!("static void drop_{n}({n} *v)"), self.drop_body(&t)),
                "copy" => (format!("static {n} copy_{n}(const {n} *v)"), self.copy_body(&t, &n)),
                "eq" => (format!("static bool eq_{n}(const {n} *a, const {n} *b)"), self.eq_body(&t)),
                _ => (format!("static void show_{n}(dy_str *b, const {n} *v)"), self.show_body(&t)),
            };
            writeln!(protos, "{sig};").unwrap();
            writeln!(code, "{sig} {{\n{body}}}\n").unwrap();
        }
        (protos, code)
    }

    /// Fields of a struct, or payloads per variant, as C paths.
    fn paths(&mut self, t: &Ty) -> Vec<(Option<usize>, Vec<(String, Ty)>)> {
        let vs = self.ck.variants(t).unwrap_or_default();
        if vs.is_empty() {
            let f = self.ck.fields(t).unwrap_or_default();
            return vec![(None, f.into_iter().map(|(n, t)| (format!("f_{n}"), t)).collect())];
        }
        let path = |i: usize, xs: Vec<Ty>| xs.into_iter().enumerate().map(|(j, t)| (format!("u.v{i}.a{j}"), t)).collect();
        vs.into_iter().enumerate().map(|(i, v)| (Some(i), path(i, v.1))).collect()
    }

    fn drop_body(&mut self, t: &Ty) -> String {
        match t {
            Ty::List(x) => {
                let mut s = String::new();
                if self.drops(x) {
                    let d = self.drop_call(x, "v->p[i]");
                    writeln!(s, "    for (int64_t i = 0; i < v->len; i++) {d}").unwrap();
                }
                s + "    dy_free(v->p);\n"
            }
            Ty::Array(x, n) => {
                let d = self.drop_call(x, "v->a[i]");
                format!("    for (int64_t i = 0; i < {n}; i++) {d}\n")
            }
            _ => {
                let mut s = String::new();
                for (v, ps) in self.paths(t) {
                    let mut line = String::new();
                    for (p, x) in ps {
                        if self.drops(&x) {
                            line += &self.drop_call(&x, &format!("v->{p}"));
                            line.push(' ');
                        }
                    }
                    if !line.is_empty() {
                        match v {
                            Some(i) => writeln!(s, "    if (v->tag == {i}) {{ {line}}}").unwrap(),
                            None => writeln!(s, "    {line}").unwrap(),
                        }
                    }
                }
                s
            }
        }
    }

    fn copy_body(&mut self, t: &Ty, n: &str) -> String {
        match t {
            Ty::List(x) => {
                let c = self.copy_call(x, "v->p[i]");
                let e = self.cty(x);
                format!("    {n} r = {{dy_alloc(v->len, sizeof({e})), v->len, v->len}};\n    for (int64_t i = 0; i < v->len; i++) r.p[i] = {c};\n    return r;\n")
            }
            Ty::Array(x, k) => {
                let c = self.copy_call(x, "v->a[i]");
                format!("    {n} r;\n    for (int64_t i = 0; i < {k}; i++) r.a[i] = {c};\n    return r;\n")
            }
            _ => {
                let mut s = format!("    {n} r = *v;\n");
                for (v, ps) in self.paths(t) {
                    let mut line = String::new();
                    for (p, x) in ps {
                        if self.drops(&x) {
                            let c = self.copy_call(&x, &format!("v->{p}"));
                            write!(line, "r.{p} = {c}; ").unwrap();
                        }
                    }
                    if !line.is_empty() {
                        match v {
                            Some(i) => writeln!(s, "    if (v->tag == {i}) {{ {line}}}").unwrap(),
                            None => writeln!(s, "    {line}").unwrap(),
                        }
                    }
                }
                s + "    return r;\n"
            }
        }
    }

    fn eq_body(&mut self, t: &Ty) -> String {
        match t {
            Ty::List(x) => {
                let c = self.eq_call(x, "a->p[i]", "b->p[i]");
                format!("    if (a->len != b->len) return false;\n    for (int64_t i = 0; i < a->len; i++) if (!{c}) return false;\n    return true;\n")
            }
            Ty::Array(x, n) => {
                let c = self.eq_call(x, "a->a[i]", "b->a[i]");
                format!("    for (int64_t i = 0; i < {n}; i++) if (!{c}) return false;\n    return true;\n")
            }
            _ => {
                let mut s = String::new();
                for (v, ps) in self.paths(t) {
                    let mut c = vec!["true".to_string()];
                    for (p, x) in ps {
                        c.push(self.eq_call(&x, &format!("a->{p}"), &format!("b->{p}")));
                    }
                    let c = c.join(" && ");
                    match v {
                        Some(i) => {
                            if i == 0 {
                                s += "    if (a->tag != b->tag) return false;\n";
                            }
                            writeln!(s, "    if (a->tag == {i}) return {c};").unwrap();
                        }
                        None => writeln!(s, "    return {c};").unwrap(),
                    }
                }
                s + "    return true;\n"
            }
        }
    }

    fn show_body(&mut self, t: &Ty) -> String {
        let put = |s: &str| format!("dy_str_put(b, {}, {});", c_text(s), s.len());
        match t {
            Ty::List(x) => {
                let c = self.show(x, "b", "v->p[i]", true);
                format!("    {}\n    for (int64_t i = 0; i < v->len; i++) {{ if (i) {} {c} }}\n    {}\n", put("["), put(", "), put("]"))
            }
            Ty::Array(x, n) => {
                let c = self.show(x, "b", "v->a[i]", true);
                format!("    {}\n    for (int64_t i = 0; i < {n}; i++) {{ if (i) {} {c} }}\n    {}\n", put("["), put(", "), put("]"))
            }
            Ty::Named(n, _) => {
                let fields = self.ck.fields(t).unwrap_or_default();
                let vs = self.ck.variants(t).unwrap_or_default();
                let mut s = String::new();
                if vs.is_empty() {
                    writeln!(s, "    {}", put(&format!("{n} {{"))).unwrap();
                    for (i, (f, x)) in fields.iter().enumerate() {
                        let c = self.show(x, "b", &format!("v->f_{f}"), true);
                        writeln!(s, "    {} {c}", put(&format!("{} {f}: ", if i > 0 { "," } else { "" }))).unwrap();
                    }
                    writeln!(s, "    (void)v; {}", put(if fields.is_empty() { "}" } else { " }" })).unwrap();
                }
                for (i, (n, xs)) in vs.iter().enumerate() {
                    write!(s, "    if (v->tag == {i}) {{ {}", put(n)).unwrap();
                    for (j, x) in xs.iter().enumerate() {
                        let c = self.show(x, "b", &format!("v->u.v{i}.a{j}"), true);
                        write!(s, " {} {c}", put(if j > 0 { ", " } else { "(" })).unwrap();
                    }
                    writeln!(s, " {} }}", if xs.is_empty() { String::new() } else { put(")") }).unwrap();
                }
                s
            }
            _ => String::new(),
        }
    }

    // ---- functions ----

    fn signature(&mut self, i: usize, f: &FnInst) -> String {
        let mut ps = vec![];
        for (v, m) in &f.params {
            let var = &f.vars[*v];
            let t = self.cty(&var.ty);
            ps.push(match (var.ptr, m) {
                (true, Mode::Mut) => format!("{t} *restrict v{v}_{}", var.name),
                (true, _) => format!("const {t} *v{v}_{}", var.name),
                _ => format!("{t} v{v}_{}", var.name),
            });
        }
        let ps = if ps.is_empty() { "void".into() } else { ps.join(", ") };
        format!("static {} {}({ps})", self.cty(&f.ret), self.fnames[i])
    }

    fn func(&mut self, f: &FnInst) {
        self.vars = f.vars.clone();
        self.ret = f.ret.clone();
        self.n = 0;
        self.push(Kind::Plain);
        for (v, _) in &f.params {
            self.own_var(*v);
        }
        if f.ret == Ty::Unit {
            self.block(&f.body, None);
            self.pop();
            ln!(self, "return 0;");
        } else {
            let t = self.cty(&f.ret);
            ln!(self, "{t} r_;");
            self.block(&f.body, Some("r_"));
            self.pop();
            ln!(self, "return r_;");
        }
    }

    fn var(&self, v: usize) -> String {
        let n = format!("v{v}_{}", self.vars[v].name);
        if self.vars[v].ptr { format!("(*{n})") } else { n }
    }

    /// Starts freeing a variable at the end of its scope.
    fn own_var(&mut self, v: usize) {
        let var = self.vars[v].clone();
        if var.owned && self.drops(&var.ty) {
            let c = self.var(v);
            let flag = var.moved.then(|| format!("live{v}"));
            if let Some(f) = &flag {
                ln!(self, "bool {f} = true;");
            }
            self.scopes.last_mut().unwrap().drops.push(Drop { c, ty: var.ty, flag });
        }
    }

    fn push(&mut self, kind: Kind) {
        self.scopes.push(Scope { kind, drops: vec![] });
    }

    fn pop(&mut self) {
        let s = self.scopes.pop().unwrap();
        self.emit_drops(&s.drops);
    }

    fn emit_drops(&mut self, d: &[Drop]) {
        for d in d.iter().rev() {
            let c = self.drop_call(&d.ty, &d.c);
            match &d.flag {
                Some(f) => ln!(self, "if ({f}) {c}"),
                None => ln!(self, "{c}"),
            }
        }
    }

    /// Frees everything from the innermost scope out to `to`.
    fn unwind(&mut self, to: usize) {
        for i in (to..self.scopes.len()).rev() {
            let d = self.scopes[i].drops.clone();
            self.emit_drops(&d);
        }
    }

    fn name(&mut self) -> String {
        self.n += 1;
        format!("t{}", self.n)
    }

    fn hold(&mut self, c: &str, ty: &Ty) {
        if self.drops(ty) {
            self.scopes.last_mut().unwrap().drops.push(Drop { c: c.into(), ty: ty.clone(), flag: None });
        }
    }

    /// The value now belongs to someone else.
    fn release(&mut self, c: &str) {
        for s in self.scopes.iter_mut().rev() {
            if let Some(i) = s.drops.iter().rposition(|d| d.c == c && d.flag.is_none()) {
                s.drops.remove(i);
                return;
            }
        }
    }

    fn temp(&mut self, ty: &Ty, init: &str) -> String {
        let (n, t) = (self.name(), self.cty(ty));
        ln!(self, "{t} {n} = {init};");
        self.hold(&n, ty);
        n
    }

    fn blank(&mut self, ty: &Ty) -> String {
        let (n, t) = (self.name(), self.cty(ty));
        ln!(self, "{t} {n};");
        n
    }

    fn own(&mut self, e: &TE) -> String {
        let c = self.val(e);
        if self.drops(&e.ty) {
            self.release(&c);
        }
        c
    }

    fn loc(&self, s: Span) -> String {
        c_text(&self.src.loc(s))
    }

    fn block(&mut self, b: &HB, dest: Option<&str>) {
        self.push(Kind::Plain);
        for s in &b.stmts {
            self.stmt(s);
        }
        if let Some(t) = &b.tail {
            match dest {
                Some(d) if t.ty != Ty::Never => {
                    let c = self.own(t);
                    ln!(self, "{d} = {c};");
                }
                _ => {
                    self.val(t);
                }
            }
        }
        self.pop();
    }

    /// Leaves the block if a time limit around it has passed.
    fn checkpoint(&mut self) {
        for i in 0..self.scopes.len() {
            if let Kind::Within { end, label } = self.scopes[i].kind.clone() {
                ln!(self, "if (dy_now() >= {end}) {{");
                self.unwind(i);
                ln!(self, "goto {label};\n}}");
            }
        }
    }

    fn sleep(&mut self, d: &str) {
        let mut d = d.to_string();
        let ends: Vec<String> = self.scopes.iter().filter_map(|s| if let Kind::Within { end, .. } = &s.kind { Some(end.clone()) } else { None }).collect();
        for e in &ends {
            d = format!("dy_min_f64({d}, {e} - dy_now())");
        }
        ln!(self, "dy_sleep({d});");
        self.checkpoint();
    }

    fn stmt(&mut self, s: &HS) {
        let mark = self.scopes.last().unwrap().drops.len();
        match s {
            HS::Let(v, e) => {
                let t = self.cty(&self.vars[*v].ty.clone());
                let c = self.own(e);
                let n = self.var(*v);
                if e.ty == Ty::Never {
                    ln!(self, "{t} {n};");
                } else {
                    ln!(self, "{t} {n} = {c};");
                }
                self.end_stmt(mark);
                self.own_var(*v);
                return;
            }
            HS::Assign(p, op, e) => self.assign(p, *op, e),
            HS::While(c, b) => {
                ln!(self, "for (;;) {{");
                self.push(Kind::Loop);
                self.checkpoint();
                if !matches!(c.kind, E::Bool(true)) {
                    let mut v = self.val(c);
                    if !self.scopes.last().unwrap().drops.is_empty() {
                        v = self.temp(&Ty::Bool, &v);
                        self.end_stmt(0);
                    }
                    ln!(self, "if (!{v}) break;");
                }
                self.block(b, None);
                self.pop();
                ln!(self, "}}");
            }
            HS::ForRange(v, a, b, closed, body) => {
                let t = self.cty(&a.ty);
                let c = self.vals(&[a, b]);
                let lo = self.temp(&a.ty, &c[0]);
                let hi = self.temp(&b.ty, &c[1]);
                let n = self.var(*v);
                if *closed {
                    let Ty::Int(k) = a.ty else { unreachable!() };
                    let l = self.loc(b.span);
                    ln!(self, "if ({hi} == {}) dy_panic({l}, \"a loop can't end at the largest number of its type\");", int(k.max(), k));
                }
                ln!(self, "for ({t} {n} = {lo}; {n} {} {hi}; {n}++) {{", if *closed { "<=" } else { "<" });
                self.push(Kind::Loop);
                self.checkpoint();
                self.block(body, None);
                self.pop();
                ln!(self, "}}");
            }
            HS::ForItems(v, e, body) => {
                let x = match &e.ty {
                    Ty::List(x) | Ty::Array(x, _) => (**x).clone(),
                    _ => unreachable!(),
                };
                let c = self.val(e);
                let t = self.cty(&x);
                let var = self.vars[*v].clone();
                let (p, i) = (self.name(), self.name());
                let len = match &e.ty {
                    Ty::Array(_, n) => {
                        ln!(self, "{t} *{p} = ({t} *){c}.a;");
                        n.to_string()
                    }
                    _ => {
                        ln!(self, "{t} *{p} = {c}.p;");
                        let c = format!("{c}.len");
                        self.temp(&Ty::Int(INT), &c)
                    }
                };
                ln!(self, "for (int64_t {i} = 0; {i} < {len}; {i}++) {{");
                self.push(Kind::Loop);
                self.checkpoint();
                if var.ptr {
                    ln!(self, "{t} *v{v}_{} = &{p}[{i}];", var.name);
                } else {
                    ln!(self, "{t} v{v}_{} = {p}[{i}];", var.name);
                }
                self.block(body, None);
                self.pop();
                ln!(self, "}}");
            }
            HS::Every(p, b) => {
                let c = self.val(p);
                let per = self.temp(&Ty::F64, &c);
                let l = self.loc(p.span);
                ln!(self, "if (!({per} > 0)) dy_panic({l}, \"the period has to be longer than zero\");");
                let next = self.temp(&Ty::F64, "dy_now()");
                let first = self.name();
                ln!(self, "for (bool {first} = true;; {first} = false) {{");
                self.push(Kind::Loop);
                ln!(self, "if (!{first}) {{");
                ln!(self, "double now = dy_now();\n{next} += {per};\nif ({next} < now) {next} = now;");
                self.sleep(&format!("{next} - now"));
                ln!(self, "}}");
                self.checkpoint();
                self.block(b, None);
                self.pop();
                ln!(self, "}}");
            }
            HS::Assert(c) => {
                let l = self.loc(c.span);
                let text = &self.src.files[c.span.file as usize].1[c.span.lo as usize..c.span.hi as usize];
                let text = c_text(text);
                match &c.kind {
                    E::Bin(op, a, b) if !matches!(*op, "&&" | "||") => {
                        let v = self.vals(&[a, b]);
                        let (x, y) = (self.steady(a, &v[0]), self.steady(b, &v[1]));
                        let ok = self.compare(op, &a.ty, &x, &y);
                        let (s, t) = (self.show(&a.ty, "&l_", &x, true), self.show(&b.ty, "&r_", &y, true));
                        ln!(self, "if (!{ok}) {{ dy_str l_ = {{0}}, r_ = {{0}}; {s} {t} dy_assert_fail({l}, {text}, &l_, &r_); }}");
                    }
                    _ => {
                        let v = self.val(c);
                        ln!(self, "if (!{v}) dy_assert_fail({l}, {text}, 0, 0);");
                    }
                }
            }
            HS::Expr(e) => {
                self.val(e);
            }
        }
        self.end_stmt(mark);
    }

    fn end_stmt(&mut self, mark: usize) {
        let d = self.scopes.last_mut().unwrap().drops.split_off(mark);
        self.emit_drops(&d);
    }

    /// Gives a value a name, so that it can be used twice.
    fn steady(&mut self, e: &TE, c: &str) -> String {
        if self.ck.is_scalar(&e.ty) {
            return self.temp(&e.ty, c);
        }
        if e.ty == Ty::Str {
            let n = self.name();
            ln!(self, "dy_str {n} = {c};");
            return n;
        }
        c.into()
    }

    fn assign(&mut self, p: &TE, op: Option<&'static str>, e: &TE) {
        let Some(op) = op else {
            let v = self.own(e);
            if let E::Var(i) = p.kind {
                let c = self.var(i);
                if self.drops(&p.ty) {
                    let var = &self.vars[i];
                    let flag = (var.owned && var.moved).then(|| format!("live{i}"));
                    let d = self.drop_call(&p.ty, &c);
                    match &flag {
                        Some(f) => ln!(self, "if ({f}) {d}\n{f} = true;"),
                        None => ln!(self, "{d}"),
                    }
                }
                ln!(self, "{c} = {v};");
                return;
            }
            let c = self.val(p);
            if self.drops(&p.ty) {
                let (t, q) = (self.cty(&p.ty), self.name());
                ln!(self, "{t} *{q} = &{c};");
                let d = self.drop_call(&p.ty, &format!("(*{q})"));
                ln!(self, "{d}\n*{q} = {v};");
            } else {
                ln!(self, "{c} = {v};");
            }
            return;
        };
        let v = self.val(e);
        let v = if pure(p) || constant(e) { v } else { self.steady(e, &v) };
        let c = self.val(p);
        if p.ty == Ty::Str {
            let q = self.name();
            ln!(self, "dy_str {q} = {v};\ndy_str_put(&{c}, {q}.p, {q}.len);");
            return;
        }
        if let E::Var(_) = p.kind {
            let r = self.math(op, &p.ty, &c, &v, p.span);
            ln!(self, "{c} = {r};");
            return;
        }
        let (t, q) = (self.cty(&p.ty), self.name());
        ln!(self, "{t} *{q} = &{c};");
        let r = self.math(op, &p.ty, &format!("*{q}"), &v, p.span);
        ln!(self, "*{q} = {r};");
    }

    // ---- expressions ----

    /// Evaluates values from left to right. C doesn't promise that order, so
    /// a value is stored first if a later one could change it.
    fn vals(&mut self, es: &[&TE]) -> Vec<String> {
        let mut out = vec![];
        for (i, e) in es.iter().enumerate() {
            let c = self.val(e);
            let quiet = es[i + 1..].iter().all(|e| pure(e));
            if quiet || constant(e) || self.drops(&e.ty) {
                out.push(c);
            } else {
                out.push(self.temp(&e.ty, &c));
            }
        }
        out
    }

    fn suffix(&self, t: &Ty) -> String {
        match t {
            Ty::Int(k) => format!("{}{}", if k.signed { "i" } else { "u" }, k.bits),
            Ty::F32 => "f32".into(),
            Ty::Range(n) => self.suffix(&self.ck.ranges[&**n].base),
            _ => "f64".into(),
        }
    }

    fn math(&mut self, op: &str, t: &Ty, a: &str, b: &str, span: Span) -> String {
        if t.is_float() {
            return match op {
                "%" if *t == Ty::F32 => format!("fmodf({a}, {b})"),
                "%" => format!("fmod({a}, {b})"),
                _ => format!("({a} {op} {b})"),
            };
        }
        let f = match op {
            "+" => "add",
            "-" => "sub",
            "*" => "mul",
            "/" => "div",
            "%" => "rem",
            "<<" => "shl",
            ">>" => "shr",
            _ => {
                let c = self.cty(t);
                return format!("(({c})({a} {op} {b}))");
            }
        };
        format!("dy_{f}_{}({a}, {b}, {})", self.suffix(t), self.loc(span))
    }

    fn compare(&mut self, op: &str, t: &Ty, a: &str, b: &str) -> String {
        match op {
            "==" => self.eq_call(t, a, b),
            "!=" => format!("(!{})", self.eq_call(t, a, b)),
            _ if *t == Ty::Str => format!("(dy_str_cmp({a}, {b}) {op} 0)"),
            _ => format!("({a} {op} {b})"),
        }
    }

    fn bound(&self, c: Const, t: &Ty) -> String {
        match (c, t) {
            (Const::I(n), Ty::Int(k)) => int(n, *k),
            (Const::F(f), t) => float(f, *t == Ty::F32),
            _ => unreachable!(),
        }
    }

    /// Writes the code for a value and returns a C expression for it. A value
    /// that isn't a number, text or list is always returned as a variable.
    fn val(&mut self, e: &TE) -> String {
        match &e.kind {
            E::Unit => "0".into(),
            E::Int(n) => match &e.ty {
                Ty::Int(k) => int(*n, *k),
                _ => n.to_string(),
            },
            E::Float(f) => float(*f, e.ty == Ty::F32),
            E::Bool(b) => b.to_string(),
            E::Str(s) => format!("DY_LIT({}, {})", c_text(s), s.len()),
            E::Interp(parts) => {
                let t = self.temp(&Ty::Str, "{0}");
                for p in parts {
                    match p {
                        HPart::Text(s) => ln!(self, "dy_str_put(&{t}, {}, {});", c_text(s), s.len()),
                        HPart::Value(v) => {
                            let c = self.val(v);
                            let c = if self.ck.is_scalar(&v.ty) || v.ty == Ty::Str { self.steady(v, &c) } else { c };
                            let s = self.show(&v.ty, &format!("&{t}"), &c, false);
                            ln!(self, "{s}");
                        }
                    }
                }
                t
            }
            E::Var(v) => self.var(*v),
            E::Field(b, n) => {
                let c = self.val(b);
                format!("{c}.f_{n}")
            }
            E::Index(b, i) => {
                let c = self.val(b);
                let i2 = self.val(i);
                let loc = self.loc(i.span);
                match &b.ty {
                    Ty::Array(_, n) => match i.kind {
                        E::Int(k) => format!("{c}.a[{k}]"),
                        _ => format!("{c}.a[dy_ix({i2}, {n}, {loc})]"),
                    },
                    _ => format!("{c}.p[dy_ix({i2}, {c}.len, {loc})]"),
                }
            }
            E::Move(v) => {
                let c = self.var(*v);
                let t = self.temp(&e.ty, &c);
                ln!(self, "live{v} = false;");
                t
            }
            E::Copy(x) => {
                let c = self.val(x);
                let c = self.copy_call(&x.ty, &c);
                self.temp(&e.ty, &c)
            }
            E::Neg(x) => {
                let c = self.val(x);
                match &e.ty {
                    Ty::Int(k) => format!("dy_sub_{}(0, {c}, {})", self.suffix(&Ty::Int(*k)), self.loc(e.span)),
                    _ => format!("(-{c})"),
                }
            }
            E::Not(x) => {
                let c = self.val(x);
                format!("(!{c})")
            }
            E::Bin(op @ ("&&" | "||"), a, b) => {
                if pure(b) {
                    let (a, b) = (self.val(a), self.val(b));
                    return format!("({a} {op} {b})");
                }
                let a = self.val(a);
                let r = self.temp(&Ty::Bool, &a);
                ln!(self, "if ({}{r}) {{", if *op == "&&" { "" } else { "!" });
                self.push(Kind::Plain);
                let b = self.val(b);
                ln!(self, "{r} = {b};");
                self.pop();
                ln!(self, "}}");
                r
            }
            E::Bin(op, a, b) => {
                let v = self.vals(&[a, b]);
                if matches!(*op, "==" | "!=" | "<" | ">" | "<=" | ">=") {
                    return self.compare(op, &a.ty, &v[0], &v[1]);
                }
                if e.ty == Ty::Str {
                    return self.temp(&Ty::Str, &format!("dy_str_join({}, {})", v[0], v[1]));
                }
                self.math(op, &e.ty, &v[0], &v[1], e.span)
            }
            E::Call(i, args) => self.call(*i, args, e),
            E::Prim(p, args) => self.prim(p, args, e),
            E::New(fields) => {
                let es: Vec<&TE> = fields.iter().map(|f| &f.1).collect();
                let v = self.vals(&es);
                let t = self.blank(&e.ty);
                for ((n, x), c) in fields.iter().zip(&v) {
                    self.put(&format!("{t}.f_{n}"), x, c);
                }
                self.hold(&t, &e.ty);
                t
            }
            E::Variant(i, args) => {
                if self.ck.plain_enum(&e.ty) {
                    return format!("((int32_t){i})");
                }
                let es: Vec<&TE> = args.iter().collect();
                let v = self.vals(&es);
                let t = self.blank(&e.ty);
                ln!(self, "{t}.tag = {i};");
                for (j, (x, c)) in args.iter().zip(&v).enumerate() {
                    self.put(&format!("{t}.u.v{i}.a{j}"), x, c);
                }
                self.hold(&t, &e.ty);
                t
            }
            E::List(items) => {
                let es: Vec<&TE> = items.iter().collect();
                let v = self.vals(&es);
                let at = if let Ty::List(x) = &e.ty {
                    if items.is_empty() {
                        return self.temp(&e.ty, "{0}");
                    }
                    let (n, c) = (items.len(), self.cty(x));
                    (self.temp(&e.ty, &format!("{{dy_alloc({n}, sizeof({c})), {n}, {n}}}")), "p")
                } else {
                    (self.blank(&e.ty), "a")
                };
                let (t, f) = at;
                for (i, (x, c)) in items.iter().zip(&v).enumerate() {
                    self.put(&format!("{t}.{f}[{i}]"), x, c);
                }
                if f == "a" {
                    self.hold(&t, &e.ty);
                }
                t
            }
            E::Repeat(x, n) => {
                let v = self.vals(&[x, n]);
                if let Ty::Array(_, k) = &e.ty {
                    let t = self.blank(&e.ty);
                    let x = self.temp(&x.ty, &v[0]);
                    ln!(self, "for (int64_t i = 0; i < {k}; i++) {t}.a[i] = {x};");
                    return t;
                }
                let (n2, l) = (self.temp(&Ty::Int(INT), &v[1]), self.loc(n.span));
                ln!(self, "if ({n2} < 0) dy_panic({l}, \"a list can't have less than zero items\");");
                let ct = self.cty(&x.ty);
                let x2 = if self.drops(&x.ty) { self.steady(x, &v[0]) } else { self.temp(&x.ty, &v[0]) };
                let c = self.copy_call(&x.ty, &x2);
                if constant(x) && matches!(x.kind, E::Int(0) | E::Bool(false)) || matches!(x.kind, E::Float(f) if f.to_bits() == 0) {
                    // zeroed pages come from the system for free
                    return self.temp(&e.ty, &format!("{{dy_zeroed({n2}, sizeof({ct})), {n2}, {n2}}}"));
                }
                let t = self.temp(&e.ty, &format!("{{dy_alloc({n2}, sizeof({ct})), {n2}, {n2}}}"));
                ln!(self, "for (int64_t i = 0; i < {n2}; i++) {t}.p[i] = {c};");
                t
            }
            E::If(c, a, b) => {
                let c = self.val(c);
                let r = self.result(&e.ty);
                ln!(self, "if ({c}) {{");
                self.block(a, r.as_deref());
                ln!(self, "}} else {{");
                self.block(b, r.as_deref());
                ln!(self, "}}");
                self.done(r, &e.ty)
            }
            E::Block(b) => {
                let r = self.result(&e.ty);
                ln!(self, "{{");
                self.block(b, r.as_deref());
                ln!(self, "}}");
                self.done(r, &e.ty)
            }
            E::Match(x, owned, arms) => {
                let s = if *owned {
                    let c = self.own(x);
                    let (n, t) = (self.name(), self.cty(&x.ty));
                    ln!(self, "{t} {n} = {c};");
                    n
                } else if is_place(x) && !self.ck.is_scalar(&x.ty) {
                    let c = self.val(x);
                    let (n, t) = (self.name(), self.cty(&x.ty));
                    ln!(self, "const {t} *{n} = &{c};");
                    format!("(*{n})")
                } else {
                    let c = self.val(x);
                    self.temp(&x.ty, &c)
                };
                let r = self.result(&e.ty);
                for (i, (p, b)) in arms.iter().enumerate() {
                    let cond = if i + 1 == arms.len() { None } else { self.test(p, &s, &x.ty) };
                    match cond {
                        Some(c) => ln!(self, "{}if ({c}) {{", if i > 0 { "} else " } else { "" }),
                        None => ln!(self, "{}", if i > 0 { "} else {" } else { "{" }),
                    }
                    self.push(Kind::Plain);
                    self.bind(p, &s, &x.ty, *owned);
                    self.block(b, r.as_deref());
                    self.pop();
                }
                ln!(self, "}}");
                self.done(r, &e.ty)
            }
            E::Within(d, a, b) => {
                let d = self.val(d);
                let end = self.temp(&Ty::F64, &format!("dy_now() + {d}"));
                let r = self.result(&e.ty);
                let id = self.name();
                self.push(Kind::Within { end, label: format!("late_{id}") });
                ln!(self, "{{");
                self.block(a, r.as_deref());
                ln!(self, "}}");
                self.pop();
                ln!(self, "goto done_{id};\nlate_{id}:;\n{{");
                self.block(b, r.as_deref());
                ln!(self, "}}\ndone_{id}:;");
                self.done(r, &e.ty)
            }
            E::Try(x) => {
                let s = self.own(x);
                let back = self.ret.clone();
                let rt = self.cty(&back);
                ln!(self, "if ({s}.tag == 1) {{\n{rt} e_;\ne_.tag = 1;");
                if x.ty.as_result().is_some() {
                    ln!(self, "e_.u.v1.a0 = {s}.u.v1.a0;");
                }
                self.unwind(0);
                ln!(self, "return e_;\n}}");
                self.temp(&e.ty, &format!("{s}.u.v0.a0"))
            }
            E::Else(x, b) => {
                let s = self.own(x);
                let r = self.blank(&e.ty);
                ln!(self, "if ({s}.tag == 0) {{\n{r} = {s}.u.v0.a0;\n}} else {{");
                if let Some((_, et)) = x.ty.as_result() {
                    if self.drops(et) {
                        let c = self.drop_call(et, &format!("{s}.u.v1.a0"));
                        ln!(self, "{c}");
                    }
                }
                self.block(b, if e.ty == Ty::Unit { None } else { Some(&r) });
                ln!(self, "}}");
                self.hold(&r, &e.ty);
                r
            }
            E::Cast(x) => {
                let c = self.val(x);
                let t = self.cty(&e.ty);
                let l = self.loc(e.span);
                match (&x.ty, &e.ty) {
                    (Ty::Int(a), Ty::Int(b)) if b.min() <= a.min() && b.max() >= a.max() => format!("(({t}){c})"),
                    (Ty::Int(a), Ty::Int(b)) if a.signed => format!("(({t})dy_fit_i({c}, {}, {}ULL, {l}))", int(b.min(), INT), b.max()),
                    (Ty::Int(_), Ty::Int(b)) => format!("(({t})dy_fit_u({c}, {}ULL, {l}))", b.max()),
                    (Ty::F64 | Ty::F32, Ty::Int(b)) => format!("(({t})dy_fit_f({c}, {}, {}, {l}))", float(b.min() as f64, false), float(if b.bits == 64 { b.max() as f64 - 1.0 } else { b.max() as f64 }, false)),
                    _ => format!("(({t}){c})"),
                }
            }
            E::Retag(x) => self.val(x),
            E::Return(x) => {
                let c = self.own(x);
                if self.ret == Ty::Unit {
                    self.unwind(0);
                    ln!(self, "return 0;");
                } else {
                    let t = self.cty(&self.ret.clone());
                    let n = self.name();
                    ln!(self, "{t} {n} = {c};");
                    self.unwind(0);
                    ln!(self, "return {n};");
                }
                "0".into()
            }
            E::Break | E::Continue => {
                let i = self.scopes.iter().rposition(|s| s.kind == Kind::Loop).unwrap();
                self.unwind(i);
                ln!(self, "{};", if matches!(e.kind, E::Break) { "break" } else { "continue" });
                "0".into()
            }
        }
    }

    fn put(&mut self, to: &str, x: &TE, c: &str) {
        if self.drops(&x.ty) {
            self.release(c);
        }
        ln!(self, "{to} = {c};");
    }

    fn result(&mut self, t: &Ty) -> Option<String> {
        (!matches!(t, Ty::Unit | Ty::Never)).then(|| self.blank(t))
    }

    fn done(&mut self, r: Option<String>, t: &Ty) -> String {
        match r {
            Some(r) => {
                self.hold(&r, t);
                r
            }
            None => "0".into(),
        }
    }

    fn call(&mut self, i: usize, args: &[(Mode, TE)], e: &TE) -> String {
        let mut v = vec![];
        for (k, (m, a)) in args.iter().enumerate() {
            let c = self.val(a);
            let by_ref = *m == Mode::Mut || (*m == Mode::Borrow && !self.ck.by_value(&a.ty));
            if by_ref {
                // hold on to the place, later arguments can't move it
                if pure(a) && args[k + 1..].iter().all(|x| pure(&x.1)) {
                    v.push(format!("&{c}"));
                } else {
                    let (n, t) = (self.name(), self.cty(&a.ty));
                    ln!(self, "{t} *{n} = ({t} *)&{c};");
                    v.push(n);
                }
            } else if constant(a) || self.drops(&a.ty) || args[k + 1..].iter().all(|x| pure(&x.1)) {
                v.push(c);
            } else {
                v.push(self.temp(&a.ty, &c));
            }
        }
        for ((m, a), c) in args.iter().zip(&v) {
            if *m == Mode::Own && self.drops(&a.ty) {
                self.release(c);
            }
        }
        let c = format!("{}({})", self.fnames[i], v.join(", "));
        if e.ty == Ty::Unit {
            ln!(self, "{c};");
            return "0".into();
        }
        self.temp(&e.ty, &c)
    }

    fn prim(&mut self, p: &str, args: &[TE], e: &TE) -> String {
        let l = self.loc(e.span);
        match p {
            "print" => {
                let c = self.val(&args[0]);
                if args[0].ty == Ty::Str {
                    ln!(self, "dy_print_str({c});");
                } else {
                    let c = self.steady(&args[0], &c);
                    let b = self.temp(&Ty::Str, "{0}");
                    let s = self.show(&args[0].ty, &format!("&{b}"), &c, false);
                    ln!(self, "{s}\ndy_print_str({b});");
                }
                "0".into()
            }
            "panic" => {
                let c = self.val(&args[0]);
                ln!(self, "dy_panic_str({l}, {c});");
                "0".into()
            }
            "now" => self.temp(&Ty::F64, "dy_now()"),
            "sleep" => {
                let c = self.val(&args[0]);
                self.sleep(&c);
                "0".into()
            }
            "push" | "pop" | "clear" | "swap" => {
                let c = self.val(&args[0]);
                let (q, t) = (self.name(), self.cty(&args[0].ty));
                ln!(self, "{t} *{q} = &{c};");
                let Some(x) = (match &args[0].ty {
                    Ty::List(x) | Ty::Array(x, _) => Some((**x).clone()),
                    _ => None,
                }) else {
                    unreachable!()
                };
                match p {
                    "push" => {
                        let v = self.own(&args[1]);
                        ln!(self, "if ({q}->len == {q}->cap) {q}->p = dy_grow({q}->p, &{q}->cap, sizeof(*{q}->p));");
                        ln!(self, "{q}->p[{q}->len++] = {v};");
                        "0".into()
                    }
                    "pop" => {
                        let r = self.blank(&e.ty);
                        ln!(self, "if ({q}->len) {{ {r}.tag = 0; {r}.u.v0.a0 = {q}->p[--{q}->len]; }} else {r}.tag = 1;");
                        self.hold(&r, &e.ty);
                        r
                    }
                    "clear" => {
                        if self.drops(&x) {
                            let d = self.drop_call(&x, &format!("{q}->p[i]"));
                            ln!(self, "for (int64_t i = 0; i < {q}->len; i++) {d}");
                        }
                        ln!(self, "{q}->len = 0;");
                        "0".into()
                    }
                    _ => {
                        let v = self.vals(&[&args[1], &args[2]]);
                        let (n, f) = match &args[0].ty {
                            Ty::Array(_, n) => (n.to_string(), "a"),
                            _ => (format!("{q}->len"), "p"),
                        };
                        let int = Ty::Int(INT);
                        let i = self.temp(&int, &format!("dy_ix({}, {n}, {l})", v[0]));
                        let j = self.temp(&int, &format!("dy_ix({}, {n}, {l})", v[1]));
                        let t = self.cty(&x);
                        ln!(self, "{{ {t} s_ = {q}->{f}[{i}]; {q}->{f}[{i}] = {q}->{f}[{j}]; {q}->{f}[{j}] = s_; }}");
                        "0".into()
                    }
                }
            }
            "len" => {
                let c = self.val(&args[0]);
                format!("{c}.len")
            }
            "byte" => {
                let v = self.vals(&[&args[0], &args[1]]);
                format!("((uint8_t){}.p[dy_ix({}, {}.len, {l})])", v[0], v[1], v[0])
            }
            "slice" => {
                let v = self.vals(&[&args[0], &args[1], &args[2]]);
                self.temp(&Ty::Str, &format!("dy_str_slice({}, {}, {}, {l})", v[0], v[1], v[2]))
            }
            "clamp" | "check" | "in_range" => {
                let t = if p == "check" { e.ty.as_option().unwrap().clone() } else { e.ty.clone() };
                let Ty::Range(n) = &t else { unreachable!() };
                let r = self.ck.ranges[&**n].clone();
                let (lo, hi, k) = (self.bound(r.lo, &r.base), self.bound(r.hi, &r.base), self.suffix(&r.base));
                let c = self.val(&args[0]);
                if p == "check" {
                    let c = self.temp(&r.base, &c);
                    let o = self.blank(&e.ty);
                    ln!(self, "{o}.tag = !dy_inside_{k}({c}, {lo}, {hi});\n{o}.u.v0.a0 = {c};");
                    return o;
                }
                format!("dy_{p}_{k}({c}, {lo}, {hi}, {l})")
            }
            "abs" => {
                let c = self.val(&args[0]);
                match &e.ty {
                    Ty::Int(k) if !k.signed => c,
                    Ty::Int(_) => {
                        let k = self.suffix(&e.ty);
                        format!("dy_max_{k}({c}, dy_sub_{k}(0, {c}, {l}))")
                    }
                    Ty::F32 => format!("fabsf({c})"),
                    _ => format!("fabs({c})"),
                }
            }
            "min" | "max" => {
                let v = self.vals(&[&args[0], &args[1]]);
                format!("dy_{p}_{}({}, {})", self.suffix(&e.ty), v[0], v[1])
            }
            _ => {
                let es: Vec<&TE> = args.iter().collect();
                let v = self.vals(&es);
                format!("{p}({})", v.join(", "))
            }
        }
    }

    // ---- patterns ----

    fn test(&mut self, p: &HP, s: &str, t: &Ty) -> Option<String> {
        match p {
            HP::Wild | HP::Bind(_) => None,
            HP::Int(a, b) => {
                let base = if let Ty::Range(n) = t { self.ck.ranges[&**n].base.clone() } else { t.clone() };
                let Ty::Int(k) = base else { unreachable!() };
                // a pattern may lie outside the type, so stay inside it
                let (lo, hi) = ((*a).max(k.min()), (*b).min(k.max()));
                Some(if lo > hi {
                    "false".into()
                } else if lo == hi {
                    format!("{s} == {}", int(lo, k))
                } else {
                    format!("({s} >= {} && {s} <= {})", int(lo, k), int(hi, k))
                })
            }
            HP::Bool(b) => Some(if *b { s.into() } else { format!("!{s}") }),
            HP::Str(x) => Some(format!("dy_str_eq({s}, DY_LIT({}, {}))", c_text(x), x.len())),
            HP::Or(v) => {
                let mut c = vec![];
                for p in v {
                    c.push(self.test(p, s, t)?);
                }
                Some(format!("({})", c.join(" || ")))
            }
            HP::Variant(i, subs) => {
                if self.ck.plain_enum(t) {
                    return Some(format!("{s} == {i}"));
                }
                let tys = self.ck.variants(t).unwrap_or_default()[*i].1.clone();
                let mut c = vec![format!("{s}.tag == {i}")];
                for (j, (p, t)) in subs.iter().zip(&tys).enumerate() {
                    c.extend(self.test(p, &format!("{s}.u.v{i}.a{j}"), t));
                }
                Some(format!("({})", c.join(" && ")))
            }
        }
    }

    /// Names the parts of a matched value. When the match owns the value, the
    /// parts without a name are freed here.
    fn bind(&mut self, p: &HP, s: &str, t: &Ty, owned: bool) {
        match p {
            HP::Bind(v) => {
                let c = self.cty(t);
                let var = self.vars[*v].clone();
                let n = format!("v{v}_{}", var.name);
                if var.ptr {
                    ln!(self, "const {c} *{n} = &{s};");
                } else {
                    ln!(self, "{c} {n} = {s};");
                    self.own_var(*v);
                }
            }
            HP::Variant(i, subs) if !subs.is_empty() => {
                let tys = self.ck.variants(t).unwrap_or_default()[*i].1.clone();
                for (j, (p, t)) in subs.iter().zip(&tys).enumerate() {
                    self.bind(p, &format!("{s}.u.v{i}.a{j}"), t, owned);
                }
            }
            HP::Variant(..) => {}
            _ => {
                if owned && self.drops(t) {
                    let c = self.drop_call(t, s);
                    ln!(self, "{c}");
                }
            }
        }
    }
}
