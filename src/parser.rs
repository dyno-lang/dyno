use crate::ast::*;
use crate::diag::*;
use crate::lexer::*;
use crate::units::{self, Dim};
use std::collections::{HashMap, HashSet};

pub const KEYWORDS: &[&str] = &[
    "fn", "let", "var", "const", "struct", "enum", "type", "machine", "test", "if", "else", "match", "while", "for",
    "in", "return", "break", "continue", "true", "false", "mut", "own", "within", "every", "to", "assert", "use",
    "unit", "fail",
];

/// How deep a program can be nested. Everything after the parser goes down the
/// tree by calling itself. A sum of 600 numbers in one line, two steps for each,
/// still has to fit: it runs in a browser, though clang breaks on its C code.
const MOST: u32 = 1280;

pub struct Units(pub HashMap<String, (Dim, f64)>);

pub const SECONDS: Dim = Dim([0, 0, 1, 0, 0, 0]);

impl Default for Units {
    fn default() -> Self {
        Units(units::builtin().into_iter().map(|(n, d, k)| (n.to_string(), (d, k))).collect())
    }
}

pub struct Parser<'a> {
    src: &'a str,
    file: u32,
    toks: Vec<Token>,
    p: usize,
    units: &'a mut Units,
    generics: HashSet<String>,
    /// Struct literals are off inside `if`, `while`, `for` and `match` heads.
    no_struct: bool,
    /// Newlines do not end an expression inside `(` and `[`.
    depth: u32,
    /// `given` is only allowed in the body of a test.
    in_test: bool,
    /// Functions that statements made: how a reading changes, for `changing by`.
    made: Vec<Func>,
    /// Motors and sensors with parameters, and where in the functions they stand.
    raw: Vec<(usize, Raw)>,
    wires: Vec<Wire>,
    /// Units read tight behind `/` or `*`, until the expression they are in is made.
    tight: Vec<(String, Span)>,
    done: Vec<(Span, String, Span)>,
    pub uses: Vec<(String, Span)>,
    /// How deep the place is that is being read, and how deep what was read
    /// in it so far goes down from there.
    above: u32,
    below: u32,
}

impl<'a> Parser<'a> {
    pub fn new(src: &'a str, file: u32, units: &'a mut Units) -> Res<Self> {
        let toks = lex(src, file, 0, src.len() as u32)?;
        let generics = HashSet::new();
        Ok(Parser { src, file, toks, p: 0, units, generics, no_struct: false, depth: 0, in_test: false, made: vec![], raw: vec![], wires: vec![], tight: vec![], done: vec![], uses: vec![], above: 0, below: 0 })
    }

    /// Reads something that stands one step further in.
    fn deeper<T>(&mut self, f: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        self.above += 1;
        let before = std::mem::replace(&mut self.below, 0);
        self.grow(0)?;
        let r = f(self)?;
        self.above -= 1;
        self.grow(1)?;
        self.below = self.below.max(before);
        Ok(r)
    }

    /// What was just read goes into something around it, as `a + b` does into
    /// `a + b + c`.
    fn grow(&mut self, by: u32) -> Res<()> {
        self.below += by;
        if self.above + self.below > MOST {
            return err_hint("D099", self.span(), "this is nested too deeply", "give a part of it a name with `let`, or move it into a function. A long `else if` can be a `match`, and a long sum a loop");
        }
        Ok(())
    }

    fn tok(&self) -> &Tok {
        &self.toks[self.p].tok
    }
    fn span(&self) -> Span {
        self.toks[self.p].span
    }
    fn prev(&self) -> Span {
        self.toks[self.p.saturating_sub(1)].span
    }
    fn nl(&self) -> bool {
        self.toks[self.p].nl
    }
    fn is(&self, op: &str) -> bool {
        matches!(self.tok(), Tok::Op(o) if *o == op)
    }
    /// Two words in a row. This way `columns`, `parallel` and `arena` can still be names.
    fn is_pair(&self, a: &str, b: &str) -> bool {
        self.is_kw(a) && matches!(self.toks.get(self.p + 1).map(|t| &t.tok), Some(Tok::Ident(x)) if x == b)
    }
    fn is_kw(&self, k: &str) -> bool {
        matches!(self.tok(), Tok::Ident(o) if o == k)
    }
    fn bump(&mut self) -> Token {
        let t = self.toks[self.p].clone();
        if self.p + 1 < self.toks.len() {
            self.p += 1;
        }
        t
    }
    fn eat(&mut self, op: &str) -> bool {
        let y = self.is(op);
        if y {
            self.bump();
        }
        y
    }
    fn eat_kw(&mut self, k: &str) -> bool {
        let y = self.is_kw(k);
        if y {
            self.bump();
        }
        y
    }
    fn show(&self) -> String {
        match self.tok() {
            Tok::Eof => "the end of the file".into(),
            _ => {
                let s = self.span();
                format!("`{}`", &self.src[s.lo as usize..s.hi as usize])
            }
        }
    }
    fn need(&mut self, op: &str) -> Res<Span> {
        if self.is(op) {
            return Ok(self.bump().span);
        }
        err("D003", self.span(), format!("expected `{op}`, found {}", self.show()))
    }
    fn need_kw(&mut self, k: &str) -> Res<Span> {
        if self.is_kw(k) {
            return Ok(self.bump().span);
        }
        err("D003", self.span(), format!("expected `{k}`, found {}", self.show()))
    }
    fn ident(&mut self, what: &str) -> Res<(String, Span)> {
        match self.tok().clone() {
            Tok::Ident(s) if !KEYWORDS.contains(&s.as_str()) => Ok((s, self.bump().span)),
            Tok::Ident(s) => err_hint("D003", self.span(), format!("`{s}` is a keyword, so it can't be {what}"), format!("use another name. The keywords are {}", KEYWORDS.join(" "))),
            _ => err("D003", self.span(), format!("expected {what}, found {}", self.show())),
        }
    }
    fn type_name(&mut self) -> Res<(String, Span)> {
        let (n, s) = self.ident("a type name")?;
        if !n.starts_with(|c: char| c.is_ascii_uppercase()) {
            return err_hint("D004", s, format!("type names start with a capital letter: `{n}`"), {
                let mut c = n.chars();
                format!("rename it to `{}{}`", c.next().unwrap().to_ascii_uppercase(), c.as_str())
            });
        }
        if self.units.0.contains_key(&n) {
            return err_hint("D004", s, format!("`{n}` is already a unit"), "a type has a name of its own, and a longer one is always free: `Speed`, `Side`");
        }
        Ok((n, s))
    }
    /// A name that starts with a small letter, so it can't be read as a type.
    fn value_name(&mut self, what: &str) -> Res<(String, Span)> {
        let (n, s) = self.ident(what)?;
        if n.starts_with(|c: char| c.is_ascii_uppercase()) {
            return err_hint("D004", s, format!("{what} starts with a small letter: `{n}`"), format!("rename it to `{}`", n.to_lowercase()));
        }
        Ok((n, s))
    }

    pub fn program(&mut self, out: &mut Program) -> Res<()> {
        while *self.tok() != Tok::Eof {
            self.generics.clear();
            let k = match self.tok() {
                Tok::Ident(k) => k.clone(),
                _ => return err("D003", self.span(), format!("expected a declaration, found {}", self.show())),
            };
            let columns = self.is_pair("columns", "struct");
            if columns {
                self.bump();
            }
            let k = if columns { "struct".to_string() } else { k };
            match k.as_str() {
                "use" => {
                    self.bump();
                    let u = self.ident("a file name")?;
                    self.uses.push(u);
                }
                "unit" => self.unit_decl()?,
                "frame" => {
                    self.bump();
                    out.frames.push(self.type_name()?);
                }
                "const" => {
                    self.bump();
                    let (n, s) = self.ident("a name")?;
                    let ty = if self.eat(":") { Some(self.ty()?) } else { None };
                    self.need("=")?;
                    let e = self.expr()?;
                    out.consts.push((n, ty, e, s));
                }
                // a word like any other, apart from the start of a line outside the functions
                "setting" if matches!(self.toks.get(self.p + 1), Some(t) if matches!(t.tok, Tok::Ident(_)) && !t.nl) => {
                    self.bump();
                    let (n, s) = self.value_name("the name of a setting")?;
                    let ty = if self.eat(":") { Some(self.ty()?) } else { None };
                    if !self.eat("=") {
                        return err_hint("D003", self.span(), format!("expected `=`, found {}", self.show()), "a setting has a value for when nothing else is said: `setting speed = 0.2m/s`");
                    }
                    let e = self.expr()?;
                    out.settings.push((n, ty, e, s));
                }
                "struct" => {
                    self.bump();
                    let (name, span) = self.type_name()?;
                    let generics = self.generic_names()?;
                    self.need("{")?;
                    let mut fields: Vec<(String, TyEx, Span)> = vec![];
                    while !self.eat("}") {
                        let (f, s) = self.value_name("a field name")?;
                        if fields.iter().any(|x| x.0 == f) {
                            return err("D005", s, format!("field `{f}` is declared twice"));
                        }
                        self.need(":")?;
                        fields.push((f, self.ty()?, s));
                        self.list_sep()?;
                    }
                    out.structs.push(Struct { name, generics, fields, span, machine: false, columns });
                }
                "enum" => {
                    self.bump();
                    let (name, span) = self.type_name()?;
                    let generics = self.generic_names()?;
                    self.need("{")?;
                    let mut variants: Vec<(String, Vec<TyEx>, Span)> = vec![];
                    while !self.eat("}") {
                        let (v, s) = self.ident("a variant name")?;
                        if !v.starts_with(|c: char| c.is_ascii_uppercase()) {
                            return err("D004", s, format!("variant names start with a capital letter: `{v}`"));
                        }
                        if variants.iter().any(|x| x.0 == v) {
                            return err("D005", s, format!("variant `{v}` is declared twice"));
                        }
                        let mut tys = vec![];
                        if self.eat("(") {
                            while !self.eat(")") {
                                tys.push(self.ty()?);
                                if !self.is(")") {
                                    self.need(",")?;
                                }
                            }
                        }
                        variants.push((v, tys, s));
                        self.list_sep()?;
                    }
                    if variants.is_empty() {
                        return err("D005", span, format!("enum `{name}` needs at least one variant"));
                    }
                    out.enums.push(Enum { name, generics, variants, span });
                }
                "type" => {
                    self.bump();
                    let (name, span) = self.type_name()?;
                    self.need("=")?;
                    let lo = self.expr()?;
                    if !self.is("..=") {
                        return err_hint(
                            "D003",
                            self.span(),
                            format!("expected `..=`, found {}", self.show()),
                            "a range type looks like `type Percent = 0..=100`",
                        );
                    }
                    self.bump();
                    let hi = self.expr()?;
                    out.ranges.push(Range { name, lo, hi, span });
                }
                "extern" if self.is_pair("extern", "fn") => {
                    self.bump();
                    let f = self.func(true)?;
                    out.funcs.push(f);
                }
                "export" if self.is_pair("export", "fn") => {
                    self.bump();
                    let mut f = self.func(false)?;
                    if f.name.contains('.') || !f.generics.is_empty() {
                        return err("D003", f.span, "a function for C has a plain name");
                    }
                    f.role = Role::Export;
                    out.funcs.push(f);
                }
                "motor" if self.is_pair("motor", "fn") => self.motor(&mut out.funcs)?,
                "sensor" if self.is_pair("sensor", "fn") => self.sensor(&mut out.funcs)?,
                "fn" => {
                    let f = self.func(false)?;
                    out.funcs.push(f);
                }
                "machine" => {
                    let m = self.machine()?;
                    out.machines.push(m);
                }
                "test" => {
                    self.bump();
                    let span = self.span();
                    let name = match self.bump().tok {
                        Tok::Str(p) => match p.as_slice() {
                            [Piece::Text(t)] => t.clone(),
                            _ => return err("D003", span, "a test name is a plain string"),
                        },
                        _ => return err("D003", span, "expected a test name in quotes"),
                    };
                    self.in_test = true;
                    let body = self.block();
                    self.in_test = false;
                    let body = body?;
                    out.funcs.append(&mut self.made);
                    out.tests.push(Func { name, generics: vec![], params: vec![], ret: TyEx::Unit, body, span, machine: None, ext: false, role: Role::Plain });
                }
                _ => {
                    return err_hint(
                        "D003",
                        self.span(),
                        format!("expected a declaration, found `{k}`"),
                        match k.as_str() {
                            "class" => "a `struct` holds the values, and its functions stand outside: `fn Arm.stop(mut self) { ... }`",
                            "import" | "include" | "from" => "`use hw` brings in `hw.dy` from the same folder. What is built in, such as `sin` and `sqrt`, needs no line",
                            "def" | "func" | "function" | "void" => "a function starts with `fn`: `fn main() { ... }`",
                            _ => "code goes inside a function, for example `fn main() { ... }`",
                        },
                    )
                }
            }
            if *self.tok() != Tok::Eof && !self.nl() && !self.eat(";") {
                return err("D003", self.span(), format!("expected a new line, found {}", self.show()));
            }
        }
        out.tight.append(&mut self.done);
        out.raw.append(&mut self.raw);
        out.wires.append(&mut self.wires);
        out.units.extend(self.units.0.keys().cloned());
        out.unit_table = self.units.0.iter().map(|(n, (d, k))| (n.clone(), *d, *k)).collect();
        out.unit_table.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(())
    }

    fn list_sep(&mut self) -> Res<()> {
        if self.eat(",") || self.is("}") || self.nl() {
            return Ok(());
        }
        err("D003", self.span(), format!("expected `,` or a new line, found {}", self.show()))
    }

    fn unit_decl(&mut self) -> Res<()> {
        self.bump();
        let (n, s) = self.ident("a unit name")?;
        if ["int", "float", "bool", "str", "f32", "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "point"].contains(&n.as_str()) {
            return err_hint("D006", s, format!("`{n}` is a type, and can't be a unit too"), "give the unit a name of its own, as in `unit inch = 2.54cm`");
        }
        self.need("=")?;
        let e = self.expr()?;
        let EK::Qty(v, d) = e.kind else {
            return err_hint("D006", e.span, "a unit is defined by another unit", "for example `unit inch = 2.54cm`");
        };
        if !(v.is_finite() && v > 0.0) {
            return err("D006", e.span, "a unit has to be larger than zero");
        }
        if self.units.0.insert(n.clone(), (d, v)).is_some() {
            return err("D005", s, format!("unit `{n}` already exists"));
        }
        Ok(())
    }

    fn generic_names(&mut self) -> Res<Vec<String>> {
        let mut v = vec![];
        if self.eat("<") {
            while !self.eat(">") {
                let (n, s) = self.ident("a type parameter")?;
                if v.contains(&n) {
                    return err("D005", s, format!("type parameter `{n}` is declared twice"));
                }
                self.generics.insert(n.clone());
                v.push(n);
                if !self.is(">") {
                    self.need(",")?;
                }
            }
        }
        Ok(v)
    }

    fn func(&mut self, ext: bool) -> Res<Func> {
        self.bump();
        let (mut name, span) = self.ident("a function name")?;
        let mut generics = self.generic_names()?;
        let mut owner = None;
        if self.eat(".") {
            let args = generics.iter().map(|g| TyEx::Name(g.clone(), vec![], span)).collect();
            owner = Some(TyEx::Name(name.clone(), args, span));
            name = format!("{name}.{}", self.value_name("a method name")?.0);
            generics.extend(self.generic_names()?);
        } else if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return err("D004", span, format!("function names start with a small letter: `{name}`"));
        }
        let params = self.params(owner)?;
        if self.is(":") {
            return err_hint("D003", self.span(), format!("expected `{}`, found `:`", if ext { "->" } else { "{" }), "write `->` before what a function gives back: `fn half(n: int) -> int { n / 2 }`");
        }
        let ret = if self.eat("->") { self.ty()? } else { TyEx::Unit };
        let ret = if self.is("!") && !self.nl() {
            // `fn f() ! E` fails without giving a value
            self.bump();
            TyEx::Fallible(Box::new(ret), Box::new(self.ty()?))
        } else {
            ret
        };
        if ext && (name.contains('.') || !generics.is_empty()) {
            return err("D003", span, "a function from C has a plain name");
        }
        let body = if ext { Block { stmts: vec![], span } } else { self.block()? };
        Ok(Func { name, generics, params, ret, body, span, machine: None, ext, role: Role::Plain })
    }

    /// `motor fn set_speed(v: Speed) when lid_closed() off 0m/s`.
    fn motor(&mut self, out: &mut Vec<Func>) -> Res<()> {
        self.bump();
        let f = self.func(true)?;
        let sp = f.span;
        if f.params.is_empty() || f.params.iter().any(|p| p.mode != Mode::Borrow) || !matches!(f.ret, TyEx::Unit) {
            return err_hint("D003", sp, "a motor takes one value and gives nothing back", "for example `motor fn set_speed(speed: Speed) when true off 0m/s`");
        }
        let (mut off, mut whens, mut crash) = (None, vec![], false);
        loop {
            if off.is_none() && self.is_kw("off") {
                self.bump();
                off = Some(self.expr()?);
                if self.is_pair("on", "crash") {
                    self.bump();
                    self.bump();
                    crash = true;
                }
            } else if self.is_kw("when") {
                // one `when` for each rule, and all of them have to hold
                self.bump();
                whens.push(self.expr()?);
            } else if self.is_topic() {
                self.topic(&f.name)?;
            } else {
                break;
            }
        }
        if f.params.len() > 1 {
            // one motor for each case of an enum, if that is what the others are
            self.raw.push((out.len(), Raw::Motor { f, off, whens, crash }));
            return Ok(());
        }
        motor_funcs(f, off, whens, crash, out);
        Ok(())
    }

    /// `topic`, with the name of one in quotes after it. So `topic` can still be a name.
    fn is_topic(&self) -> bool {
        self.is_kw("topic") && matches!(self.toks.get(self.p + 1).map(|t| &t.tok), Some(Tok::Str(_)))
    }

    /// `topic "cmd_vel" geometry_msgs/Twist.linear.x`: the message of a ROS 2
    /// node that a motor or a sensor is in, and where in it.
    fn topic(&mut self, of: &str) -> Res<()> {
        let lo = self.bump().span;
        let shape = "write the topic, its message and the field: `topic \"cmd_vel\" geometry_msgs/Twist.linear.x`";
        let name = match self.bump().tok {
            Tok::Str(pieces) => match &pieces[..] {
                [Piece::Text(t)] if !t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '/') => t.clone(),
                _ => return err_hint("D097", self.prev(), "the name of a topic is letters, digits, `_` and `/`", shape),
            },
            _ => unreachable!(),
        };
        if self.wires.iter().any(|w| w.of == of) {
            return err_hint("D097", lo, format!("`{of}` has a topic already"), "a motor or a sensor is in one message");
        }
        let word = |p: &mut Parser| -> Res<String> {
            match p.tok().clone() {
                Tok::Ident(s) if !p.nl() => {
                    p.bump();
                    Ok(s)
                }
                _ => err_hint("D097", p.span(), format!("expected the message of the topic, found {}", p.show()), shape),
            }
        };
        let package = word(self)?;
        if !self.is("/") || self.nl() {
            return err_hint("D097", self.span(), format!("expected the message of the topic, found {}", self.show()), shape);
        }
        self.bump();
        let message = word(self)?;
        let mut path = vec![];
        loop {
            if self.is(".") && !self.nl() {
                self.bump();
                path.push(Seg::Field(word(self)?));
            } else if self.is("[") && !self.nl() && !path.is_empty() {
                self.bump();
                path.push(match self.bump().tok {
                    Tok::Int(n) if (0..4096).contains(&n) => Seg::At(n as usize),
                    Tok::Ident(n) => Seg::By(n),
                    _ => return err_hint("D097", self.prev(), "a place in a list of a message is a number, or the name that says which one of a group this is", "as in `position[2]` or `position[j]`"),
                });
                self.need("]")?;
            } else {
                break;
            }
        }
        if path.is_empty() {
            return err_hint("D097", self.span(), format!("which field of `{package}/{message}` is it?"), shape);
        }
        let stamped = !self.nl() && self.eat_kw("stamped");
        self.wires.push(Wire { of: of.to_string(), topic: name, package, message, path, stamped, named: None, span: lo.to(self.prev()) });
        Ok(())
    }

    /// `sensor fn distance() -> mm? fresh 200ms` keeps the last reading for that
    /// long.
    fn sensor(&mut self, out: &mut Vec<Func>) -> Res<()> {
        self.bump();
        let f = self.func(true)?;
        let mut fresh = None;
        loop {
            if fresh.is_none() && self.is_kw("fresh") {
                self.bump();
                fresh = Some(self.expr()?);
            } else if self.is_topic() {
                self.topic(&f.name)?;
            } else {
                break;
            }
        }
        if !f.params.is_empty() {
            // asked with values, or one sensor for each case of an enum
            self.raw.push((out.len(), Raw::Sensor { f, fresh }));
            return Ok(());
        }
        sensor_funcs(f, fresh, out);
        Ok(())
    }

    fn params(&mut self, owner: Option<TyEx>) -> Res<Vec<Param>> {
        self.need("(")?;
        let mut v: Vec<Param> = vec![];
        while !self.eat(")") {
            let mode = if self.eat_kw("mut") {
                Mode::Mut
            } else if self.eat_kw("own") {
                Mode::Own
            } else {
                Mode::Borrow
            };
            let (name, span) = self.value_name("a parameter name")?;
            if v.iter().any(|p| p.name == name) {
                return err("D005", span, format!("parameter `{name}` is declared twice"));
            }
            let ty = match &owner {
                Some(o) if v.is_empty() && name == "self" => o.clone(),
                _ if name == "self" => return err("D005", span, "`self` is only for the first parameter of a method"),
                _ => {
                    self.need(":")?;
                    self.ty()?
                }
            };
            v.push(Param { name, mode, ty, span });
            if !self.is(")") {
                self.need(",")?;
            }
        }
        if owner.is_some() && v.first().map_or(true, |p| p.name != "self") {
            return err("D005", self.prev(), "the first parameter of a method is `self`");
        }
        Ok(v)
    }

    fn machine(&mut self) -> Res<Machine> {
        self.bump();
        let (name, span) = self.type_name()?;
        self.need("{")?;
        let mut m = Machine { name, fields: vec![], actions: vec![], nevers: vec![], span };
        while !self.eat("}") {
            if self.is_kw("on") {
                self.bump();
                let (name, span) = self.value_name("an action name")?;
                if m.actions.iter().any(|a| a.name == name) {
                    return err("D005", span, format!("action `{name}` is declared twice"));
                }
                let params = if self.is("(") { self.params(None)? } else { vec![] };
                let guard = if self.eat_kw("when") { Some(self.head()?) } else { None };
                let body = self.block()?;
                m.actions.push(Action { name, params, guard, body, span });
            } else if self.is_kw("never") {
                self.bump();
                let e = self.expr()?;
                let text = self.src[e.span.lo as usize..e.span.hi as usize].to_string();
                m.nevers.push((e, text));
            } else {
                let (f, s) = self.value_name("a field, `on` or `never`")?;
                if m.fields.iter().any(|x| x.0 == f) {
                    return err("D005", s, format!("field `{f}` is declared twice"));
                }
                self.need(":")?;
                let ty = self.ty()?;
                if !self.eat("=") {
                    return err_hint("D003", self.span(), format!("`{f}` needs a starting value"), format!("write `{f}: ... = value`"));
                }
                let e = self.expr()?;
                m.fields.push((f, ty, e, s));
            }
            self.list_sep()?;
        }
        Ok(m)
    }

    fn unit_factor(&mut self) -> Option<(Dim, f64)> {
        let Tok::Ident(n) = self.tok() else { return None };
        let (d, k) = *self.units.0.get(n)?;
        self.bump();
        if self.is("^") {
            let save = self.p;
            self.bump();
            if let Tok::Int(n @ 1..=9) = *self.tok() {
                self.bump();
                return Some((d.pow(n as i8), k.powi(n as i32)));
            }
            self.p = save;
        }
        Some((d, k))
    }

    /// Reads `m/s^2`. With `tight` the parts must touch, so `5m / s` divides
    /// by a variable while `5m/s` is a speed.
    fn unit(&mut self, tight: bool) -> Option<(Dim, f64)> {
        self.unit_parts(tight).map(|(d, k)| (d.settle(), k))
    }

    fn unit_parts(&mut self, tight: bool) -> Option<(Dim, f64)> {
        let (mut d, mut k) = self.unit_factor()?;
        loop {
            let div = self.is("/");
            if !div && !self.is("*") {
                return Some((d, k));
            }
            let save = self.p;
            let touch = self.span().lo == self.prev().hi && self.toks[self.p + 1].span.lo == self.span().hi;
            if tight && !touch {
                return Some((d, k));
            }
            self.bump();
            let name = match self.tok() {
                Tok::Ident(n) if tight => Some((n.clone(), self.span())),
                _ => None,
            };
            let factor = self.unit_factor();
            if let (Some(_), Some(n)) = (&factor, name) {
                self.tight.push(n);
            }
            match factor {
                Some((d2, k2)) if div => (d, k) = (d.over(d2), k / k2),
                Some((d2, k2)) => (d, k) = (d.times(d2), k * k2),
                None => {
                    self.p = save;
                    return Some((d, k));
                }
            }
        }
    }

    pub fn ty(&mut self) -> Res<TyEx> {
        self.deeper(|p| p.whole_ty())
    }

    fn whole_ty(&mut self) -> Res<TyEx> {
        let mut t = self.ty_atom()?;
        // `m/s in Base` is a vector, `point in Base` a place, and `Camera to Base`
        // the way from one frame to another. The checker knows them by these names,
        // which nobody can type.
        if self.is_kw("in") || self.is_kw("to") {
            let way = self.is_kw("to");
            let s = self.bump().span;
            let (f, fs) = self.ident("a frame")?;
            let frame = TyEx::Name(f, vec![], fs);
            t = match t {
                TyEx::Name(n, a, _) if !way && n == "point" && a.is_empty() => TyEx::Name("'point".into(), vec![frame], s),
                a @ TyEx::Name(..) if way => TyEx::Name("'pose".into(), vec![a, frame], s),
                _ if way => return err_hint("D003", s, "`to` stands between two frames", "the way from one frame to another is written `Camera to Base`"),
                u => TyEx::Name("'vector".into(), vec![u, frame], s),
            };
        }
        while self.is("?") {
            self.bump();
            t = TyEx::Opt(Box::new(t));
            self.grow(1)?;
        }
        if self.is("!") && !self.nl() {
            self.bump();
            let e = self.ty()?;
            t = TyEx::Fallible(Box::new(t), Box::new(e));
        }
        Ok(t)
    }

    fn ty_atom(&mut self) -> Res<TyEx> {
        if self.eat("[") {
            let at = self.span();
            let t = self.ty()?;
            if self.eat(":") {
                let v = self.ty()?;
                self.need("]")?;
                return Ok(TyEx::Map(Box::new(t), Box::new(v), at));
            }
            if self.eat(";") {
                let s = self.span();
                let Tok::Int(n) = self.bump().tok else {
                    return err("D003", s, "an array length is a plain number");
                };
                self.need("]")?;
                if !(1..=1 << 24).contains(&n) {
                    return err("D003", s, "an array length is between 1 and 16777216");
                }
                return Ok(TyEx::Array(Box::new(t), n as u64, s));
            }
            self.need("]")?;
            return Ok(TyEx::List(Box::new(t)));
        }
        if self.eat("(") {
            let t = self.ty()?;
            self.need(")")?;
            return Ok(t);
        }
        if self.is_kw("fn") {
            // `fn(int, m) -> bool`, and `fn(int)` for one that gives nothing back
            self.bump();
            self.need("(")?;
            let mut takes = vec![];
            while !self.eat(")") {
                takes.push(self.ty()?);
                if !self.is(")") {
                    self.need(",")?;
                }
            }
            let gives = if self.eat("->") {
                self.ty()?
            } else if self.is("!") && !self.nl() {
                self.bump();
                TyEx::Fallible(Box::new(TyEx::Unit), Box::new(self.ty()?))
            } else {
                TyEx::Unit
            };
            return Ok(TyEx::Fn(takes, Box::new(gives)));
        }
        if let Tok::Ident(n) = self.tok() {
            if !self.generics.contains(n) && self.units.0.contains_key(n) {
                let (d, _) = self.unit(false).unwrap();
                return Ok(TyEx::Qty(d));
            }
        }
        let (n, s) = self.ident("a type")?;
        let mut args = vec![];
        if self.is("<") {
            self.bump();
            while !self.eat_gt() {
                args.push(self.ty()?);
                if !self.is(">") && !self.is(">>") {
                    self.need(",")?;
                }
            }
        }
        Ok(TyEx::Name(n, args, s))
    }

    /// Splits `>>` so that `Pair<int, List<int>>` closes twice.
    fn eat_gt(&mut self) -> bool {
        if self.is(">>") {
            self.toks[self.p].tok = Tok::Op(">");
            self.toks[self.p].span.lo += 1;
            return true;
        }
        self.eat(">")
    }

    pub fn block(&mut self) -> Res<Block> {
        self.deeper(|p| p.whole_block())
    }

    fn whole_block(&mut self) -> Res<Block> {
        let lo = self.need("{")?;
        let (ns, d) = (std::mem::replace(&mut self.no_struct, false), std::mem::replace(&mut self.depth, 0));
        let mut stmts = vec![];
        while !self.is("}") {
            if *self.tok() == Tok::Eof {
                return err("D003", lo, "this `{` is never closed");
            }
            stmts.push(self.stmt()?);
            if !self.is("}") && !self.nl() && !self.eat(";") {
                if self.is_kw("as") {
                    return err_hint("D003", self.span(), "there is no `as`", "convert with `float(x)` or `int(x)`, and take the number out of a measurement with `x to cm`");
                }
                if self.is_kw("elif") || self.is_kw("elsif") {
                    return err_hint("D003", self.span(), format!("expected a new line, found {}", self.show()), "it is written `else if`");
                }
                return err("D003", self.span(), format!("expected a new line, found {}", self.show()));
            }
            while self.eat(";") {}
        }
        let hi = self.bump().span;
        self.no_struct = ns;
        self.depth = d;
        Ok(Block { stmts, span: lo.to(hi) })
    }

    fn head(&mut self) -> Res<Expr> {
        let ns = std::mem::replace(&mut self.no_struct, true);
        let e = self.expr();
        self.no_struct = ns;
        e
    }

    /// What an `every` does each time. `steady` in front of the block makes it
    /// one that has to keep its time.
    fn round(&mut self) -> Res<Block> {
        let lo = self.span();
        if !self.eat_kw("steady") {
            return self.block();
        }
        let body = self.block()?;
        let span = body.span;
        Ok(Block { stmts: vec![Stmt::Expr(Expr { kind: EK::Steady(body), span: lo })], span })
    }

    fn stmt(&mut self) -> Res<Stmt> {
        let lo = self.span();
        if self.is_kw("let") || self.is_kw("var") {
            let mutable = self.is_kw("var");
            self.bump();
            if self.eat_kw("mut") {
                return err_hint("D003", self.prev(), "`mut` is not used here", "write `var` for a variable that changes");
            }
            let (name, _) = if self.is("_") { ("_".to_string(), self.bump().span) } else { self.value_name("a variable name")? };
            let ty = if self.eat(":") { Some(self.ty()?) } else { None };
            self.need("=")?;
            let value = self.expr()?;
            return Ok(Stmt::Let { name, mutable, ty, value, span: lo.to(self.prev()) });
        }
        if self.eat_kw("while") {
            if self.eat_kw("let") {
                let (name, _) = self.value_name("a variable name")?;
                self.need("=")?;
                let e = self.head()?;
                let body = self.block()?;
                let span = lo.to(e.span);
                let stop = Block { stmts: vec![Stmt::Expr(Expr { kind: EK::Break, span })], span };
                let inner = Expr { kind: EK::IfLet(name, Box::new(e), body, Some(stop)), span };
                let body = Block { stmts: vec![Stmt::Expr(inner)], span };
                return Ok(Stmt::While { cond: Expr { kind: EK::Bool(true), span }, body, span });
            }
            let cond = self.head()?;
            let body = self.block()?;
            return Ok(Stmt::While { cond, body, span: lo });
        }
        let parallel = self.is_pair("parallel", "for");
        if parallel {
            self.bump();
        }
        if self.eat_kw("for") {
            let mutable = self.eat_kw("mut");
            if parallel && !mutable {
                return err_hint("D053", lo, "a parallel loop has to change the items it goes through", "write `parallel for mut x in list { ... }`");
            }
            if self.is("(") {
                return err_hint("D003", self.span(), "expected a variable name, found `(`", "a loop is `for i in 0..10 { ... }` or `for x in list { ... }`, without brackets");
            }
            let (name, _) = if self.is("_") { ("_".to_string(), self.bump().span) } else { self.value_name("a variable name")? };
            // `for key, value in map`
            let second = if self.eat(",") {
                if mutable {
                    return err_hint("D003", lo, "`for mut` is for changing the items of a list", "go through `map.keys()` and change `map[key]`");
                }
                if self.eat("_") {
                    Some("_".to_string())
                } else {
                    Some(self.value_name("a variable name")?.0)
                }
            } else {
                None
            };
            self.need_kw("in")?;
            let a = self.head()?;
            let iter = if let Some(value) = second {
                Iter::Pairs(value, a)
            } else if self.is("..") || self.is("..=") {
                let closed = self.is("..=");
                self.bump();
                if mutable {
                    return err("D003", lo, "`for mut` is for changing the items of a list");
                }
                Iter::Range(a, self.head()?, closed)
            } else {
                Iter::Items(a)
            };
            let body = self.block()?;
            return Ok(Stmt::For { name, mutable, parallel, iter, body, span: lo });
        }
        if self.eat_kw("every") {
            let period = self.head()?;
            let body = self.round()?;
            return Ok(Stmt::Every { period, body, span: lo });
        }
        // `together` can still be a name: it needs its `{`
        if self.is_kw("together") && matches!(self.toks.get(self.p + 1).map(|t| &t.tok), Some(Tok::Op(o)) if *o == "{") {
            self.bump();
            self.bump();
            let mut arms = vec![];
            while !self.eat("}") {
                if !self.eat_kw("every") {
                    return err_hint("D003", self.span(), "only `every` loops run together", "for example `together { every 1ms { ... } every 20ms { ... } }`");
                }
                let period = self.head()?;
                arms.push((period, self.round()?));
            }
            if arms.is_empty() {
                return err_hint("D003", lo, "nothing runs together here", "for example `together { every 1ms { ... } every 20ms { ... } }`");
            }
            return Ok(Stmt::Together { arms, span: lo });
        }
        if self.eat_kw("assert") {
            let cond = self.expr()?;
            return Ok(Stmt::Assert { span: lo.to(cond.span), cond });
        }
        // `given lid_closed() = true`, or `... = false after 2s` for a reading that
        // changes later. Only this shape, so `given` can still be a name.
        if self.is_kw("given") && matches!(self.toks.get(self.p + 1), Some(t) if matches!(t.tok, Tok::Ident(_)) && !t.nl) {
            self.bump();
            let shape = "say which sensor and what it reads: `given lid_closed() = true`";
            if !self.in_test {
                return err_hint("D061", lo, "`given` is for tests", "it sets what a sensor reads, so it goes inside `test \"...\" { ... }`");
            }
            let call = self.deeper(|p| p.postfix())?;
            // `given speed = 0.1m/s`: a setting, as if the program had been started with it
            if let (EK::Ident(_), true) = (&call.kind, self.is("=")) {
                self.bump();
                let value = self.expr()?;
                let to = Expr { kind: EK::Ident("setting'given".into()), span: call.span };
                return Ok(Stmt::Expr(self.mk(lo, EK::Call(Box::new(to), vec![(false, call), (false, value)]))));
            }
            let EK::Call(f, mut args) = call.kind else { return err_hint("D003", call.span, "expected a sensor with `()`", shape) };
            let EK::Ident(n) = f.kind else { return err_hint("D003", f.span, "expected the name of a sensor", shape) };
            // `given recorded("run.rec")`: the sensors read what they read in that run
            if n == "recorded" && !self.is("=") {
                let to = Expr { kind: EK::Ident("recorded'given".into()), span: f.span };
                return Ok(Stmt::Expr(self.mk(lo, EK::Call(Box::new(to), args))));
            }
            if !self.eat("=") {
                return err_hint("D003", self.span(), format!("expected `=`, found {}", self.show()), shape);
            }
            let value = self.expr()?;
            // `given level() = 10cm changing by 2cm/s`: the test's model of the world.
            // The rate is worked out again and again while time passes, so it
            // becomes a function: the reading now and a step of time give the next one.
            if self.eat_kw("changing") {
                if !self.eat_kw("by") {
                    return err_hint("D003", self.span(), format!("expected `by`, found {}", self.show()), "say how fast the reading changes: `given level() = 10cm changing by 2cm/s`");
                }
                let rate = self.expr()?;
                // one of a group is asked with its case, as in `angle(Joint.Pan)`
                let case = |a: &(bool, Expr)| matches!(&a.1.kind, EK::Field(b, _) if matches!(&b.kind, EK::Ident(n) if n.starts_with(|c: char| c.is_ascii_uppercase())));
                if !args.iter().all(case) {
                    return err_hint("D003", lo, "a sensor that is asked with values can't be given a rate", "`changing by` is for a sensor that is asked without values");
                }
                let span = rate.span;
                let at = |k: EK| Expr { kind: k, span };
                let reading = TyEx::Name(format!("{n}'reading"), vec![], span);
                let step = at(EK::Bin("*", Box::new(rate), Box::new(at(EK::Ident("step__".into())))));
                let next = at(EK::Bin("+", Box::new(at(EK::Ident("reading__".into()))), Box::new(step)));
                self.made.push(Func {
                    name: format!("{n}'rate'{}_{}", lo.file, lo.lo),
                    generics: vec![],
                    params: vec![Param { name: "reading__".into(), mode: Mode::Borrow, ty: reading.clone(), span }, Param { name: "step__".into(), mode: Mode::Borrow, ty: TyEx::Qty(SECONDS), span }],
                    ret: reading,
                    body: Block { stmts: vec![Stmt::Expr(next)], span },
                    span,
                    machine: None,
                    ext: false,
                    role: Role::Plain,
                });
                let which = self.mk(lo, EK::Int(((lo.file as i128) << 32) | lo.lo as i128));
                let to = Expr { kind: EK::Ident(format!("{n}'changing")), span: f.span };
                args.push((false, value));
                args.push((false, which));
                return Ok(Stmt::Expr(self.mk(lo, EK::Call(Box::new(to), args))));
            }
            args.push((false, value));
            // `after 2s`: from then on. `late 200ms`: each reading is that old when it comes
            let (mut later, mut late) = (None, None);
            loop {
                if later.is_none() && !self.nl() && self.eat_kw("after") {
                    later = Some(self.expr()?);
                } else if late.is_none() && !self.nl() && self.eat_kw("late") {
                    late = Some(self.expr()?);
                } else {
                    break;
                }
            }
            args.push((false, later.unwrap_or_else(|| self.mk(lo, EK::Qty(0.0, SECONDS)))));
            args.push((false, late.unwrap_or_else(|| self.mk(lo, EK::Qty(0.0, SECONDS)))));
            let to = Expr { kind: EK::Ident(format!("{n}'given")), span: f.span };
            return Ok(Stmt::Expr(self.mk(lo, EK::Call(Box::new(to), args))));
        }
        let e = self.expr()?;
        for (op, base) in
            [("=", None), ("+=", Some("+")), ("-=", Some("-")), ("*=", Some("*")), ("/=", Some("/")), ("%=", Some("%"))]
        {
            if self.is(op) {
                self.bump();
                let value = self.expr()?;
                return Ok(Stmt::Assign { span: lo.to(value.span), place: e, op: base, value });
            }
        }
        Ok(Stmt::Expr(e))
    }

    fn mk(&self, lo: Span, kind: EK) -> Expr {
        Expr { kind, span: lo.to(self.prev()) }
    }

    pub fn expr(&mut self) -> Res<Expr> {
        let lo = self.span();
        let e = self.binary(0)?;
        if self.is_kw("else") && !matches!(e.kind, EK::If(..) | EK::IfLet(..) | EK::Within(..)) {
            self.bump();
            let b = if self.is("{") {
                self.block()?
            } else {
                let e = self.deeper(|p| p.expr())?;
                Block { span: e.span, stmts: vec![Stmt::Expr(e)] }
            };
            return Ok(self.mk(lo, EK::Else(Box::new(e), b)));
        }
        Ok(e)
    }

    fn binary(&mut self, min: u8) -> Res<Expr> {
        let before = std::mem::replace(&mut self.below, 0);
        let e = self.chain(min)?;
        self.below = self.below.max(before);
        Ok(e)
    }

    fn chain(&mut self, min: u8) -> Res<Expr> {
        let lo = self.span();
        let mut l = self.unary()?;
        loop {
            if self.is_kw("to") && min <= 5 {
                self.bump();
                let s = self.span();
                let Some((d, k)) = self.unit(true) else {
                    return err("D006", s, format!("expected a unit after `to`, found {}", self.show()));
                };
                self.done.extend(self.tight.drain(..).map(|(n, at)| (lo, n, at)));
                l = self.mk(lo, EK::To(Box::new(l), d, k));
                self.grow(1)?;
                continue;
            }
            let Tok::Op(op) = *self.tok() else { return Ok(l) };
            let prec = match op {
                "||" => 1,
                "&&" => 2,
                "==" | "!=" | "<" | ">" | "<=" | ">=" => 3,
                "|" | "^" | "&" => 6,
                "<<" | ">>" => 7,
                "+" | "-" => 8,
                "*" | "/" | "%" => 9,
                _ => return Ok(l),
            };
            // a line that starts with `-` is a new statement
            if prec < min || (op == "-" && self.nl() && self.depth == 0) {
                return Ok(l);
            }
            let s = self.bump().span;
            let r = self.binary(prec + 1)?;
            if prec == 3 && matches!(self.tok(), Tok::Op("==" | "!=" | "<" | ">" | "<=" | ">=")) {
                return err_hint("D003", self.span(), "comparisons can't be chained", "join them with `&&`: `a < b && b < c`");
            }
            if prec == 6 && matches!(self.tok(), Tok::Op(o @ ("|" | "^" | "&")) if *o != op) {
                return err("D003", s, "mixed bit operators need parentheses");
            }
            if op == "^" {
                // in a unit `^` is a power, as in `m/s^2`, so `3 ^ 2` reads like 9
                let bits = |e: &Expr| ["0x", "0b"].iter().any(|p| self.src[e.span.lo as usize..].trim_start_matches('-').starts_with(p));
                let plain = |e: &Expr| matches!(e.kind, EK::Int(_)) && !bits(e);
                if (plain(&l) || plain(&r)) && !bits(&l) && !bits(&r) {
                    return err_hint("D010", s, "between whole numbers `^` flips bits, it is not a power", "multiply for a power: `n * n`. To flip bits, write the bits: `n ^ 0b10` or `n ^ 0x2`");
                }
            }
            l = self.mk(lo, EK::Bin(op, Box::new(l), Box::new(r)));
            self.grow(2)?; // a pair of brackets and an operator in C
        }
    }

    fn unary(&mut self) -> Res<Expr> {
        self.deeper(|p| p.prefixed())
    }

    fn prefixed(&mut self) -> Res<Expr> {
        let lo = self.span();
        for op in ["-", "!"] {
            if self.eat(op) {
                let e = self.unary()?;
                let kind = match (op, e.kind) {
                    ("-", EK::Int(n)) => EK::Int(-n),
                    ("-", EK::Float(n)) => EK::Float(-n),
                    ("-", EK::Qty(n, d)) => EK::Qty(-n, d),
                    (_, kind) => EK::Un(op, Box::new(Expr { kind, span: e.span })),
                };
                return Ok(self.mk(lo, kind));
            }
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Res<Expr> {
        let lo = self.span();
        let mut e = self.atom()?;
        let mut first = true;
        loop {
            if !std::mem::take(&mut first) {
                self.grow(1)?;
            }
            let fresh = !self.nl() || self.depth > 0;
            if self.is(".") {
                self.bump();
                let (n, _) = self.ident("a field or method name")?;
                e = self.mk(lo, EK::Field(Box::new(e), n));
            } else if self.is("(") && fresh {
                let args = self.args()?;
                e = self.mk(lo, EK::Call(Box::new(e), args));
            } else if self.is("[") && fresh {
                self.bump();
                let i = self.nested(|p| p.expr())?;
                self.need("]")?;
                e = self.mk(lo, EK::Index(Box::new(e), Box::new(i)));
            } else if self.is("?") && fresh {
                self.bump();
                e = self.mk(lo, EK::Try(Box::new(e)));
            } else {
                return Ok(e);
            }
        }
    }

    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        let ns = std::mem::replace(&mut self.no_struct, false);
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        self.no_struct = ns;
        r
    }

    fn args(&mut self) -> Res<Vec<(bool, Expr)>> {
        self.need("(")?;
        self.nested(|p| {
            let mut v = vec![];
            while !p.eat(")") {
                let m = p.eat_kw("mut");
                v.push((m, p.expr()?));
                if !p.is(")") {
                    p.need(",")?;
                }
            }
            Ok(v)
        })
    }

    fn number(&mut self, v: f64, int: Option<i128>) -> Res<Expr> {
        let lo = self.bump().span;
        let touches = self.span().lo == lo.hi;
        if let (true, Tok::Ident(n)) = (touches, self.tok()) {
            let n = n.clone();
            let unit = self.unit(true);
            self.done.extend(self.tight.drain(..).map(|(n, at)| (lo, n, at)));
            return match unit {
                Some((_, k)) if !(v * k).is_finite() => err("D001", lo, "this number is too large"),
                Some((d, k)) if d.is_none() => Ok(self.mk(lo, EK::Float(v * k))),
                Some((d, k)) => Ok(self.mk(lo, EK::Qty(v * k, d))),
                None if matches!(n.as_str(), "C" | "degC" | "celsius" | "degF") => err_hint("D006", self.span(), format!("unknown unit `{n}`"), "a temperature is in kelvin: 25 degrees Celsius is `298.15K`"),
                None => err_hint("D006", self.span(), format!("unknown unit `{n}`"), "define it with `unit name = ...`"),
            };
        }
        Ok(self.mk(lo, int.map_or(EK::Float(v), EK::Int)))
    }

    fn atom(&mut self) -> Res<Expr> {
        let lo = self.span();
        match self.tok().clone() {
            Tok::Int(n) => self.number(n as f64, Some(n)),
            Tok::Float(v) => self.number(v, None),
            Tok::Str(pieces) => {
                self.bump();
                let mut parts = vec![];
                for p in pieces {
                    parts.push(match p {
                        Piece::Text(t) => Part::Text(t),
                        Piece::Code(a, b) => {
                            let toks = lex(self.src, self.file, a, b)?;
                            if toks.len() == 1 {
                                return err("D002", lo, "empty `{}` in a string");
                            }
                            let (old, at) = (std::mem::replace(&mut self.toks, toks), std::mem::replace(&mut self.p, 0));
                            let e = self.nested(|p| {
                                let e = p.expr()?;
                                if *p.tok() != Tok::Eof {
                                    return err("D002", p.span(), format!("unexpected {} in a string", p.show()));
                                }
                                Ok(e)
                            });
                            self.toks = old;
                            self.p = at;
                            Part::Code(e?)
                        }
                    });
                }
                Ok(self.mk(lo, EK::Str(parts)))
            }
            Tok::Op("(") => {
                self.bump();
                let e = self.nested(|p| p.expr())?;
                self.need(")")?;
                Ok(Expr { kind: e.kind, span: lo.to(self.prev()) })
            }
            Tok::Op("[") => {
                self.bump();
                let kind = self.nested(|p| {
                    let mut v = vec![];
                    // `[:]` is a map with nothing in it
                    if p.is(":") && matches!(p.toks.get(p.p + 1).map(|t| &t.tok), Some(Tok::Op("]"))) {
                        p.bump();
                        p.bump();
                        return Ok(EK::Map(vec![]));
                    }
                    let mut pairs = vec![];
                    while !p.eat("]") {
                        v.push(p.expr()?);
                        if v.len() == 1 && pairs.is_empty() && p.is(":") || !pairs.is_empty() {
                            let key = v.pop().unwrap();
                            if !p.eat(":") {
                                return err_hint("D003", p.span(), "every key of a map needs its value", "write `key: value`, as in `[\"left\": 1, \"right\": 2]`");
                            }
                            pairs.push((key, p.expr()?));
                            if !p.is("]") {
                                p.need(",")?;
                            }
                            continue;
                        }
                        if v.len() == 1 && p.eat(";") {
                            let n = p.expr()?;
                            p.need("]")?;
                            return Ok(EK::Repeat(Box::new(v.pop().unwrap()), Box::new(n)));
                        }
                        if !p.is("]") {
                            p.need(",")?;
                        }
                    }
                    Ok(if pairs.is_empty() { EK::List(v) } else { EK::Map(pairs) })
                })?;
                Ok(self.mk(lo, kind))
            }
            Tok::Op("{") => {
                let b = self.block()?;
                Ok(self.mk(lo, EK::Block(b)))
            }
            Tok::Ident(n) => self.word(lo, &n),
            Tok::Op("&") => err_hint("D003", lo, "there is no `&`", "a value is lent by itself. Write `mut x` at the call if the function changes it"),
            Tok::Op("+") if self.p > 0 && matches!(self.toks[self.p - 1].tok, Tok::Op("+")) && self.prev().hi == lo.lo => err_hint("D003", lo, "expected a value, found `+`", "there is no `++`: write `i += 1` to add one"),
            _ => err("D003", lo, format!("expected a value, found {}", self.show())),
        }
    }

    fn word(&mut self, lo: Span, n: &str) -> Res<Expr> {
        let kind = match n {
            "true" | "false" => {
                self.bump();
                EK::Bool(n == "true")
            }
            "break" => {
                self.bump();
                EK::Break
            }
            "continue" => {
                self.bump();
                EK::Continue
            }
            "return" => {
                self.bump();
                let none = self.is("}") || self.is(")") || self.is(";") || self.is(",") || self.nl();
                EK::Return(if none { None } else { Some(Box::new(self.expr()?)) })
            }
            "fail" => {
                self.bump();
                EK::Fail(Box::new(self.expr()?))
            }
            "if" => {
                self.bump();
                let bind = if self.eat_kw("let") {
                    let (n, _) = self.value_name("a variable name")?;
                    self.need("=")?;
                    Some(n)
                } else {
                    None
                };
                let c = Box::new(self.head()?);
                let a = self.block()?;
                let b = if self.eat_kw("else") {
                    if self.is_kw("if") {
                        let s = self.span();
                        let e = self.deeper(|p| p.word(s, "if"))?;
                        Some(Block { span: e.span, stmts: vec![Stmt::Expr(e)] })
                    } else {
                        Some(self.block()?)
                    }
                } else {
                    None
                };
                match bind {
                    Some(n) => EK::IfLet(n, c, a, b),
                    None => EK::If(c, a, b),
                }
            }
            "within" => {
                self.bump();
                let d = self.head()?;
                let a = self.block()?;
                if !self.is_kw("else") {
                    return err_hint(
                        "D031",
                        lo.to(d.span),
                        "this time limit doesn't say what happens when time runs out",
                        "add `else { ... }` after the block",
                    );
                }
                self.bump();
                EK::Within(Box::new(d), a, self.block()?)
            }
            "arena" if matches!(self.toks.get(self.p + 1).map(|t| &t.tok), Some(Tok::Op("{"))) && !self.no_struct => {
                self.bump();
                EK::Arena(self.block()?)
            }
            "fn" if matches!(self.toks.get(self.p + 1).map(|t| &t.tok), Some(Tok::Op("("))) => {
                // `fn(x) { x * 2 }`, with the types where they are wanted: `fn(x: int) -> int { x * 2 }`
                self.bump();
                self.bump();
                let mut params: Vec<(String, Option<TyEx>, Span)> = vec![];
                while !self.eat(")") {
                    if self.is_kw("mut") || self.is_kw("own") {
                        return err_hint("D003", self.span(), format!("a function value can't take a value as `{}`", self.show().trim_matches('`')), "it only looks at what it gets. Give the new value back as the result");
                    }
                    let (name, span) = self.value_name("a parameter name")?;
                    if params.iter().any(|p| p.0 == name) {
                        return err("D005", span, format!("parameter `{name}` is declared twice"));
                    }
                    let ty = if self.eat(":") { Some(self.ty()?) } else { None };
                    params.push((name, ty, span));
                    if !self.is(")") {
                        self.need(",")?;
                    }
                }
                let ret = if self.eat("->") {
                    Some(self.ty()?)
                } else if self.is("!") && !self.nl() {
                    self.bump();
                    Some(TyEx::Fallible(Box::new(TyEx::Unit), Box::new(self.ty()?)))
                } else {
                    None
                };
                if !self.is("{") {
                    return err_hint("D003", self.span(), format!("expected `{{`, found {}", self.show()), "an anonymous function has its body in braces: `fn(x) { x * 2 }`");
                }
                EK::Lambda(params, ret, self.block()?)
            }
            "match" => {
                self.bump();
                let e = self.head()?;
                self.need("{")?;
                let mut arms = vec![];
                while !self.eat("}") {
                    let p = self.pattern()?;
                    self.need("=>")?;
                    let (ns, d) = (std::mem::replace(&mut self.no_struct, false), std::mem::replace(&mut self.depth, 0));
                    let b = if self.is("{") {
                        self.block()?
                    } else {
                        let s = self.stmt()?;
                        Block { span: self.prev(), stmts: vec![s] }
                    };
                    self.no_struct = ns;
                    self.depth = d;
                    arms.push((p, b));
                    self.list_sep()?;
                }
                EK::Match(Box::new(e), arms)
            }
            _ => {
                if KEYWORDS.contains(&n) {
                    return err("D003", lo, format!("expected a value, found `{n}`"));
                }
                let upper = n.starts_with(|c: char| c.is_ascii_uppercase());
                self.bump();
                if upper && !self.no_struct {
                    let save = self.p;
                    let mut args = vec![];
                    let mut ok = true;
                    if self.is("<") {
                        self.p = save - 1;
                        let toks = self.toks.clone();
                        match self.ty_atom() {
                            Ok(TyEx::Name(_, a, _)) if self.is("{") => args = a,
                            _ => {
                                self.toks = toks;
                                self.p = save;
                                ok = false;
                            }
                        }
                    }
                    if ok && self.is("{") {
                        let ty = TyEx::Name(n.to_string(), args, lo);
                        self.bump();
                        let mut fields = vec![];
                        self.nested(|p| {
                            while !p.eat("}") {
                                let (f, s) = p.ident("a field name")?;
                                let e = if p.eat(":") { p.expr()? } else { Expr { kind: EK::Ident(f.clone()), span: s } };
                                fields.push((f, e, s));
                                p.list_sep()?;
                            }
                            Ok(())
                        })?;
                        return Ok(self.mk(lo, EK::New(ty, fields)));
                    }
                }
                EK::Ident(n.to_string())
            }
        };
        Ok(self.mk(lo, kind))
    }

    fn pattern(&mut self) -> Res<Pat> {
        let lo = self.span();
        let mut v = vec![self.deeper(|p| p.pattern_one())?];
        while self.eat("|") {
            v.push(self.deeper(|p| p.pattern_one())?);
        }
        if v.len() == 1 {
            return Ok(v.pop().unwrap());
        }
        Ok(Pat { kind: PK::Or(v), span: lo.to(self.prev()) })
    }

    fn pattern_int(&mut self) -> Res<i128> {
        let neg = self.eat("-");
        match *self.tok() {
            Tok::Int(n) => {
                self.bump();
                Ok(if neg { -n } else { n })
            }
            _ => err("D003", self.span(), format!("expected a whole number, found {}", self.show())),
        }
    }

    fn pattern_one(&mut self) -> Res<Pat> {
        let lo = self.span();
        let kind = match self.tok().clone() {
            Tok::Op("_") => {
                self.bump();
                PK::Wild
            }
            Tok::Int(_) | Tok::Op("-") => {
                let a = self.pattern_int()?;
                if self.eat("..=") {
                    let b = self.pattern_int()?;
                    if a > b {
                        return err("D003", lo.to(self.prev()), "this range is empty");
                    }
                    PK::Range(a, b)
                } else {
                    PK::Int(a)
                }
            }
            Tok::Str(p) => {
                self.bump();
                match p.as_slice() {
                    [] => PK::Str(String::new()),
                    [Piece::Text(t)] => PK::Str(t.clone()),
                    _ => return err("D003", lo, "a pattern can't contain `{}`"),
                }
            }
            Tok::Ident(n) if n == "true" || n == "false" => {
                self.bump();
                PK::Bool(n == "true")
            }
            _ => {
                let (mut n, _) = self.ident("a pattern")?;
                let mut owner = None;
                if self.eat(".") {
                    owner = Some(n);
                    n = self.ident("a variant name")?.0;
                }
                let special = matches!(n.as_str(), "some" | "none" | "ok" | "err");
                if owner.is_none() && !special && !n.starts_with(|c: char| c.is_ascii_uppercase()) {
                    PK::Bind(n)
                } else {
                    let mut subs = vec![];
                    if self.eat("(") {
                        while !self.eat(")") {
                            subs.push(self.pattern()?);
                            if !self.is(")") {
                                self.need(",")?;
                            }
                        }
                    }
                    PK::Variant(owner, n, subs)
                }
            }
        };
        Ok(Pat { kind, span: lo.to(self.prev()) })
    }
}

/// A motor becomes these functions: the one the program calls, which looks at
/// the rule first, the two that reach C, and one that looks at the rule again
/// while the program waits. Their names can't be written in a program.
pub fn motor_funcs(f: Func, off: Option<Expr>, whens: Vec<Expr>, crash: bool, out: &mut Vec<Func>) {
    let sp = f.span;
    let e = |kind| Expr { kind, span: sp };
    let call = |to: &str, v: Expr| Stmt::Expr(e(EK::Call(Box::new(e(EK::Ident(format!("{}'{to}", f.name)))), vec![(false, v)])));
    let block = |stmts| Block { stmts, span: sp };
    let arg = || e(EK::Ident(f.params[0].name.clone()));
    let make = |name: &str, params: &[Param], ret, stmts| Func { name: format!("{}{name}", f.name), params: params.to_vec(), ret, body: block(stmts), ext: false, role: Role::Plain, ..f.clone() };
    let yes = |b| Stmt::Expr(e(EK::Bool(b)));
    let boolean = || TyEx::Name("bool".into(), vec![], sp);
    let asks = |part: &str| e(EK::Call(Box::new(e(EK::Ident(format!("{}'{part}", f.name)))), vec![(false, arg())]));
    // Every `when` is a function of its own, so a reading that is missing can
    // leave it with `false`. `'rule` asks them in turn.
    let mut all = vec![];
    for (k, w) in whens.iter().enumerate() {
        out.push(make(&format!("'when{k}"), &f.params, boolean(), vec![Stmt::Expr(w.clone())]));
        let leave = Stmt::Expr(e(EK::Return(Some(Box::new(e(EK::Bool(false)))))));
        let not = e(EK::Un("!", Box::new(asks(&format!("when{k}")))));
        all.push(Stmt::Expr(e(EK::If(Box::new(not), block(vec![call("miss", e(EK::Int(k as i128))), leave]), None))));
    }
    all.push(yes(true));
    out.push(make("'rule", &f.params, boolean(), all));
    let rule = asks("rule");
    let stop = off.clone().map_or(vec![], |v| vec![call("stop", v)]);
    let mut refuse = stop.clone();
    refuse.push(yes(false));
    // `'run` says no once the program has ended. A motor that was given its
    // `off` value is at rest: nothing to look at, and nothing to stop.
    let mut took = vec![yes(true)];
    if let Some(v) = off.clone() {
        let same = e(EK::Bin("==", Box::new(arg()), Box::new(v)));
        let rest = Stmt::Expr(e(EK::Call(Box::new(e(EK::Ident(format!("{}'rest", f.name)))), vec![])));
        took.insert(0, Stmt::Expr(e(EK::If(Box::new(same), block(vec![rest]), None))));
    }
    let run = e(EK::If(Box::new(asks("run")), block(took), Some(block(vec![yes(false)]))));
    let go = e(EK::If(Box::new(rule.clone()), block(vec![Stmt::Expr(run)]), Some(block(refuse))));
    out.push(make("", &f.params, TyEx::Name("bool".into(), vec![], sp), vec![Stmt::Expr(go)]));
    let again = e(EK::If(Box::new(e(EK::Un("!", Box::new(rule)))), block(stop.clone()), None));
    out.push(make("'watch", &f.params, TyEx::Unit, vec![Stmt::Expr(again)]));
    out.push(make("'off", &[], TyEx::Unit, stop));
    if let Some(v) = off.clone() {
        // `sent(name)` is what it got last, and its `off` value before anything was sent
        let ty = f.params[0].ty.clone();
        out.push(make("'sent", &[], ty.clone(), vec![call("last", v)]));
        out.push(Func { name: format!("{}'last", f.name), ret: ty.clone(), role: Role::Sent, ..f.clone() });
        // `sent(name, 200ms)` is what it had that long ago
        let ago = Param { name: "ago".into(), mode: Mode::Borrow, ty: TyEx::Qty(SECONDS), span: sp };
        let maybe = TyEx::Opt(Box::new(ty));
        let then = e(EK::Call(Box::new(e(EK::Ident(format!("{}'then", f.name)))), vec![(false, off.clone().unwrap()), (false, e(EK::Ident("ago".into())))]));
        out.push(make("'past", std::slice::from_ref(&ago), maybe.clone(), vec![Stmt::Expr(then)]));
        let mut both = f.params.clone();
        both.push(ago);
        out.push(Func { name: format!("{}'then", f.name), params: both, ret: maybe, role: Role::Past, ..f.clone() });
    }
    let which = Param { name: "rule".into(), mode: Mode::Borrow, ty: TyEx::Name("int".into(), vec![], sp), span: sp };
    out.push(Func { name: format!("{}'miss", f.name), params: vec![which], role: Role::Missed, ..f.clone() });
    out.push(Func { name: format!("{}'rest", f.name), params: vec![], role: Role::Rest, ..f.clone() });
    let list = TyEx::List(Box::new(f.params[0].ty.clone()));
    out.push(Func { name: format!("{}'all", f.name), params: vec![], ret: list, role: Role::Log, ..f.clone() });
    out.push(Func { name: format!("{}'run", f.name), ret: boolean(), role: Role::Motor(off.is_some(), !whens.is_empty(), crash), ..f.clone() });
    out.push(Func { name: format!("{}'stop", f.name), role: Role::Stop, ..f });
}

/// A sensor, and what `given` calls for it in a test.
pub fn sensor_funcs(mut f: Func, fresh: Option<Expr>, out: &mut Vec<Func>) {
    f.role = Role::Sensor(fresh.is_some());
    if let Some(e) = fresh {
        let body = Block { stmts: vec![Stmt::Expr(e)], span: f.span };
        let ret = TyEx::Qty(SECONDS);
        out.push(Func { name: format!("{}'fresh", f.name), params: vec![], ret, body, ext: false, role: Role::Plain, ..f.clone() });
    }
    // what `given` calls: the values of the sensor, its reading, and how much later
    let mut given = f.clone();
    given.name = format!("{}'given", f.name);
    given.params.push(Param { name: "reading".into(), mode: Mode::Borrow, ty: f.ret.clone(), span: f.span });
    given.params.push(Param { name: "after".into(), mode: Mode::Borrow, ty: TyEx::Qty(SECONDS), span: f.span });
    given.params.push(Param { name: "late".into(), mode: Mode::Borrow, ty: TyEx::Qty(SECONDS), span: f.span });
    given.ret = TyEx::Unit;
    given.role = Role::Given;
    let reads = !matches!(f.ret, TyEx::Unit);
    // and what `given ... changing by` calls: the reading to start from, and which rate
    let mut changing = f.clone();
    changing.name = format!("{}'changing", f.name);
    changing.params = vec![
        Param { name: "reading".into(), mode: Mode::Borrow, ty: f.ret.clone(), span: f.span },
        Param { name: "rate".into(), mode: Mode::Borrow, ty: TyEx::Name("int".into(), vec![], f.span), span: f.span },
    ];
    changing.ret = TyEx::Unit;
    changing.role = Role::Changing;
    let bare = f.params.is_empty();
    if bare && matches!(f.role, Role::Sensor(true)) {
        // `age(name)`: how long ago the reading that it keeps was taken
        let ret = TyEx::Opt(Box::new(TyEx::Qty(SECONDS)));
        out.push(Func { name: format!("{}'age", f.name), ret, role: Role::Age, ..f.clone() });
    }
    out.push(f);
    if reads {
        out.push(given);
    }
    if reads && bare {
        out.push(changing);
    }
}
