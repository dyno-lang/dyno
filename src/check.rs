//! Type, unit, range and ownership checks. Generic functions are checked once
//! for every set of types they are used with.

use crate::ast::*;
use crate::diag::*;
use crate::hir::*;
use crate::units::Dim;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

mod frames;
use frames::framed;
mod io;
mod seen;
mod steady;
mod values;
pub use seen::Seen;
use values::{Outer, LIST_FNS};

pub type Subst = HashMap<String, Ty>;

#[derive(Clone, Copy)]
pub enum H<'a> {
    None,
    Ty(&'a Ty),
    /// The value is thrown away.
    Discard,
}

#[derive(Clone, Default)]
struct Flow {
    dead: bool,
    moved: HashMap<usize, Span>,
}

impl Flow {
    fn join(mut self, o: Flow) -> Flow {
        if self.dead {
            return o;
        }
        if !o.dead {
            self.moved.extend(o.moved);
        }
        self
    }
}

struct Loop {
    vars: usize,
    entry: HashMap<usize, Span>,
    has_break: bool,
    /// What was given away at each way out.
    exits: Vec<HashMap<usize, Span>>,
}

#[derive(Default)]
struct Ctx {
    vars: Vec<Var>,
    scope: Vec<(String, usize)>,
    flow: Flow,
    /// Places that something is still looking at.
    frozen: Vec<(usize, Vec<Step>, &'static str)>,
    /// The list that the variable of a loop is an item of, when it is the item
    /// itself and not a copy.
    items: HashMap<usize, (usize, Vec<Step>)>,
    log: Vec<(usize, Span)>,
    loops: Vec<Loop>,
    ret: Option<Ty>,
    subst: Subst,
    machine: Option<String>,
    within: u32,
    /// Variables below this number live outside the arena we are in.
    arena: Option<usize>,
    /// The first variable and the depth of the parallel loop we are in.
    par: Option<(usize, usize)>,
    is_test: bool,
    /// In a rule of a motor a reading that is missing means no.
    rule: bool,
    /// The next call is asked what it read, so it stays a `T?`.
    keep: bool,
    /// This is the body of an anonymous function.
    anon: bool,
    /// How many parameters it declares. They are its first variables.
    takes: usize,
    /// What it gives back is read off its body, and isn't known yet.
    open_ret: bool,
    /// What it uses from around it: the name, its own copy, and the variable outside.
    held: Vec<(String, usize, usize)>,
    /// A `let` that is one of a few fixed values: the smallest and the largest.
    known: HashMap<usize, (Const, Const)>,
}

#[derive(Default, Clone)]
struct Hang {
    loops: bool,
    calls: Vec<usize>,
    guarded: Vec<(usize, Span)>,
    /// Calls from a parallel loop.
    shared: Vec<(usize, Span)>,
    /// Calls through a function value: its type, the place, and whether the
    /// call is under a time limit or in a parallel loop.
    through: Vec<(Ty, Span, bool, bool)>,
}

#[derive(Clone, Debug)]
pub struct RangeDef {
    pub base: Ty,
    pub lo: Const,
    pub hi: Const,
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Const {
    I(i128),
    F(f64),
    B(bool),
}

#[derive(Clone, PartialEq, Debug)]
enum Step {
    Field(String),
    Index,
}

/// A value the program is started with: its name, its value when nothing
/// else is said, and where that value is written.
pub struct Setting {
    pub name: String,
    pub value: TE,
    pub written: Span,
}

pub struct Checker {
    pub structs: HashMap<String, Rc<Struct>>,
    pub enums: HashMap<String, Rc<Enum>>,
    pub ranges: HashMap<String, RangeDef>,
    pub consts: HashMap<String, TE>,
    pub settings: Vec<Setting>,
    pub unit_table: Vec<(String, Dim, f64)>,
    pub funcs: HashMap<String, Rc<Func>>,
    pub frames: HashMap<String, Span>,
    pub insts: Vec<FnInst>,
    index: HashMap<(String, Vec<Ty>), usize>,
    queue: VecDeque<(usize, Rc<Func>)>,
    hang: Vec<Hang>,
    cx: Ctx,
    cur: usize,
    finite: HashSet<Ty>,
    /// where a `to` took the unit off a measurement
    plain: HashSet<Span>,
    pub errors: Vec<Diag>,
    /// The source files. A recording that a test names is looked for next to its file.
    pub files: Vec<String>,
    /// The recordings that tests name, and where the first one does.
    pub recordings: Vec<(String, Span)>,
    /// What is in them, once they are read.
    pub tapes: Vec<crate::tape::Recording>,
    /// The groups: a motor or a sensor for every case of an enum.
    pub families: Vec<Family>,
    /// Where a motor or a sensor is in a ROS 2 message, each one of a group by itself.
    pub wires: Vec<Wire>,
    /// The motors that some `sent(name, 200ms)` asks: they keep what they got, with the time.
    pub past: HashSet<String>,
    /// for an editor: what was found where
    pub seen: Option<Box<Seen>>,
    /// Where the `together` blocks are: after checking they are plain loops.
    together: HashSet<Span>,
    /// What each product comes to before an angle times a length turns into a length.
    products: HashMap<(u32, u32, u32), Dim>,
    /// Units written tight behind `/` or `*`, by the start of their expression.
    tight: HashMap<(u32, u32), Vec<(String, Span)>>,
    units: HashSet<String>,
    /// The functions around the anonymous one that is being checked, the innermost last.
    outer: Vec<Outer>,
    /// Every function that is used as a value, by the type it has as one, and where it became one.
    pub values: HashMap<Ty, Vec<(usize, Span)>>,
    /// A call through a value and a function it may reach: where that one became a value.
    via: HashMap<(Span, usize), Span>,
    /// Where each list helper was first asked for.
    asked: HashMap<usize, Span>,
    /// Motors that were given a function value: only that is said about them.
    no_motor: HashSet<Span>,
}

fn te(kind: E, ty: Ty, span: Span) -> TE {
    TE { kind, ty, span }
}

/// Is a plain number, such as `2` or `-(1 + 0.5)`, one of the things this gives?
fn gives_number(e: &Expr) -> bool {
    let last = |b: &Block| matches!(b.stmts.last(), Some(Stmt::Expr(e)) if gives_number(e));
    match &e.kind {
        EK::Int(_) | EK::Float(_) => true,
        EK::Un("-", x) => gives_number(x),
        EK::Bin("+" | "-" | "*" | "/" | "%", a, b) => gives_number(a) && gives_number(b),
        EK::If(_, a, b) => last(a) || b.as_ref().is_some_and(last),
        EK::IfLet(_, _, a, b) => last(a) || b.as_ref().is_some_and(last),
        EK::Match(_, arms) => arms.iter().any(|(_, b)| last(b)),
        EK::Block(b) => last(b),
        _ => false,
    }
}

pub fn is_place(e: &TE) -> bool {
    matches!(e.kind, E::Var(_) | E::Field(..) | E::Index(..))
}

fn root(e: &TE) -> Option<(usize, Vec<Step>)> {
    match &e.kind {
        E::Var(v) => Some((*v, vec![])),
        E::Field(b, n) => root(b).map(|(r, mut p)| {
            p.push(Step::Field(n.clone()));
            (r, p)
        }),
        E::Index(b, _) => root(b).map(|(r, mut p)| {
            p.push(Step::Index);
            (r, p)
        }),
        _ => None,
    }
}

/// Whether a rule holds for a value, as far as that is known without running it.
fn holds(e: &TE, off: &TE) -> Option<bool> {
    fn put(e: &TE, off: &TE) -> TE {
        let kind = match &e.kind {
            E::Var(0) | E::Move(0) => off.kind.clone(),
            E::Copy(x) => return put(x, off),
            E::Neg(x) => E::Neg(Box::new(put(x, off))),
            E::Retag(x) => E::Retag(Box::new(put(x, off))),
            E::Bin(op, a, b) => E::Bin(op, Box::new(put(a, off)), Box::new(put(b, off))),
            k => k.clone(),
        };
        TE { kind, ..e.clone() }
    }
    match &e.kind {
        E::Not(x) => holds(x, off).map(|b| !b),
        E::Bin("&&", a, b) => match (holds(a, off), holds(b, off)) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), Some(true)) => Some(true),
            _ => None,
        },
        E::Bin("||", a, b) => match (holds(a, off), holds(b, off)) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) => Some(false),
            _ => None,
        },
        E::Bin(op, a, b) => {
            let order = match (fold(&put(a, off))?, fold(&put(b, off))?) {
                (Const::I(a), Const::I(b)) => a.partial_cmp(&b),
                (Const::F(a), Const::F(b)) => a.partial_cmp(&b),
                (Const::B(a), Const::B(b)) => a.partial_cmp(&b),
                _ => None,
            }?;
            Some(match *op {
                "==" => order.is_eq(),
                "!=" => order.is_ne(),
                "<" => order.is_lt(),
                "<=" => order.is_le(),
                ">" => order.is_gt(),
                ">=" => order.is_ge(),
                _ => return None,
            })
        }
        _ => match fold(&put(e, off))? {
            Const::B(b) => Some(b),
            _ => None,
        },
    }
}

/// A number of turns has to say how large a turn is.
fn turn_hint(found: Dim, want: Dim) -> Option<String> {
    if !found.turns_into(want) {
        return None;
    }
    if found.0[5] == 0 {
        return Some("this has no angle in it. Multiply by `1rev` if it counts whole turns, or by `1rad`".into());
    }
    // `5mm/rev * 3.0`: the 3.0 is not yet a number of turns
    (found.0[5] < 0 && want.0[5] == 0).then(|| "this is still for each bit of angle. Multiply by an angle: `lead * 3rev`, `lead * turns * 1rev`, or `power / speed * 1rad` after dividing by one".into())
}

pub fn fold(e: &TE) -> Option<Const> {
    use Const::*;
    Some(match &e.kind {
        E::Int(n) => I(*n),
        E::Float(f) => F(*f),
        E::Bool(b) => B(*b),
        E::Retag(x) => fold(x)?,
        E::Neg(x) => match fold(x)? {
            I(n) => I(n.checked_neg()?),
            F(n) => F(-n),
            B(_) => return None,
        },
        E::Bin(op, a, b) => match (*op, fold(a)?, fold(b)?) {
            ("+", I(a), I(b)) => I(a.checked_add(b)?),
            ("-", I(a), I(b)) => I(a.checked_sub(b)?),
            ("*", I(a), I(b)) => I(a.checked_mul(b)?),
            ("/", I(a), I(b)) if b != 0 => I(a.checked_div(b)?),
            ("%", I(a), I(b)) if b != 0 => I(a.checked_rem(b)?),
            ("+", F(a), F(b)) => F(a + b),
            ("-", F(a), F(b)) => F(a - b),
            ("*", F(a), F(b)) => F(a * b),
            ("/", F(a), F(b)) => F(a / b),
            ("to", F(a), F(b)) => F(crate::units::to(a, b)),
            _ => return None,
        },
        _ => return None,
    })
}

impl Checker {
    pub fn new() -> Self {
        let sp = Span::default();
        let var = |n: &str, g: &[&str]| {
            (n.to_string(), g.iter().map(|g| TyEx::Name(g.to_string(), vec![], sp)).collect::<Vec<_>>(), sp)
        };
        let mk = |name: &str, g: &[&str], variants| {
            let generics = g.iter().map(|s| s.to_string()).collect();
            (name.to_string(), Rc::new(Enum { name: name.into(), generics, variants, span: sp }))
        };
        let enums = HashMap::from([
            mk("Option", &["T"], vec![var("some", &["T"]), var("none", &[])]),
            mk("Result", &["T", "E"], vec![var("ok", &["T"]), var("err", &["E"])]),
        ]);
        Checker {
            structs: frames::structs().into_iter().chain(io::structs()).map(|s| (s.name.clone(), Rc::new(s))).collect(),
            enums,
            ranges: HashMap::new(),
            consts: HashMap::new(),
            settings: vec![],
            unit_table: vec![],
            funcs: HashMap::new(),
            frames: HashMap::new(),
            insts: vec![],
            index: HashMap::new(),
            queue: VecDeque::new(),
            hang: vec![],
            cx: Ctx::default(),
            cur: 0,
            finite: HashSet::new(),
            plain: HashSet::new(),
            errors: vec![],
            files: vec![],
            recordings: vec![],
            tapes: vec![],
            families: vec![],
            wires: vec![],
            past: HashSet::new(),
            seen: None,
            together: HashSet::new(),
            products: HashMap::new(),
            tight: HashMap::new(),
            units: HashSet::new(),
            outer: vec![],
            values: HashMap::new(),
            via: HashMap::new(),
            asked: HashMap::new(),
            no_motor: HashSet::new(),
        }
    }

    pub fn program(&mut self, p: &Program) {
        self.units = p.units.clone();
        self.families = p.families.clone();
        for (of, n, at) in &p.tight {
            self.tight.entry((of.file, of.lo)).or_default().push((n.clone(), *at));
        }
        if let Err(e) = self.declare(p) {
            self.errors.push(*e);
            return;
        }
        if let Err(e) = self.topics(p) {
            self.errors.push(*e);
            return;
        }
        self.list_fns();
        self.text_fns();
        for f in &p.funcs {
            if f.generics.is_empty() {
                self.root_fn(f);
            }
        }
        for m in &p.machines {
            for f in crate::machine::lower(m).1 {
                self.root_fn(&f);
            }
        }
        for t in &p.tests {
            let f = Rc::new(t.clone());
            if let Err(e) = self.instance(&f, vec![], true) {
                self.errors.push(*e);
            }
        }
        while let Some((i, f)) = self.queue.pop_front() {
            if let Err(mut e) = self.body(i, &f) {
                if let Some((sensor, _)) = f.name.split_once("'rate'") {
                    // the function behind `changing by`: say it in the words of the test
                    let reads = self.insts[i].ret.clone();
                    if !matches!(reads, Ty::Qty(_) | Ty::F64) {
                        continue; // the `given` itself has the mistake
                    }
                    if e.span == f.span && matches!(e.code, "D010" | "D011") {
                        e.msg = format!("`{sensor}` reads `{reads}`, so it changes by `{reads}` in a second, and this rate is something else");
                        e.hint = Some("write the rate as what it gains in a second, `2cm/s`, or take it from a motor, `sent(lift)`".into());
                    } else if e.code == "D007" && e.hint.is_none() {
                        e.hint = Some("the rate is worked out later, while the clock of the test moves, so it can't use the variables of the test. Sensors, `sent(...)` and constants are there".into());
                    }
                }
                if let Some(at) = self.asked.get(&i) {
                    // a list helper is no place to send anybody to
                    e.notes.push(format!("found while checking `{}` for this list", self.title(i)));
                    e.span = *at;
                } else if !self.insts[i].args.is_empty() {
                    let a: Vec<String> =
                        f.generics.iter().zip(&self.insts[i].args).map(|(g, t)| format!("{g} = {t}")).collect();
                    e.notes.push(format!("in `{}` with {}", f.name, a.join(", ")));
                }
                self.errors.push(*e);
            }
            if self.insts.len() > 5000 {
                self.errors.push(*diag("D050", f.span, "this program makes too many copies of generic functions"));
                break;
            }
        }
        if self.errors.is_empty() {
            self.link_values();
            self.check_hangs();
            self.check_steady();
            self.check_rules();
        self.check_fresh();
        self.check_threads();
        self.check_io_threads();
            self.check_motors(p);
        }
        if self.errors.is_empty() {
            self.check_answers(p);
        }
        if self.errors.is_empty() {
            for m in &p.machines {
                if let Err(e) = self.explore(m) {
                    self.errors.push(*e);
                }
            }
        }
        let mut seen = HashSet::new();
        self.errors.retain(|e| seen.insert((e.code, e.span)));
        // the code behind such a motor compares and keeps its value, which would only add noise
        let no_motor = std::mem::take(&mut self.no_motor);
        self.errors.retain(|e| e.code == "D054" || !no_motor.contains(&e.span));
        self.errors.sort_by_key(|e| (e.span.file, e.span.lo));
    }

    fn root_fn(&mut self, f: &Func) {
        let f = self.funcs[&f.name].clone();
        if let Err(e) = self.instance(&f, vec![], false) {
            self.errors.push(*e);
        }
    }

    fn declare(&mut self, p: &Program) -> Res<()> {
        let mut names: HashMap<String, Span> = HashMap::new();
        for n in ["Option", "Result"].iter().chain(io::TYPES) {
            names.insert(n.to_string(), Span::default());
        }
        let mut claim = |n: &str, s: Span| match names.insert(n.to_string(), s) {
            Some(_) if n == "Option" || n == "Result" => err_hint("D005", s, format!("`{n}` is built in"), "pick another name, such as `Outcome`"),
            Some(_) if io::TYPES.contains(&n) => err_hint("D005", s, format!("`{n}` is built in"), format!("pick another name, such as `My{n}`")),
            Some(_) => err("D005", s, format!("`{n}` is declared twice")),
            None => Ok(()),
        };
        for s in &p.structs {
            claim(&s.name, s.span)?;
            self.structs.insert(s.name.clone(), Rc::new(s.clone()));
        }
        for m in &p.machines {
            claim(&m.name, m.span)?;
            let (s, fs) = crate::machine::lower(m);
            self.structs.insert(m.name.clone(), Rc::new(s));
            for f in fs {
                self.funcs.insert(f.name.clone(), Rc::new(f));
            }
        }
        for e in &p.enums {
            claim(&e.name, e.span)?;
            self.enums.insert(e.name.clone(), Rc::new(e.clone()));
        }
        for r in &p.ranges {
            claim(&r.name, r.span)?;
        }
        for (n, s) in &p.frames {
            claim(n, *s)?;
            self.frames.insert(n.clone(), *s);
        }
        for f in &p.funcs {
            if let (Role::Motor(..), Some(Param { ty: TyEx::Name(n, ..), span, .. })) = (f.role, f.params.first()) {
                if n.starts_with('\'') {
                    return err_hint("D055", *span, "a motor takes one number", "give each direction its own motor, as in `motor fn drive_x(v: Speed)`");
                }
            }
            if PRIMS.contains(&f.name.as_str()) || IK::parse(&f.name).is_some() || matches!(f.name.as_str(), "float" | "f32") {
                return err("D005", f.span, format!("`{}` is built in, so it can't be declared again", f.name));
            }
            if self.funcs.insert(f.name.clone(), Rc::new(f.clone())).is_some() {
                return err("D005", f.span, format!("function `{}` is declared twice", f.name));
            }
            if let Some((o, _)) = f.name.split_once('.') {
                if !self.structs.contains_key(o) && !self.enums.contains_key(o) {
                    return err("D007", f.span, format!("there is no struct or enum called `{o}`"));
                }
            }
        }
        for (n, ty, e, s) in &p.consts {
            claim(n, *s)?;
            let ty = ty.as_ref().map(|t| self.ty(t, &Subst::new())).transpose()?;
            let v = match &ty {
                Some(t) => self.want(e, t)?,
                None => self.check(e, H::None)?,
            };
            let kind = match (&v.kind, fold(&v)) {
                (E::Str(s), _) => E::Str(s.clone()),
                (_, Some(Const::I(n))) => E::Int(n),
                (_, Some(Const::F(n))) => E::Float(n),
                (_, Some(Const::B(n))) => E::Bool(n),
                _ => match self.frame_const(&v) {
                    Some(k) => k,
                    None => return err("D008", e.span, format!("the value of `{n}` has to be known at compile time")),
                },
            };
            self.consts.insert(n.clone(), te(kind, v.ty, *s));
        }
        self.unit_table = p.unit_table.clone();
        for (n, _, _, s) in &p.settings {
            claim(n, *s)?;
            if self.funcs.contains_key(n) {
                return err("D005", *s, format!("`{n}` is declared twice"));
            }
        }
        for r in &p.ranges {
            let lo = self.check(&r.lo, H::None)?;
            let hi = self.check(&r.hi, H::Ty(&lo.ty.clone()))?;
            let lo = if lo.ty == Ty::Int(INT) && hi.ty == Ty::F64 { self.check(&r.lo, H::Ty(&Ty::F64))? } else { lo };
            if lo.ty != hi.ty || !lo.ty.is_num() {
                return err("D010", r.span, format!("both ends of a range need the same type: `{}` and `{}`", lo.ty, hi.ty));
            }
            let (Some(a), Some(b)) = (fold(&lo), fold(&hi)) else {
                return err("D008", r.span, "both ends of a range have to be known at compile time");
            };
            if a > b {
                return err("D009", r.span, format!("the range `{}` is empty", r.name));
            }
            self.ranges.insert(r.name.clone(), RangeDef { base: lo.ty, lo: a, hi: b });
        }
        for (n, ty, e, s) in &p.settings {
            let ty = ty.as_ref().map(|t| self.ty(t, &Subst::new())).transpose()?;
            let v = match &ty {
                Some(t) => self.want(e, t)?,
                None => self.check(e, H::None)?,
            };
            let base = match &v.ty {
                Ty::Range(r) => self.ranges[&**r].base.clone(),
                t => t.clone(),
            };
            if !matches!(base, Ty::Int(_) | Ty::F64 | Ty::Qty(_) | Ty::Bool | Ty::Str) {
                return err_hint("D094", *s, format!("`{n}` is a `{}`, and a setting is written as one word when the program starts", v.ty), "a setting is a number, a measurement, a `bool` or a text");
            }
            let kind = match (&v.kind, fold(&v)) {
                (E::Str(s), _) => E::Str(s.clone()),
                (_, Some(Const::I(n))) => E::Int(n),
                (_, Some(Const::F(n))) => E::Float(n),
                (_, Some(Const::B(n))) => E::Bool(n),
                _ => return err_hint("D094", e.span, format!("the value of `{n}` has to be written out here"), "it is what the setting is when nothing else is said, so it can't come from a sensor or a function"),
            };
            self.settings.push(Setting { name: n.clone(), value: te(kind, v.ty, *s), written: e.span });
        }
        let structs: Vec<Rc<Struct>> = p.structs.iter().map(|s| &s.name).chain(p.machines.iter().map(|m| &m.name)).map(|n| self.structs[n].clone()).collect();
        for s in structs {
            let sub: Subst = s.generics.iter().map(|g| (g.clone(), Ty::Unit)).collect();
            for (n, t, at) in &s.fields {
                let t = self.ty(t, &sub)?;
                if s.machine && self.holds_fn(&t) {
                    return err_hint("D080", *at, format!("a machine can't hold a function value yet, and `{n}` would"), "every state of a machine is looked at before the program runs, and a function value can't be followed there. Keep it in a variable next to the machine");
                }
            }
        }
        for e in &p.enums {
            let sub: Subst = e.generics.iter().map(|g| (g.clone(), Ty::Unit)).collect();
            for t in e.variants.iter().flat_map(|v| &v.1) {
                self.ty(t, &sub)?;
            }
        }
        Ok(())
    }

    // ---- types ----

    /// The least room that a value of this type takes, in bytes.
    fn least(&mut self, t: &Ty) -> u64 {
        match t {
            Ty::Int(k) => k.bits as u64 / 8,
            Ty::F32 => 4,
            Ty::Bool => 1,
            Ty::Unit | Ty::Never => 0,
            Ty::Fn(..) => 12,
            Ty::Array(x, n) => self.least(x).saturating_mul(*n),
            Ty::Range(n) => match self.ranges.get(&**n).map(|r| r.base.clone()) {
                Some(base) => self.least(&base),
                None => 1,
            },
            Ty::Named(..) if self.variants(t).map_or(true, |v| v.is_empty()) => {
                let fields = self.fields(t).unwrap_or_default();
                fields.iter().map(|f| self.least(&f.1)).fold(0, u64::saturating_add)
            }
            _ => 8,
        }
    }

    pub fn ty(&mut self, t: &TyEx, sub: &Subst) -> Res<Ty> {
        Ok(match t {
            TyEx::Qty(d) if d.is_none() => Ty::F64,
            TyEx::Qty(d) => Ty::Qty(*d),
            TyEx::Unit => Ty::Unit,
            TyEx::List(t) => Ty::List(Rc::new(self.ty(t, sub)?)),
            TyEx::Array(t, n, s) => {
                let x = self.ty(t, sub)?;
                // an array stands in the function that has it, and a stack is a few megabytes
                let bytes = self.least(&x).saturating_mul(*n);
                if bytes > 1 << 20 {
                    let mb = (bytes as f64 / 1e6).round().max(2.0);
                    let fix = format!("a list has its room elsewhere: `[{x}]`, made with `[value; {n}]`");
                    return err_hint("D003", *s, format!("this array takes {mb} MB, and an array can take 1 MB"), fix);
                }
                Ty::Array(Rc::new(x), *n)
            }
            TyEx::Map(k, v, s) => {
                let (k, v) = (self.ty(k, sub)?, self.ty(v, sub)?);
                self.check_key(&k, *s)?;
                Ty::Map(Rc::new(k), Rc::new(v))
            }
            TyEx::Opt(t) => Ty::option(self.ty(t, sub)?),
            TyEx::Fallible(t, e) => Ty::result(self.ty(t, sub)?, self.ty(e, sub)?),
            TyEx::Fn(a, r) => {
                let a = a.iter().map(|t| self.ty(t, sub)).collect::<Res<Vec<_>>>()?;
                Ty::Fn(a.into(), Rc::new(self.ty(r, sub)?))
            }
            TyEx::Name(n, args, span) => {
                if let Some(t) = sub.get(n) {
                    return Ok(t.clone());
                }
                if let Some(kind) = n.strip_prefix('\'') {
                    return self.frame_type(kind, args, sub, *span);
                }
                // what a sensor reads, for the function behind `changing by`
                if let Some(d) = n.strip_suffix("'reading").and_then(|s| self.funcs.get(s).cloned()) {
                    let t = self.ty(&d.ret, sub)?;
                    return Ok(t.as_option().cloned().unwrap_or(t));
                }
                if matches!(n.as_str(), "vector" | "point" | "pose") {
                    return err_hint("D062", *span, format!("`{n}` is not a type by itself"), "a place is a `point in Base`, a vector has its unit, as in `m/s in Base`, and the way between two frames is a `Camera to Base`");
                }
                if self.frames.contains_key(n) {
                    return err_hint("D062", *span, format!("`{n}` is a frame, not a type"), format!("a place in it is a `point in {n}`, and a vector has its unit: `m/s in {n}`"));
                }
                let simple = match n.as_str() {
                    "float" | "f64" => Some(Ty::F64),
                    "f32" => Some(Ty::F32),
                    "bool" => Some(Ty::Bool),
                    "str" => Some(Ty::Str),
                    _ => IK::parse(n).map(Ty::Int).or_else(|| self.ranges.contains_key(n).then(|| Ty::Range(n.as_str().into()))),
                };
                let want = match (&simple, self.structs.get(n), self.enums.get(n)) {
                    (Some(_), ..) => 0,
                    (_, Some(s), _) => s.generics.len(),
                    (_, _, Some(e)) if n != "Option" && n != "Result" => e.generics.len(),
                    _ => return self.unknown_type(n, *span),
                };
                if want != args.len() {
                    return err("D012", *span, format!("`{n}` takes {want} type arguments, found {}", args.len()));
                }
                if let Some(t) = simple {
                    return Ok(t);
                }
                let args = args.iter().map(|a| self.ty(a, sub)).collect::<Res<Vec<_>>>()?;
                let t = Ty::Named(n.as_str().into(), args.into());
                if let Err(mut d) = self.check_finite(&t, &mut vec![], *span) {
                    // a key that came in as a type parameter: the mistake is here
                    if d.code == "D072" {
                        d.notes.push(format!("the map is at @{}:{}@", d.span.file, d.span.lo));
                        d.span = *span;
                    }
                    return Err(d);
                }
                t
            }
        })
    }

    fn unknown_type<T>(&self, n: &str, span: Span) -> Res<T> {
        let hint = match n {
            "String" | "string" => Some("the text type is `str`"),
            "Vec" | "List" | "list" => Some("a list of numbers is `[int]`"),
            "double" => Some("use `float`"),
            "Option" => Some("an optional number is `int?`"),
            "Result" => Some("a number or an error is `int ! MyError`"),
            "boolean" => Some("use `bool`"),
            _ => None,
        };
        let mut d = diag("D007", span, format!("unknown type `{n}`"));
        d.hint = hint.map(String::from);
        Err(d)
    }

    fn check_finite(&mut self, t: &Ty, path: &mut Vec<Ty>, span: Span) -> Res<()> {
        let Ty::Named(..) = t else {
            if let Ty::Array(x, _) = t {
                return self.check_finite(x, path, span);
            }
            return Ok(());
        };
        if self.finite.contains(t) {
            return Ok(());
        }
        if path.contains(t) || path.len() > 60 {
            return err_hint("D013", span, format!("`{t}` contains itself, so it would never end"), "hold it in a list: `[T]`");
        }
        path.push(t.clone());
        for x in self.parts(t)? {
            self.check_finite(&x, path, span)?;
        }
        path.pop();
        self.finite.insert(t.clone());
        Ok(())
    }

    fn parts(&mut self, t: &Ty) -> Res<Vec<Ty>> {
        let Ty::Named(n, _) = t else { return Ok(vec![]) };
        if self.structs.contains_key(&**n) {
            return Ok(self.fields(t)?.into_iter().map(|f| f.1).collect());
        }
        Ok(self.variants(t)?.into_iter().flat_map(|v| v.1).collect())
    }

    fn sub_of(generics: &[String], args: &[Ty]) -> Subst {
        generics.iter().cloned().zip(args.iter().cloned()).collect()
    }

    /// Reads a type without the endless-type check, which would recurse.
    fn raw_ty(&mut self, t: &TyEx, sub: &Subst) -> Res<Ty> {
        match t {
            TyEx::Name(n, _, _) if n.starts_with('\'') => self.ty(t, sub),
            TyEx::Name(n, args, _) if !sub.contains_key(n) && (self.structs.contains_key(n) || self.enums.contains_key(n)) => {
                let args = args.iter().map(|a| self.raw_ty(a, sub)).collect::<Res<Vec<_>>>()?;
                Ok(Ty::Named(n.as_str().into(), args.into()))
            }
            TyEx::List(t) => Ok(Ty::List(Rc::new(self.raw_ty(t, sub)?))),
            TyEx::Array(t, n, _) => Ok(Ty::Array(Rc::new(self.raw_ty(t, sub)?), *n)),
            TyEx::Map(k, v, s) => {
                let (k, v) = (self.raw_ty(k, sub)?, self.raw_ty(v, sub)?);
                self.check_key(&k, *s)?;
                Ok(Ty::Map(Rc::new(k), Rc::new(v)))
            }
            TyEx::Opt(t) => Ok(Ty::option(self.raw_ty(t, sub)?)),
            TyEx::Fallible(t, e) => Ok(Ty::result(self.raw_ty(t, sub)?, self.raw_ty(e, sub)?)),
            // a function that takes the struct it is a field of
            TyEx::Fn(a, r) => {
                let a = a.iter().map(|t| self.raw_ty(t, sub)).collect::<Res<Vec<_>>>()?;
                Ok(Ty::Fn(a.into(), Rc::new(self.raw_ty(r, sub)?)))
            }
            _ => self.ty(t, sub),
        }
    }

    pub fn fields(&mut self, t: &Ty) -> Res<Vec<(String, Ty)>> {
        let Ty::Named(n, args) = t else { return Ok(vec![]) };
        let Some(s) = self.structs.get(&**n).cloned() else { return Ok(vec![]) };
        let sub = Self::sub_of(&s.generics, args);
        s.fields.iter().map(|(f, t, _)| Ok((f.clone(), self.raw_ty(t, &sub)?))).collect()
    }

    pub fn variants(&mut self, t: &Ty) -> Res<Vec<(String, Vec<Ty>)>> {
        let Ty::Named(n, args) = t else { return Ok(vec![]) };
        let Some(e) = self.enums.get(&**n).cloned() else { return Ok(vec![]) };
        let sub = Self::sub_of(&e.generics, args);
        e.variants
            .iter()
            .map(|(v, ts, _)| Ok((v.clone(), ts.iter().map(|t| self.raw_ty(t, &sub)).collect::<Res<Vec<_>>>()?)))
            .collect()
    }

    pub fn needs_drop(&mut self, t: &Ty) -> bool {
        match t {
            Ty::Str | Ty::List(_) | Ty::Map(..) | Ty::Fn(..) => true,
            Ty::Array(t, _) => self.needs_drop(t),
            Ty::Named(..) if io::is_handle(t).is_some() => true,
            Ty::Named(..) => self.parts(t).unwrap_or_default().iter().any(|p| self.needs_drop(p)),
            _ => false,
        }
    }

    /// Enums without payloads are plain numbers in C.
    pub fn plain_enum(&mut self, t: &Ty) -> bool {
        matches!(t, Ty::Named(n, _) if self.enums.contains_key(&**n))
            && self.variants(t).unwrap_or_default().iter().all(|v| v.1.is_empty())
    }

    /// Is this a struct that lists keep in columns?
    pub fn columns(&self, t: &Ty) -> bool {
        matches!(t, Ty::Named(n, _) if self.structs.get(&**n).map_or(false, |s| s.columns))
    }

    pub fn is_scalar(&mut self, t: &Ty) -> bool {
        match t {
            Ty::Str | Ty::List(_) | Ty::Array(..) | Ty::Map(..) | Ty::Fn(..) => false,
            Ty::Named(..) => self.plain_enum(t),
            _ => true,
        }
    }

    pub fn by_value(&mut self, t: &Ty) -> bool {
        matches!(t, Ty::Str | Ty::List(_) | Ty::Fn(..)) || self.is_scalar(t)
    }

    pub fn base(&self, t: &Ty) -> Ty {
        match t {
            Ty::Range(n) => self.ranges[&**n].base.clone(),
            t => t.clone(),
        }
    }

    /// What a literal should aim for when this type is expected.
    fn lit(&self, h: H) -> Option<Ty> {
        let H::Ty(t) = h else { return None };
        if let Some(t) = t.as_option().or(t.as_result().map(|r| r.0)) {
            return self.lit(H::Ty(t));
        }
        Some(self.base(t))
    }

    // ---- functions ----

    fn instance(&mut self, f: &Rc<Func>, args: Vec<Ty>, test: bool) -> Res<usize> {
        let key = (f.name.clone(), args.clone());
        if !test {
            if let Some(i) = self.index.get(&key) {
                return Ok(*i);
            }
        }
        let sub = Self::sub_of(&f.generics, &args);
        let mut vars = vec![];
        let mut params = vec![];
        for p in &f.params {
            let ty = self.ty(&p.ty, &sub)?;
            let ptr = p.mode == Mode::Mut || (p.mode == Mode::Borrow && !self.by_value(&ty));
            let owned = p.mode == Mode::Own;
            if f.machine.is_some() && self.holds_fn(&ty) {
                return err_hint("D080", p.span, "an action of a machine can't take a function value yet", "every state of a machine is looked at before the program runs, and a function value can't be followed there");
            }
            params.push((vars.len(), p.mode));
            vars.push(Var { name: p.name.clone(), ty, mutable: p.mode != Mode::Borrow, ptr, owned, moved: false });
        }
        let ret = self.ty(&f.ret, &sub)?;
        let i = self.insts.len();
        self.insts.push(FnInst { name: f.name.clone(), args, params, ret, vars, body: HB::default(), test, ext: f.ext, role: f.role, held: 0, anon: false });
        self.hang.push(Hang::default());
        if !test {
            self.index.insert(key, i);
        }
        if f.ext {
            self.check_extern(i, f)?;
        } else {
            if f.role == Role::Export {
                self.check_export(i, f)?;
            }
            self.queue.push_back((i, f.clone()));
        }
        Ok(i)
    }

    /// One of a group is called by the name of the group, as it is written.
    fn shown(&self, name: &str) -> String {
        self.families.iter().find(|g| g.members.iter().any(|m| m.0 == name)).map_or(name, |g| &g.name).to_string()
    }

    /// A motor gets its `off` value when its rule doesn't hold, so the rule can't
    /// have anything against that value.
    fn check_motors(&mut self, p: &Program) {
        for f in p.funcs.iter().filter(|f| matches!(f.role, Role::Motor(..))) {
            let name = f.name.split('\'').next().unwrap();
            let last = |part: &str| self.insts.iter().find(|i| i.name == format!("{name}'{part}")).and_then(|i| i.body.tail.as_deref().or(i.body.stmts.last().and_then(|s| if let HS::Expr(e) = s { Some(e) } else { None })));
            let Some(E::Call(_, off)) = last("off").map(|e| &e.kind) else { continue };
            if fold(&off[0].1).is_none() {
                self.errors.push(*diag_hint("D060", off[0].1.span, format!("the `off` value of `{}` has to be fixed", self.shown(name)), "it is needed after a crash, when nothing can be worked out any more. Write the value itself"));
                continue;
            }
            // every rule that looks at the value stands for itself
            let (mut parts, mut todo) = (vec![], vec![]);
            todo.extend((0..).map_while(|k| last(&format!("when{k}"))).collect::<Vec<_>>().into_iter().rev());
            while let Some(e) = todo.pop() {
                match &e.kind {
                    E::Bin("&&", a, b) => todo.extend([&**b, &**a]),
                    _ => parts.push(e),
                }
            }
            let refuses = parts.into_iter().any(|part| {
                let mut asks = false;
                visit_expr(part, &mut |e| {
                    asks |= matches!(e.kind, E::Var(0) | E::Move(0));
                    true
                });
                asks && holds(part, &off[0].1) != Some(true)
            });
            if refuses {
                let v = &f.params[0].name;
                self.errors.push(*diag_hint("D059", f.span, format!("the rule of `{}` can refuse its own `off` value", self.shown(name)), format!("`off` is what the motor gets when the rule doesn't hold and when the program crashes. Pick a value that is safe at any time, and allow it with `{v} == ... ||` at the start of every `when` that looks at `{v}`. If it's wrong after a normal end, write `off ... on crash`")));
            }
        }
    }

    /// A motor that says no has to be heard. Its answer can be dropped only
    /// where it can't be a no: the value is its `off` value, or it has no rule.
    fn check_answers(&mut self, p: &Program) {
        let mut motors: HashMap<&str, Option<Const>> = HashMap::new();
        for f in p.funcs.iter().filter(|f| matches!(f.role, Role::Motor(..))) {
            let name = f.name.split('\'').next().unwrap();
            let last = |part: &str| self.insts.iter().find(|i| i.name == format!("{name}'{part}")).and_then(|i| i.body.tail.as_deref().or(i.body.stmts.last().and_then(|s| if let HS::Expr(e) = s { Some(e) } else { None })));
            if (0..).map_while(|k| last(&format!("when{k}"))).all(|e| matches!(e.kind, E::Bool(true))) {
                continue;
            }
            let off = match last("off").map(|e| &e.kind) {
                Some(E::Call(_, off)) => fold(&off[0].1),
                _ => None,
            };
            motors.insert(name, off);
        }
        // one of a group that is picked by a value says no like any of them
        for g in p.families.iter().filter(|g| g.motor) {
            if let Some(off) = motors.get(g.members[0].0.as_str()).cloned() {
                motors.insert(g.name.as_str(), off);
            }
        }
        // what a statement gives is dropped, and so is the last line of each
        // block that stands for it
        fn dropped<'a>(e: &'a TE, out: &mut Vec<&'a TE>) {
            let mut end = |b: &'a HB| {
                if let Some(e) = &b.tail {
                    dropped(e, out)
                }
            };
            match &e.kind {
                E::Call(..) => out.push(e),
                E::If(_, a, b) | E::Within(_, a, b) => {
                    end(a);
                    end(b)
                }
                E::Match(_, _, arms) => arms.iter().for_each(|a| end(&a.1)),
                E::Block(b) | E::Arena(b) => end(b),
                _ => {}
            }
        }
        let mut found = vec![];
        for inst in self.insts.iter().filter(|i| !i.name.contains('\'')) {
            walk(&inst.body, &mut |n| {
                if let Node::Stmt(HS::Expr(e)) = n {
                    let mut calls = vec![];
                    dropped(e, &mut calls);
                    for c in calls {
                        let E::Call(f, args) = &c.kind else { continue };
                        let name = self.insts[*f].name.as_str();
                        let Some(off) = motors.get(name) else { continue };
                        // one of a group that is picked by a value has that value first
                        let value = args.last().and_then(|a| fold(&a.1));
                        if off.is_none() || *off != value {
                            found.push((name.to_string(), c.span));
                        }
                    }
                }
                true
            });
        }
        for (name, span) in found {
            // one of a group is written with the name of the group
            let name = self.shown(&name);
            self.errors.push(*diag_hint("D081", span, format!("`{name}` can say no, and the answer is ignored"), format!("use the answer, as in `if !{name}(...) {{ ... }}`, or write `let _ = {name}(...)` where a no doesn't matter")));
        }
    }

    /// Every function that `f` can end up in, with `f` itself only if it does.
    pub fn reach(&self, f: usize) -> HashSet<usize> {
        let (mut all, mut todo) = (HashSet::new(), vec![f]);
        while let Some(f) = todo.pop() {
            let h = &self.hang[f];
            todo.extend(h.calls.iter().copied().chain(h.guarded.iter().map(|g| g.0)).filter(|g| all.insert(*g)));
        }
        all
    }

    /// Rules look at sensors from the main thread, so nothing else may.
    fn check_threads(&mut self) {
        for i in 0..self.insts.len() {
            for (g, span) in self.hang[i].shared.clone() {
                let mut all = self.reach(g);
                all.insert(g);
                let mut hw: Vec<usize> = all.into_iter().filter(|f| matches!(self.insts[*f].role, Role::Motor(..) | Role::Sensor(..) | Role::Sent)).collect();
                hw.sort();
                if let Some(f) = hw.first() {
                    let n = self.insts[*f].name.split('\'').next().unwrap().to_string();
                    let mut d = diag_hint("D053", span, format!("a parallel loop can't use `{n}`, motors and sensors belong to one thread"), "work the values out in the loop, and use the motor or sensor before or after it");
                    d.notes.extend(self.via_note(span, g));
                    self.errors.push(*d);
                }
            }
        }
    }

    /// `topic "joint_states" sensor_msgs/JointState.position[j]`: each motor and
    /// sensor gets its own place in the message, and no two motors the same one.
    fn topics(&mut self, p: &Program) -> Res<()> {
        let mut all: Vec<Wire> = vec![];
        for w in &p.wires {
            let by = w.path.iter().find_map(|s| if let Seg::By(n) = s { Some(n.clone()) } else { None });
            let Some(g) = self.families.iter().find(|g| g.name == w.of) else {
                if let Some(n) = by {
                    return err_hint("D097", w.span, format!("`{n}` is not a number"), format!("`{}` is at one place of the message, as in `position[2]`. A name there is for a group, `sensor fn angle(j: Joint) -> rad?`", w.of));
                }
                all.push(w.clone());
                continue;
            };
            if let Some(n) = by.filter(|n| !g.by.iter().any(|b| b.0 == *n)) {
                let its: Vec<String> = g.by.iter().map(|b| format!("`{}`", b.0)).collect();
                return err_hint("D097", w.span, format!("`{n}` doesn't say which of `{}` this is", w.of), format!("that is {}", its.join(" and ")));
            }
            for (member, which) in &g.members {
                let at = |n: &str| which[g.by.iter().position(|b| b.0 == n).unwrap()];
                let path = w.path.iter().map(|s| if let Seg::By(n) = s { Seg::At(at(n)) } else { s.clone() }).collect();
                let named = member.strip_prefix(&format!("{}_", g.name)).map(str::to_string);
                all.push(Wire { of: member.clone(), path, named, ..w.clone() });
            }
        }
        for (i, a) in all.iter().enumerate() {
            for b in &all[..i] {
                if a.topic != b.topic {
                    continue;
                }
                let (first, second) = (self.shown(&b.of), self.shown(&a.of));
                if (&a.package, &a.message) != (&b.package, &b.message) {
                    return err_hint("D097", a.span, format!("`{}` is a `{}/{}` for `{first}` and a `{}/{}` here", a.topic, b.package, b.message, a.package, a.message), "a topic has one kind of message");
                }
                let motor = |n: &str| self.funcs.contains_key(&format!("{n}'run"));
                if motor(&a.of) != motor(&b.of) {
                    return err_hint("D097", a.span, format!("`{}` is read by a sensor and written by a motor", a.topic), "the node would hear itself. A topic goes one way");
                }
                if motor(&a.of) && a.path == b.path {
                    let same = if first == second { format!("two of `{first}`") } else { format!("`{first}` and `{second}`") };
                    return err_hint("D097", a.span, format!("{same} would write the same field of `{}`", a.topic), "give each its own field, or its own place in a list: `data[j]`");
                }
            }
        }
        self.wires = all;
        Ok(())
    }

    /// Only values that mean the same thing in C can go there and back.
    fn check_extern(&mut self, i: usize, f: &Func) -> Res<()> {
        if matches!(f.role, Role::Given | Role::Changing | Role::Age | Role::Past | Role::Sent | Role::Missed | Role::Rest | Role::Log) {
            return Ok(()); // these never reach C, and the motor or sensor itself is checked
        }
        let name = f.name.split('\'').next().unwrap();
        if let Role::Motor(off, when, _) = f.role {
            let (p, t) = (&f.params[0], self.insts[i].vars[0].ty.clone());
            let unit = if let Ty::Qty(d) = &t { d.name() } else { String::new() };
            if t.is_num() {
                self.errors.push(*diag_hint("D055", p.span, format!("how far may `{}` go?", p.name), format!("give it a range type: `type Limit = 0{unit}..=10{unit}`, and then `{}: Limit`", p.name)));
            }
            if !when {
                self.errors.push(*diag_hint("D056", f.span, format!("when may `{}` run?", self.shown(name)), "add `when` and what has to be true, for example `when lid_closed()`. Write `when true` if there is no such rule"));
            }
            if !off {
                let zero = if t == Ty::Bool { "false".into() } else { format!("0{unit}") };
                self.errors.push(*diag_hint("D057", f.span, format!("what should `{}` do when the program ends or crashes?", self.shown(name)), format!("add `off` and the safe value, for example `off {zero}`")));
            }
        }
        if let Role::Sensor(fresh) = f.role {
            let maybe = self.insts[i].ret.as_option().is_some();
            if maybe && !fresh {
                return err_hint("D058", f.span, format!("how long is a reading from `{}` good for?", self.shown(name)), "add `fresh` and a time, for example `fresh 200ms`. It gives the last reading until then, and `none` after that");
            }
            if !maybe && fresh {
                return err_hint("D058", f.span, format!("`{}` always gives a reading, so it needs no `fresh`", self.shown(name)), "a sensor that can miss a reading gives `T?`, for example `-> mm? fresh 200ms`");
            }
        }
        let hint = "numbers, measurements, `bool`, points, vectors and the way from one frame to another can, and `T?` can come back";
        // three numbers in C, or seven for the way from one frame to another
        let three = |t: &Ty| framed(t).is_some();
        for (p, (v, _)) in f.params.iter().zip(self.insts[i].params.clone()) {
            let t = self.insts[i].vars[v].ty.clone();
            if three(&t) && p.mode == Mode::Borrow && f.role == Role::Plain {
                continue;
            }
            if three(&t) && matches!(f.role, Role::Sensor(_)) {
                return err_hint("D054", p.span, format!("a sensor can't be asked with a `{t}`"), "ask it with plain numbers, or make it an `extern fn`");
            }
            if self.holds_fn(&t) {
                self.no_motor.insert(f.span);
                let is = if matches!(t, Ty::Fn(..)) { "is" } else { "holds" };
                return err_hint("D054", p.span, format!("`{}` {is} a function value, and C can't call one", p.name), "C doesn't know what the function holds or how to give it its values. Call it on this side, and pass C the numbers");
            }
            if p.mode != Mode::Borrow || !self.is_scalar(&t) || t == Ty::Unit || matches!(t, Ty::Named(..)) {
                return err_hint("D054", p.span, format!("`{}` can't be passed to C", p.name), hint);
            }
        }
        let r = self.insts[i].ret.clone();
        let one = r.as_option().unwrap_or(&r);
        if let Ty::Range(n) = one {
            return err_hint("D054", f.span, format!("C can't promise that a value stays inside `{n}`"), format!("return the plain type, and use `{n}.clamp(...)` or `{n}.check(...)`"));
        }
        if self.holds_fn(&r) {
            return err_hint("D054", f.span, "a function value can't come back from C", "a function value holds what it uses, and only this side knows how. Give back a number that says which function is meant");
        }
        if !(matches!(one, Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_) | Ty::Bool | Ty::Unit) || three(one)) || (*one == Ty::Unit && r != Ty::Unit) {
            return err_hint("D054", f.span, format!("`{r}` can't come back from C"), hint);
        }
        Ok(())
    }

    /// What C code calls has to fit into C, and nothing it passes can be trusted.
    fn check_export(&mut self, i: usize, f: &Func) -> Res<()> {
        let hint = "numbers, measurements, `bool`, points and vectors can, and `T?` can go back";
        // three numbers in C
        let three = |t: &Ty| matches!(framed(t), Some(frames::Framed::Vector(..) | frames::Framed::Point(_)));
        for (p, (v, _)) in f.params.iter().zip(self.insts[i].params.clone()) {
            let t = self.insts[i].vars[v].ty.clone();
            if let Ty::Range(n) = &t {
                return err_hint("D054", p.span, format!("C can't promise that `{}` is inside `{n}`", p.name), format!("take the plain type, and use `{n}.clamp(...)` or `{n}.check(...)`"));
            }
            if three(&t) && p.mode == Mode::Borrow {
                continue;
            }
            if framed(&t).is_some() {
                return err_hint("D054", p.span, format!("`{}` can't come from C yet", p.name), "take the place and the turn as numbers and make it inside, as in `Camera.on(Base, x, y, z, qx, qy, qz, qw)`");
            }
            if self.holds_fn(&t) {
                let is = if matches!(t, Ty::Fn(..)) { "is" } else { "holds" };
                return err_hint("D054", p.span, format!("`{}` {is} a function value, and C has none to give", p.name), "take a number that says which function is meant, and pick the function on this side");
            }
            if p.mode != Mode::Borrow || !matches!(t, Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_) | Ty::Bool) {
                return err_hint("D054", p.span, format!("`{}` can't come from C", p.name), hint);
            }
        }
        let r = self.insts[i].ret.clone();
        let one = r.as_option().unwrap_or(&r);
        if self.holds_fn(&r) {
            return err_hint("D054", f.span, "a function value can't go back to C", "C can't call it or free what it holds. Give back what the function works out");
        }
        if !(matches!(one, Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_) | Ty::Bool | Ty::Unit | Ty::Range(_)) || three(one)) || (*one == Ty::Unit && r != Ty::Unit) {
            return err_hint("D054", f.span, format!("`{r}` can't go back to C"), hint);
        }
        Ok(())
    }

    fn body(&mut self, i: usize, f: &Rc<Func>) -> Res<()> {
        let inst = &self.insts[i];
        let ret = inst.ret.clone();
        self.cx = Ctx {
            scope: inst.vars.iter().enumerate().map(|(i, v)| (v.name.clone(), i)).collect(),
            vars: inst.vars.clone(),
            ret: Some(ret.clone()),
            subst: Self::sub_of(&f.generics, &inst.args),
            machine: f.machine.clone(),
            is_test: inst.test,
            rule: f.name.contains("'when"),
            ..Ctx::default()
        };
        self.hang[i] = Hang::default();
        self.cur = i;
        self.saw_body(f);
        let h = if ret == Ty::Unit { H::Discard } else { H::Ty(&ret) };
        // an editor has nothing to show inside a list helper
        let seen = if self.is_list_fn(i) { self.seen.take() } else { None };
        let r = self.block(&f.body, h);
        if seen.is_some() {
            self.seen = seen;
        }
        let (body, _) = r?;
        self.insts[i].body = body;
        self.insts[i].vars = std::mem::take(&mut self.cx.vars);
        Ok(())
    }

    /// A loop inside a called function can't see the caller's time limit.
    fn check_hangs(&mut self) {
        fn hangs(c: &Checker, f: usize, path: &mut Vec<usize>, memo: &mut HashMap<usize, bool>) -> bool {
            if path.contains(&f) {
                return true;
            }
            if let Some(b) = memo.get(&f) {
                return *b;
            }
            path.push(f);
            let b = c.hang[f].loops || c.hang[f].calls.iter().any(|g| hangs(c, *g, path, memo));
            path.pop();
            memo.insert(f, b);
            b
        }
        let mut memo = HashMap::new();
        for i in 0..self.insts.len() {
            for (g, span) in self.hang[i].guarded.clone() {
                if hangs(self, g, &mut vec![], &mut memo) {
                    let n = self.title(g);
                    let mut d = diag("D032", span, format!("`{n}` can loop forever, so this time limit can't stop it"));
                    d.hint = Some(format!("give the loop in `{n}` its own `within`, or move the loop into this block"));
                    d.notes.extend(self.via_note(span, g));
                    self.errors.push(*d);
                }
            }
        }
    }

    // ---- variables and moves ----

    fn add_var(&mut self, name: &str, ty: Ty, mutable: bool, ptr: bool, owned: bool) -> usize {
        let i = self.cx.vars.len();
        // names that the compiler made up have a `'`, which C doesn't take
        self.cx.vars.push(Var { name: name.replace('\'', "_"), ty, mutable, ptr, owned, moved: false });
        if name != "_" {
            self.cx.scope.push((name.into(), i));
        }
        self.saw_var(i);
        i
    }

    fn lookup(&self, n: &str) -> Option<usize> {
        let here = self.cx.scope.iter().rev().find(|s| s.0 == n).map(|s| s.1);
        here.or_else(|| self.cx.held.iter().find(|h| h.0 == n).map(|h| h.1))
    }

    fn scoped<T>(&mut self, f: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        let (a, b) = (self.cx.scope.len(), self.cx.frozen.len());
        let r = f(self);
        self.cx.scope.truncate(a);
        self.cx.frozen.truncate(b);
        r
    }

    fn check_frozen(&self, v: usize, path: &[Step], span: Span) -> Res<()> {
        if let Some((_, _, why)) = self.cx.frozen.iter().find(|f| f.0 == v && f.1.iter().zip(path).all(|(a, b)| a == b)) {
            let n = &self.cx.vars[v].name;
            return err_hint("D042", span, format!("`{n}` can't change here: {why}"), format!("work on `{n}.copy()`, or change it afterwards"));
        }
        Ok(())
    }

    /// Turns a use into a transfer of ownership.
    fn consume(&mut self, e: TE) -> Res<TE> {
        if !is_place(&e) || !self.needs_drop(&e.ty) {
            return Ok(e);
        }
        let E::Var(v) = e.kind else {
            return err_hint("D041", e.span, "this value belongs to something else, so it can't be taken out", "take a copy with `.copy()`");
        };
        let var = &self.cx.vars[v];
        if !var.owned {
            let n = var.name.clone();
            if self.cx.held.iter().any(|h| h.1 == v) {
                return err_hint("D041", e.span, format!("`{n}` stays with this function for its next call, so it can't be given away"), format!("use `{n}.copy()`"));
            }
            let own = if self.cx.anon { String::new() } else { format!(", or declare the parameter as `own {n}`") };
            return err_hint("D041", e.span, format!("`{n}` is borrowed, so it can't be given away"), format!("use `{n}.copy()`{own}"));
        }
        if self.cx.par.map_or(false, |p| v < p.0) {
            return err_hint("D053", e.span, "a parallel loop can't give this away, every item would need it", "take a copy with `.copy()`");
        }
        if self.cx.arena.map_or(false, |a| v < a) {
            return err_hint("D052", e.span, "this was made outside the arena, so it can't be given away inside it", "take a copy with `.copy()`");
        }
        self.check_frozen(v, &[], e.span)?;
        self.cx.vars[v].moved = true;
        self.cx.flow.moved.insert(v, e.span);
        self.cx.log.push((v, e.span));
        Ok(te(E::Move(v), e.ty, e.span))
    }

    fn check_mutable(&mut self, e: &TE) -> Res<()> {
        self.check_change(e, &e.ty)
    }

    /// `part` is the type of what really changes: a loop only changes items.
    fn check_change(&mut self, e: &TE, part: &Ty) -> Res<()> {
        let Some((v, path)) = root(e) else {
            return err("D043", e.span, "this is not a variable, so it can't change");
        };
        if self.cx.par.map_or(false, |p| v < p.0) {
            let n = &self.cx.vars[v].name;
            return err_hint(
                "D053",
                e.span,
                format!("`{n}` is shared by all threads, so a parallel loop can't change it"),
                "keep the result in the item, and collect it after the loop",
            );
        }
        if self.cx.arena.map_or(false, |a| v < a) && self.needs_drop(part) {
            let n = &self.cx.vars[v].name;
            return err_hint(
                "D052",
                e.span,
                format!("`{n}` lives longer than the arena, so it can't hold memory from it"),
                "numbers can leave the arena, text, lists and maps can't",
            );
        }
        let var = &self.cx.vars[v];
        if self.cx.held.iter().any(|h| h.1 == v) {
            let n = var.name.clone();
            return err_hint("D078", e.span, format!("`{n}` is this function's own copy, so changing it would change nothing outside"), format!("give the new value back as the result, and assign it where the function is called: `{n} = f(...)`"));
        }
        if self.cx.anon && v < self.cx.takes {
            let n = var.name.clone();
            let copy = if self.needs_drop(part) { ".copy()" } else { "" };
            return err_hint("D043", e.span, format!("`{n}` can't change"), format!("a function value only looks at what it gets. Work on a variable of its own: `var mine = {n}{copy}`"));
        }
        if !var.mutable {
            let n = var.name.clone();
            let hint = if var.owned || (!var.ptr && !self.insts.get(self.cur).map_or(false, |f| f.params.iter().any(|p| p.0 == v))) {
                format!("declare it with `var {n}`")
            } else {
                format!("declare it as `mut {n}`")
            };
            return err_hint("D043", e.span, format!("`{n}` can't change"), hint);
        }
        self.check_frozen(v, &path, e.span)?;
        // the rules of a machine only hold if its actions are the only writers
        let mut t = e;
        let mut on_path = !path.is_empty();
        while on_path {
            let b = match &t.kind {
                E::Field(b, _) | E::Index(b, _) => b,
                _ => break,
            };
            if let (E::Field(..), Ty::Named(n, _)) = (&t.kind, &b.ty) {
                if self.structs.get(&**n).map_or(false, |s| s.machine) && self.cx.machine.as_deref() != Some(n) {
                    return err_hint(
                        "D033",
                        e.span,
                        format!("only the actions of `{n}` can change its fields"),
                        "add an action with `on name { ... }`, so that the rules are checked",
                    );
                }
            }
            on_path = !matches!(b.kind, E::Var(_));
            t = b;
        }
        Ok(())
    }

    // ---- conversions ----

    /// The smallest and largest value this can have, where that is certain.
    fn bounds(&self, e: &TE) -> (Option<Const>, Option<Const>) {
        if let Some(c) = fold(e) {
            // what is not a number is not between anything
            if matches!(c, Const::F(f) if f.is_nan()) {
                return (None, None);
            }
            return (Some(c), Some(c));
        }
        if let Ty::Range(n) = &e.ty {
            let r = &self.ranges[&**n];
            return (Some(r.lo), Some(r.hi));
        }
        // the smallest whole number has no opposite: with `--release` it stays as it is
        let lowest = |x: &TE, lo: Option<Const>| matches!((&x.ty, lo), (Ty::Int(k), Some(Const::I(n))) if n <= k.min());
        let neg = |c: Option<Const>| match c {
            Some(Const::I(n)) => Some(Const::I(-n)),
            Some(Const::F(f)) => Some(Const::F(-f)),
            _ => None,
        };
        let pick = |a: Option<Const>, b: Option<Const>, small: bool| match (a, b) {
            (Some(a), Some(b)) => Some(if (a < b) == small { a } else { b }),
            _ => None,
        };
        // what one of several ways gives is between the smallest and the largest of them
        let any_of = |ways: Vec<&HB>| {
            let mut all: Option<(Const, Const)> = None;
            for b in ways {
                let Some(x) = &b.tail else { return (None, None) };
                if x.ty == Ty::Never {
                    continue;
                }
                let (Some(lo), Some(hi)) = self.bounds(x) else { return (None, None) };
                all = Some(match all {
                    Some((a, b)) => (if lo < a { lo } else { a }, if hi > b { hi } else { b }),
                    None => (lo, hi),
                });
            }
            (all.map(|a| a.0), all.map(|a| a.1))
        };
        match &e.kind {
            E::Retag(x) | E::Copy(x) => self.bounds(x),
            E::Var(i) | E::Move(i) => match self.cx.known.get(i) {
                Some((lo, hi)) => (Some(*lo), Some(*hi)),
                None => (None, None),
            },
            E::If(_, a, b) => any_of(vec![a, b]),
            E::Match(_, _, arms) => any_of(arms.iter().map(|a| &a.1).collect()),
            E::Block(b) => any_of(vec![b]),
            E::Neg(x) => {
                let (lo, hi) = self.bounds(x);
                if lowest(x, lo) {
                    return (None, None);
                }
                (neg(hi), neg(lo))
            }
            E::Prim(p @ ("min" | "max"), v) => {
                let (a, b) = (self.bounds(&v[0]), self.bounds(&v[1]));
                // a float without known limits could be NaN
                let whole = matches!(e.ty, Ty::Int(_));
                if !whole && [a.0, a.1, b.0, b.1].contains(&None) {
                    return (None, None);
                }
                if *p == "min" {
                    (pick(a.0, b.0, true), pick(a.1, b.1, true).or(a.1).or(b.1))
                } else {
                    (pick(a.0, b.0, false).or(a.0).or(b.0), pick(a.1, b.1, false))
                }
            }
            E::Prim("abs", v) => {
                let (lo, hi) = self.bounds(&v[0]);
                if lowest(&v[0], lo) {
                    return (None, None);
                }
                let zero = if matches!(e.ty, Ty::Int(_)) { Const::I(0) } else { Const::F(0.0) };
                (lo.and(hi).map(|_| zero), pick(neg(lo), hi, false))
            }
            _ => (None, None),
        }
    }

    fn want(&mut self, e: &Expr, t: &Ty) -> Res<TE> {
        let v = self.check(e, H::Ty(t))?;
        let v = self.consume(v)?;
        self.coerce(v, t)
    }

    pub fn show_const(&self, c: Const, t: &Ty) -> String {
        match c {
            Const::I(n) => n.to_string(),
            Const::B(b) => b.to_string(),
            Const::F(f) => match t {
                // angles read better in degrees, and without rounding noise
                Ty::Qty(Dim([0, 0, 0, 0, 0, 1])) => format!("{}deg", (f.to_degrees() * 1e9).round() / 1e9),
                Ty::Qty(d) => format!("{f} {}", d.name()),
                _ => format!("{f:?}"),
            },
        }
    }

    fn coerce(&mut self, mut e: TE, t: &Ty) -> Res<TE> {
        if e.ty == *t || e.ty == Ty::Never {
            return Ok(e);
        }
        let span = e.span;
        if let Ty::Range(n) = t {
            let r = self.ranges[&**n].clone();
            e = self.unrange(e);
            if e.ty == r.base {
                if let Some(c) = fold(&e) {
                    if c >= r.lo && c <= r.hi {
                        return Ok(te(E::Retag(Box::new(e)), t.clone(), span));
                    }
                    // `10cm + 20cm` is 0.30000000000000004 m. A limit that is
                    // missed by that last digit only is the limit
                    if let (Const::F(v), Const::F(lo), Const::F(hi)) = (c, r.lo, r.hi) {
                        let slack = lo.abs().max(hi.abs()) * 4.0 * f64::EPSILON;
                        let limit = if v > hi && v - hi <= slack {
                            Some(hi)
                        } else if v < lo && lo - v <= slack {
                            Some(lo)
                        } else {
                            None
                        };
                        if let Some(limit) = limit {
                            let at = te(E::Float(limit), e.ty.clone(), span);
                            return Ok(te(E::Retag(Box::new(at)), t.clone(), span));
                        }
                    }
                    let (c, lo, hi) = (self.show_const(c, &r.base), self.show_const(r.lo, &r.base), self.show_const(r.hi, &r.base));
                    return err("D020", span, format!("{c} is outside `{n}`, which goes from {lo} to {hi}"));
                }
                if let (Some(lo), Some(hi)) = self.bounds(&e) {
                    if lo >= r.lo && hi <= r.hi {
                        return Ok(te(E::Retag(Box::new(e)), t.clone(), span));
                    }
                }
                if self.cx.machine.is_some() {
                    return Ok(te(E::Prim("in_range", vec![e]), t.clone(), span));
                }
                let mut hint = format!("use `{n}.clamp(...)` to limit it, or `{n}.check(...)` to find out");
                // a variable of this function may have been made from fixed values
                let made_here = |i: usize| !self.insts[self.cur].params.iter().any(|p| p.0 == i);
                let local = match &e.kind {
                    E::Var(i) | E::Move(i) => made_here(*i),
                    E::Copy(x) => matches!(x.kind, E::Var(i) if made_here(i)),
                    _ => false,
                };
                if local {
                    hint.push_str(&format!(". If it is one of a few fixed values, say its type where it is made: `let v: {n} = ...`"));
                }
                return err_hint("D021", span, format!("this value could be outside `{n}`"), hint);
            }
        }
        if let Ty::Range(n) = &e.ty {
            if self.ranges[&**n].base == *t || t.as_option().is_some() || t.as_result().is_some() {
                let fits = t.as_option().or(t.as_result().map(|r| r.0)).map_or(false, |x| *x == e.ty);
                if !fits {
                    let e = self.unrange(e);
                    return self.coerce(e, t);
                }
            }
        }
        if let Some(x) = t.as_option() {
            if e.ty.as_option().is_none() {
                let x = x.clone();
                let e = self.consume(e)?;
                let e = self.coerce(e, &x)?;
                return Ok(te(E::Variant(0, vec![e]), t.clone(), span));
            }
        }
        if let Some((x, _)) = t.as_result() {
            if e.ty.as_result().is_none() {
                let x = x.clone();
                let e = self.consume(e)?;
                let e = self.coerce(e, &x)?;
                return Ok(te(E::Variant(0, vec![e]), t.clone(), span));
            }
        }
        self.mismatch(&e.ty, t, span)
    }

    fn mismatch<T>(&self, found: &Ty, want: &Ty, span: Span) -> Res<T> {
        let mut d = diag("D010", span, format!("expected `{want}`, found `{found}`"));
        d.hint = match (want, found) {
            (Ty::Qty(w), Ty::Int(_) | Ty::F64) => {
                d.code = "D011";
                Some(if self.plain.contains(&span) {
                    "`to` gives the plain number. Leave it out to keep the measurement".into()
                } else {
                    format!("a plain number has no unit. Write one, for example `1{}`", w.name())
                })
            }
            (Ty::F64, Ty::Qty(f)) => {
                d.code = "D011";
                Some(format!("turn it into a plain number with `to`, for example `x to {}`", f.name()))
            }
            (Ty::Qty(w), Ty::Qty(f)) => {
                d.code = "D011";
                turn_hint(*f, *w)
            }
            (Ty::F64 | Ty::F32, Ty::Int(_)) => Some("convert it with `float(...)`".into()),
            (Ty::Int(k), Ty::F64 | Ty::F32 | Ty::Int(_)) => Some(format!("convert it with `{}(...)`", k.name())),
            (w, f) if frames::place(w).is_some() && frames::place(f).is_some() && frames::place(w) != frames::place(f) => {
                let (w, f) = (frames::place(w).unwrap(), frames::place(f).unwrap());
                Some(format!("take it over first, with a `{f} to {w}`: `way.apply(...)`"))
            }
            (Ty::List(w), Ty::List(f)) if matches!(&**f, Ty::Range(n) if self.ranges[&**n].base == **w) => {
                Some(format!("a list of `{f}` stays one. Write `[{f}]` where it is taken"))
            }
            (_, f) if f.as_option().is_some() => Some("it may be empty: add `else default` or use `match`".into()),
            (_, f) if f.as_result().is_some() => Some("it may have failed: add `?`, `else default` or use `match`".into()),
            _ => None,
        };
        Err(d)
    }

    fn unrange(&self, e: TE) -> TE {
        match &e.ty {
            Ty::Range(n) => {
                let (b, s) = (self.ranges[&**n].base.clone(), e.span);
                te(E::Retag(Box::new(e)), b, s)
            }
            _ => e,
        }
    }

    // ---- blocks and statements ----

    pub fn block(&mut self, b: &Block, h: H) -> Res<(HB, Ty)> {
        self.scoped(|c| {
            let mut out = HB::default();
            let n = b.stmts.len();
            for (i, s) in b.stmts.iter().enumerate() {
                if c.cx.flow.dead {
                    return err("D044", stmt_span(s), "this code can never run");
                }
                match s {
                    Stmt::Expr(e) if i + 1 == n && !matches!(h, H::Discard) => {
                        let v = c.check(e, h)?;
                        let v = c.consume(v)?;
                        let v = if let H::Ty(t) = h { c.coerce(v, t)? } else { v };
                        let ty = if c.cx.flow.dead { Ty::Never } else { v.ty.clone() };
                        out.tail = Some(Box::new(v));
                        return Ok((out, ty));
                    }
                    _ => {
                        let s = c.stmt(s)?;
                        out.stmts.push(s);
                    }
                }
            }
            if c.cx.flow.dead {
                return Ok((out, Ty::Never));
            }
            if let H::Ty(t) = h {
                let end = Span { lo: b.span.hi - 1, ..b.span };
                if *t != Ty::Unit && t.as_result().map_or(true, |r| *r.0 != Ty::Unit) {
                    return err("D014", end, format!("this block has to end with a value of type `{t}`"));
                }
                let v = c.coerce(te(E::Unit, Ty::Unit, end), t)?;
                out.tail = Some(Box::new(v));
                return Ok((out, t.clone()));
            }
            Ok((out, Ty::Unit))
        })
    }

    fn duration(&mut self, e: &Expr, what: &str) -> Res<TE> {
        let s = Ty::Qty(Dim([0, 0, 1, 0, 0, 0]));
        let v = self.check(e, H::Ty(&s))?;
        let v = self.unrange(v);
        if v.ty != s {
            return err_hint("D011", v.span, format!("{what} is a time, found `{}`", v.ty), "for example `10ms`");
        }
        Ok(v)
    }

    /// `together { every A { .. } every B { .. } }` is one loop that waits for
    /// the round that is due first and runs it. It is written out here with what
    /// the language already has, so `break`, `within` and the rules of the motors
    /// work in it as in any loop:
    ///
    ///     let p0 = A; let p1 = B
    ///     var n0 = now(); var n1 = n0
    ///     while true {
    ///         var at = n0
    ///         if n1 < at { at = n1 }
    ///         sleep(at - now())
    ///         if n0 <= at { n0 += p0; ..the body.. } else { n1 += p1; .. }
    ///     }
    ///
    /// A round that was missed isn't made up: the next one is due now.
    fn together(&mut self, arms: &[(Expr, Block)], span: Span) -> Res<HS> {
        for (p, _) in arms {
            let t = self.duration(p, "the period")?;
            if let Some(Const::F(v)) = fold(&t) {
                if v <= 0.0 {
                    return err("D009", t.span, "the period has to be longer than zero");
                }
            }
        }
        self.together.insert(span);
        let ex = |kind, span| Expr { kind, span };
        let name = |n: String| ex(EK::Ident(n), span);
        let now = || ex(EK::Call(Box::new(name("now".into())), vec![]), span);
        let set = |place: String, op, value| Stmt::Assign { place: name(place), op, value, span };
        let new = |n: String, mutable, value| Stmt::Let { name: n, mutable, ty: None, value, span };
        let bin = |op, a, b| ex(EK::Bin(op, Box::new(a), Box::new(b)), span);
        let when = |c, then: Vec<Stmt>, or: Option<Block>| Stmt::Expr(ex(EK::If(Box::new(c), Block { stmts: then, span }, or), span));
        let mut start = vec![];
        for (i, (p, _)) in arms.iter().enumerate() {
            start.push(new(format!("'p{i}"), false, p.clone()));
            let text = ex(EK::Str(vec![Part::Text("the period has to be longer than zero".into())]), p.span);
            let stop = Stmt::Expr(ex(EK::Call(Box::new(ex(EK::Ident("panic".into()), p.span)), vec![(false, text)]), p.span));
            let zero = ex(EK::Qty(0.0, Dim([0, 0, 1, 0, 0, 0])), span);
            start.push(when(bin("<=", name(format!("'p{i}")), zero), vec![stop], None));
        }
        for i in 0..arms.len() {
            start.push(new(format!("'n{i}"), true, if i == 0 { now() } else { name("'n0".into()) }));
        }
        let mut round = vec![new("'at".into(), true, name("'n0".into()))];
        for i in 1..arms.len() {
            let earlier = bin("<", name(format!("'n{i}")), name("'at".into()));
            round.push(when(earlier, vec![set("'at".into(), None, name(format!("'n{i}")))], None));
        }
        let wait = ex(EK::Call(Box::new(name("sleep".into())), vec![(false, bin("-", name("'at".into()), now()))]), span);
        round.push(Stmt::Expr(wait));
        // the last one needs no question: one of them is due
        let mut turn: Option<Block> = None;
        for (i, (_, body)) in arms.iter().enumerate().rev() {
            let mut stmts = vec![set(format!("'n{i}"), Some("+"), name(format!("'p{i}")))];
            stmts.push(new("'late".into(), false, now()));
            stmts.push(when(bin("<", name(format!("'n{i}")), name("'late".into())), vec![set(format!("'n{i}"), None, name("'late".into()))], None));
            stmts.push(Stmt::Expr(ex(EK::Block(body.clone()), body.span)));
            turn = Some(match turn {
                None => Block { stmts, span },
                Some(rest) => Block { stmts: vec![when(bin("<=", name(format!("'n{i}")), name("'at".into())), stmts, Some(rest))], span },
            });
        }
        round.extend(turn.unwrap().stmts);
        start.push(Stmt::While { cond: ex(EK::Bool(true), span), body: Block { stmts: round, span }, span });
        self.stmt(&Stmt::Expr(ex(EK::Block(Block { stmts: start, span }), span)))
    }

    fn loop_body(&mut self, b: &Block, pre: impl FnOnce(&mut Self) -> Res<()>) -> Res<(HB, bool)> {
        let entry = self.cx.flow.clone();
        self.cx.loops.push(Loop { vars: self.cx.vars.len(), entry: entry.moved.clone(), has_break: false, exits: vec![] });
        let r = self.scoped(|c| {
            pre(c)?;
            let now = c.cx.flow.moved.clone();
            c.cx.loops.last_mut().unwrap().exits.push(now);
            let (b, _) = c.block(b, H::Discard)?;
            c.back_edge()?;
            Ok(b)
        });
        let l = self.cx.loops.pop().unwrap();
        let r = r?;
        self.cx.flow = entry;
        self.cx.flow.moved.extend(l.exits.into_iter().flatten().filter(|m| m.0 < l.vars));
        Ok((r, l.has_break))
    }

    /// The items of a parallel loop are changing, so its body can't look at the list.
    /// The same holds for `for mut` over items that own memory: an item that grows
    /// moves, and a look through the list would find the old place.
    fn check_shared(&self, b: &HB, list: usize, path: &[Step], parallel: bool) -> Res<()> {
        let mut bad = None;
        visit(b, &mut |e| {
            let Some((v, p)) = root(e) else { return true };
            if v == list && path.iter().zip(&p).all(|(a, b)| a == b) {
                bad = bad.or(Some(e.span));
            }
            // the places inside this one were judged with it, indexes weren't
            let mut e = e;
            loop {
                match &e.kind {
                    E::Field(b, _) => e = b,
                    E::Index(b, i) => {
                        if let Err(d) = self.check_shared(&HB { stmts: vec![HS::Expr((**i).clone())], tail: None }, list, path, parallel) {
                            bad = bad.or(Some(d.span));
                        }
                        e = b;
                    }
                    _ => return false,
                }
            }
        });
        match bad {
            Some(s) if parallel => err_hint("D053", s, "other threads are changing this list right now", "copy what you need before the loop"),
            Some(s) => {
                let n = &self.cx.vars[list].name;
                err_hint("D042", s, format!("`{n}` can't be used here: the loop is changing its items"), "copy what you need before the loop, or go through the list without `mut` and change it afterwards")
            }
            None => Ok(()),
        }
    }

    /// Code in a parallel loop can't jump out of it.
    fn check_leave(&self, span: Span) -> Res<()> {
        if self.cx.par.is_some() {
            return err("D053", span, "a parallel loop can't be left early");
        }
        Ok(())
    }

    /// A value that owns memory can't leave the arena that memory came from.
    fn check_escape(&mut self, t: &Ty, span: Span) -> Res<()> {
        if self.cx.arena.is_some() && self.needs_drop(t) {
            let fix = if self.holds_fn(t) { "numbers can leave the arena. A function value can't, since what it holds is freed with the arena" } else { "numbers can leave the arena, text, lists and maps can't" };
            return err_hint("D052", span, format!("this `{t}` is freed with the arena, so it can't leave it"), fix);
        }
        Ok(())
    }

    /// At the end of a round, everything the next round needs must still exist.
    fn back_edge(&self) -> Res<()> {
        let l = self.cx.loops.last().unwrap();
        if self.cx.flow.dead {
            return Ok(());
        }
        let gone = self.cx.flow.moved.iter().find(|(v, _)| **v < l.vars && !l.entry.contains_key(v));
        if let Some((v, s)) = gone {
            let n = &self.cx.vars[*v].name;
            return err_hint("D040", *s, format!("`{n}` is given away here, but the loop needs it again"), format!("use `{n}.copy()`"));
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> Res<HS> {
        match s {
            Stmt::Let { name, mutable, ty, value, .. } => {
                let sub = self.cx.subst.clone();
                let v = match ty {
                    Some(t) => {
                        let t = self.ty(t, &sub)?;
                        self.want(value, &t)?
                    }
                    None => {
                        let v = self.check(value, H::None)?;
                        self.consume(v)?
                    }
                };
                let t = match ty {
                    Some(t) => self.ty(t, &sub)?,
                    None => v.ty.clone(),
                };
                if t == Ty::Unit && name != "_" {
                    return err("D014", value.span, "this gives no value, so there is nothing to name");
                }
                self.saw_next(stmt_span(s));
                let plain = matches!(t, Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_));
                let i = self.add_var(name, t, *mutable, false, true);
                if let (true, false, (Some(lo), Some(hi))) = (plain, *mutable, self.bounds(&v)) {
                    self.cx.known.insert(i, (lo, hi));
                }
                Ok(HS::Let(i, v))
            }
            Stmt::Assign { place, op, value, span } => {
                // a moved variable can be filled again
                let whole = match &place.kind {
                    EK::Ident(n) => self.lookup(n),
                    _ => None,
                };
                let gone = whole.and_then(|v| self.cx.flow.moved.remove(&v).map(|s| (v, s)));
                if let (Some((v, s)), true) = (gone, op.is_some()) {
                    self.cx.flow.moved.insert(v, s);
                }
                let p = self.check(place, H::None)?;
                if !is_place(&p) {
                    return err("D043", p.span, "this can't be assigned to");
                }
                if let Some((v, s)) = gone {
                    self.cx.flow.moved.insert(v, s);
                }
                // `m[key] = value` puts the key in if it is new, and that takes room
                if let (None, E::Index(m, _)) = (op, &p.kind) {
                    if let Ty::Map(..) = m.ty {
                        self.check_mutable(m)?;
                        let mark = self.cx.frozen.len();
                        if let Some((r, path)) = root(m) {
                            self.cx.frozen.push((r, path, "it is already used in this line"));
                        }
                        let v = self.want(value, &p.ty);
                        self.cx.frozen.truncate(mark);
                        let E::Index(m, k) = p.kind else { unreachable!() };
                        return Ok(HS::Expr(te(E::Prim("map_put", vec![*m, *k, v?]), Ty::Unit, *span)));
                    }
                }
                self.check_mutable(&p)?;
                let v = match op {
                    None => self.want(value, &p.ty)?,
                    Some(op) => {
                        let l = self.unrange(p.clone());
                        let e = self.arith(op, l, value, *span)?;
                        if e.ty == Ty::Str {
                            let E::Bin(_, _, r) = e.kind else { unreachable!() };
                            return Ok(HS::Assign(p, Some("+"), *r));
                        }
                        let base = self.base(&p.ty);
                        if e.ty != base {
                            return self.mismatch(&e.ty, &p.ty, *span);
                        }
                        if let Ty::Range(_) = p.ty {
                            // the bounds have to hold, so go through a plain store
                            let e = self.coerce(e, &p.ty)?;
                            return Ok(HS::Assign(p, None, e));
                        }
                        let E::Bin(_, _, r) = e.kind else { unreachable!() };
                        return Ok(HS::Assign(p, Some(op), *r));
                    }
                };
                if let Some(v) = whole {
                    self.cx.flow.moved.remove(&v);
                }
                Ok(HS::Assign(p, None, v))
            }
            Stmt::While { cond, body, .. } => {
                if self.cx.within == 0 {
                    self.hang[self.cur].loops = true;
                }
                let forever = matches!(cond.kind, EK::Bool(true));
                let mut c = None;
                let (b, has_break) = self.loop_body(body, |s| {
                    c = Some(s.cond(cond)?);
                    Ok(())
                })?;
                if forever && !has_break {
                    self.cx.flow.dead = true;
                }
                Ok(HS::While(c.unwrap(), b))
            }
            Stmt::For { name, mutable, parallel, iter, body, span } => match iter {
                Iter::Range(a, b, closed) => {
                    let lit = matches!(a.kind, EK::Int(_));
                    let (a, b) = if lit {
                        let b = self.check(b, H::None)?;
                        (self.check(a, H::Ty(&self.base(&b.ty)))?, b)
                    } else {
                        let a = self.check(a, H::None)?;
                        let t = self.base(&a.ty);
                        (a, self.check(b, H::Ty(&t))?)
                    };
                    let (a, b) = (self.unrange(a), self.unrange(b));
                    if !matches!(a.ty, Ty::Int(_)) {
                        return err("D010", a.span, format!("a loop counts with whole numbers, found `{}`", a.ty));
                    }
                    if a.ty != b.ty {
                        return self.mismatch(&b.ty, &a.ty, b.span);
                    }
                    let mut v = 0;
                    let (body, _) = self.loop_body(body, |s| {
                        s.saw_next(*span);
                        v = s.add_var(name, a.ty.clone(), false, false, false);
                        Ok(())
                    })?;
                    Ok(HS::ForRange(v, a, b, *closed, body))
                }
                Iter::Pairs(value, e) => {
                    let e = self.check(e, H::None)?;
                    let Ty::Map(k, v) = &e.ty else {
                        return err_hint("D010", e.span, format!("`for` with two names goes through a map, found `{}`", e.ty), "a list has one name: `for x in xs`. To know where each item is, count: `for i in 0..xs.len`");
                    };
                    let (k, v) = ((**k).clone(), (**v).clone());
                    let r = root(&e).filter(|_| is_place(&e));
                    let (kp, vp) = (!self.is_scalar(&k), !self.is_scalar(&v));
                    let (mut a, mut b) = (0, 0);
                    let (body, _) = self.loop_body(body, |s| {
                        if let Some((r, p)) = r {
                            s.cx.frozen.push((r, p, "the loop is going through it"));
                        }
                        s.saw_next(*span);
                        a = s.add_var(name, k, false, kp, false);
                        s.saw_next(*span);
                        b = s.add_var(value, v, false, vp, false);
                        Ok(())
                    })?;
                    Ok(HS::ForPairs(a, b, e, body))
                }
                Iter::Items(e) => {
                    let e = self.check(e, H::None)?;
                    let t = match &e.ty {
                        Ty::List(t) | Ty::Array(t, _) => (**t).clone(),
                        Ty::Map(..) => return err_hint("D010", e.span, "`for` over a map takes two names", format!("name the key and the value: `for {name}, value in ...`. For the keys alone, go through `.keys()`")),
                        t => return err("D010", e.span, format!("`for` goes through a list, found `{t}`")),
                    };
                    if *mutable {
                        self.check_change(&e, &t)?;
                    }
                    if *parallel && self.cx.within > 0 {
                        return err("D053", *span, "a parallel loop can't be stopped halfway, so it can't be inside `within`");
                    }
                    let r = root(&e).filter(|_| is_place(&e));
                    let list = r.clone();
                    let par = self.cx.par;
                    if *parallel {
                        self.cx.par = Some((self.cx.vars.len(), self.cx.loops.len() + 1));
                    }
                    let ptr = *mutable || !self.is_scalar(&t);
                    let owns = *mutable && self.needs_drop(&t);
                    let mut v = 0;
                    let (body, _) = self.loop_body(body, |s| {
                        if let Some((r, p)) = r {
                            s.cx.frozen.push((r, p, "the loop is going through it"));
                        }
                        s.saw_next(*span);
                        v = s.add_var(name, t, *mutable, ptr, false);
                        // where the items own memory the list can't be used in the body at all
                        if let (true, Some(list)) = (ptr && !owns, s.whole(&e)) {
                            s.cx.items.insert(v, list);
                        }
                        Ok(())
                    })?;
                    self.cx.par = par;
                    if let (true, Some((r, p))) = (*parallel || owns, list) {
                        self.check_shared(&body, r, &p, *parallel)?;
                    }
                    Ok(HS::ForItems(v, e, body, *parallel))
                }
            },
            Stmt::Every { period, body, .. } => {
                if self.cx.within == 0 {
                    self.hang[self.cur].loops = true;
                }
                let p = self.duration(period, "the period")?;
                if let Some(Const::F(v)) = fold(&p) {
                    if v <= 0.0 {
                        return err("D009", p.span, "the period has to be longer than zero");
                    }
                }
                let (b, has_break) = self.loop_body(body, |_| Ok(()))?;
                if !has_break {
                    self.cx.flow.dead = true;
                }
                Ok(HS::Every(p, b))
            }
            Stmt::Together { arms, span } => self.together(arms, *span),
            Stmt::Assert { cond, .. } => Ok(HS::Assert(self.cond(cond)?)),
            Stmt::Expr(e) => {
                let v = self.check(e, H::Discard)?;
                if v.ty.as_result().is_some() {
                    return err_hint("D045", v.span, "this can fail, and the error is ignored", "add `?` to pass it on, or `else { ... }` to handle it");
                }
                if v.ty == Ty::Never {
                    self.cx.flow.dead = true;
                }
                Ok(HS::Expr(v))
            }
        }
    }

    fn cond(&mut self, e: &Expr) -> Res<TE> {
        let v = self.check(e, H::Ty(&Ty::Bool))?;
        if v.ty != Ty::Bool && v.ty != Ty::Never {
            return err("D010", v.span, format!("a condition is `bool`, found `{}`", v.ty));
        }
        Ok(v)
    }

    // ---- expressions ----

    fn never(&mut self, kind: E, span: Span) -> TE {
        self.cx.flow.dead = true;
        te(kind, Ty::Never, span)
    }

    pub fn check(&mut self, e: &Expr, h: H) -> Res<TE> {
        let r = self.check_tight(e).and_then(|_| self.check_expr(e, h)).and_then(Self::fits);
        self.saw(e, &r);
        r
    }

    /// `8m/s` is a speed, and `8m / s` divides by a variable called `s`. With
    /// such a variable in sight only a space tells them apart, so it has to
    /// get another name.
    fn check_tight(&self, e: &Expr) -> Res<()> {
        // only a number can be divided by: next to a text called `s` nobody reads `8m/s` wrong
        let number = |t: &Ty| t.is_num() || matches!(t, Ty::Range(_));
        let what = |c: &Self, n: &str| match (c.lookup(n), c.consts.get(n)) {
            (Some(v), _) => number(&c.cx.vars[v].ty).then_some("variable"),
            (None, Some(k)) => number(&k.ty).then_some("constant"),
            _ => None,
        };
        let fix = |what: &str, n: &str| format!("give the {what} another name. `1m/{n}` and `1m / {n}` mean two things, and only a space apart");
        match &e.kind {
            EK::Qty(..) | EK::Float(_) | EK::To(..) => {
                for (n, at) in self.tight.get(&(e.span.file, e.span.lo)).into_iter().flatten() {
                    if let Some(what) = what(self, n) {
                        return err_hint("D069", *at, format!("`{n}` is the unit here, and this program also has a {what} `{n}`"), fix(what, n));
                    }
                }
            }
            EK::Bin(op @ ("/" | "*"), a, b) => {
                if let (EK::Qty(..), EK::Ident(n)) = (&a.kind, &b.kind) {
                    if let (true, Some(what)) = (self.units.contains(n), what(self, n)) {
                        let does = if *op == "/" { "divides" } else { "multiplies" };
                        return err_hint("D069", b.span, format!("this {does} by the {what} `{n}`, and without the spaces it would be the unit `{n}`"), fix(what, n));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// A sum of constants is worked out here with room to spare, and in C with
    /// the 64 bits of an `int`. One that doesn't fit would be another number
    /// there, so it is a mistake here.
    fn fits(t: TE) -> Res<TE> {
        if let (E::Bin(..) | E::Neg(_), Ty::Int(k)) = (&t.kind, &t.ty) {
            if let Some(Const::I(n)) = fold(&t) {
                if n < k.min() || n > k.max() {
                    let (k, way) = (k.name(), if n < 0 { "less" } else { "more" });
                    return err_hint("D068", t.span, format!("this is {n}, {way} than `{k}` can hold"), "a `float` or a measurement can be this large");
                }
            }
        }
        Ok(t)
    }

    fn check_expr(&mut self, e: &Expr, h: H) -> Res<TE> {
        let span = e.span;
        let ok = |k, t| Ok(te(k, t, span));
        match &e.kind {
            EK::Int(n) => match self.lit(h) {
                Some(Ty::F64) => ok(E::Float(*n as f64), Ty::F64),
                Some(Ty::F32) => ok(E::Float(*n as f64), Ty::F32),
                Some(Ty::Int(k)) => {
                    if *n < k.min() || *n > k.max() {
                        return err("D022", span, format!("{n} doesn't fit in `{}`", k.name()));
                    }
                    ok(E::Int(*n), Ty::Int(k))
                }
                _ => {
                    if *n < INT.min() || *n > INT.max() {
                        return err("D022", span, format!("{n} doesn't fit in `int`"));
                    }
                    ok(E::Int(*n), Ty::Int(INT))
                }
            },
            EK::Float(f) if self.lit(h) == Some(Ty::F32) && (*f as f32).is_infinite() => err("D001", span, "this number is too large for `f32`"),
            EK::Float(f) => ok(E::Float(*f), if self.lit(h) == Some(Ty::F32) { Ty::F32 } else { Ty::F64 }),
            EK::Qty(f, d) => ok(E::Float(*f), Ty::Qty(*d)),
            EK::Bool(b) => ok(E::Bool(*b), Ty::Bool),
            EK::Str(parts) => {
                if let [] = parts.as_slice() {
                    return ok(E::Str(String::new()), Ty::Str);
                }
                if let [Part::Text(t)] = parts.as_slice() {
                    return ok(E::Str(t.clone()), Ty::Str);
                }
                let mut out = vec![];
                for p in parts {
                    out.push(match p {
                        Part::Text(t) => HPart::Text(t.clone()),
                        Part::Code(e) => {
                            let v = self.check(e, H::None)?;
                            if matches!(v.ty, Ty::Unit | Ty::Never) {
                                return err("D014", v.span, "this gives no value to show");
                            }
                            HPart::Value(v)
                        }
                    });
                }
                ok(E::Interp(out), Ty::Str)
            }
            EK::Ident(n) => self.ident(n, h, span),
            EK::Field(b, n) => {
                if let Some(t) = self.type_ident(b) {
                    if let Some(f) = self.funcs.get(&format!("{t}.{n}")).cloned() {
                        self.not_a_value(&f, &f.name, span)?;
                    }
                    // `Joint.all`: every case of an enum whose cases hold no values, in their order
                    if let (true, Some(en)) = (n == "all", self.enums.get(&t).cloned()) {
                        if en.generics.is_empty() && !en.variants.is_empty() && en.variants.iter().all(|v| v.1.is_empty() && v.0 != "all") {
                            let case = |v: &(String, Vec<TyEx>, Span)| Expr { kind: EK::Field(b.clone(), v.0.clone()), span };
                            let list = Expr { kind: EK::List(en.variants.iter().map(case).collect()), span };
                            return self.check(&list, h);
                        }
                    }
                    if n == "all" && self.enums.get(&t).is_some_and(|en| en.variants.iter().all(|v| v.0 != "all")) {
                        return err_hint("D017", span, format!("`{t}` has no `all`"), "`all` is every case of an enum whose cases hold no values");
                    }
                    return self.variant(&t, n, None, h, span);
                }
                let b = self.check(b, H::None)?;
                if n == "len" {
                    if let Ty::Array(_, n) = b.ty {
                        return ok(E::Int(n as i128), Ty::Int(INT));
                    }
                    if matches!(b.ty, Ty::Str | Ty::List(_) | Ty::Map(..)) {
                        return ok(E::Prim("len", vec![b]), Ty::Int(INT));
                    }
                }
                self.field(b, n, span)
            }
            EK::Index(b, i) => {
                let b = self.check(b, H::None)?;
                if let Ty::Map(k, v) = &b.ty {
                    let (k, v) = ((**k).clone(), (**v).clone());
                    let key = self.map_key(&b, i, &k)?;
                    return ok(E::Index(Box::new(b), Box::new(key)), v);
                }
                let frozen = self.cx.frozen.len();
                if let (Some((r, p)), true) = (root(&b), is_place(&b)) {
                    self.cx.frozen.push((r, p, "it is being read in the same expression"));
                }
                let i = self.check(i, H::Ty(&Ty::Int(INT)))?;
                self.cx.frozen.truncate(frozen);
                let i = self.unrange(i);
                if !matches!(i.ty, Ty::Int(_)) {
                    return err("D010", i.span, format!("an index is a whole number, found `{}`", i.ty));
                }
                let t = match &b.ty {
                    Ty::List(t) => (**t).clone(),
                    Ty::Array(t, n) => {
                        if let Some(Const::I(c)) = fold(&i) {
                            if c < 0 || c >= *n as i128 {
                                return err("D023", i.span, format!("index {c} is outside this array of {n}"));
                            }
                        }
                        (**t).clone()
                    }
                    Ty::Str => return ok(E::Prim("byte", vec![b, i]), Ty::Int(IK { bits: 8, signed: false })),
                    t => return err("D010", b.span, format!("only a list or a map can be indexed, found `{t}`")),
                };
                ok(E::Index(Box::new(b), Box::new(i)), t)
            }
            EK::Un("-", x) => {
                let v = self.check(x, h)?;
                let v = self.unrange(v);
                match v.ty {
                    Ty::Int(k) if !k.signed => err("D010", span, format!("`{}` can't be negative", v.ty)),
                    _ if v.ty.is_num() => {
                        let t = v.ty.clone();
                        ok(E::Neg(Box::new(v)), t)
                    }
                    _ if framed(&v.ty).is_some() => self.frame_neg(v, span),
                    _ => err("D010", span, format!("`-` needs a number, found `{}`", v.ty)),
                }
            }
            EK::Un(_, x) => {
                let v = self.check(x, H::None)?;
                if v.ty != Ty::Bool {
                    return err("D010", v.span, format!("`!` needs a `bool`, found `{}`", v.ty));
                }
                ok(E::Not(Box::new(v)), Ty::Bool)
            }
            EK::Bin(op, a, b) => self.binary(op, a, b, h, span),
            EK::To(x, d, k) => {
                let v = self.check(x, H::None)?;
                let v = self.unrange(v);
                match v.ty {
                    Ty::Qty(x) if x == *d => {
                        self.plain.insert(span);
                        ok(E::Bin("to", Box::new(v), Box::new(te(E::Float(*k), Ty::F64, span))), Ty::F64)
                    }
                    _ => {
                        let mut e = diag("D011", span, format!("`{}` can't be shown in `{}`", v.ty, d.name()));
                        if let Ty::Qty(x) = v.ty {
                            e.hint = turn_hint(x, *d);
                        }
                        Err(e)
                    }
                }
            }
            EK::List(items) => self.list(items, h, span),
            EK::Map(pairs) => self.map_lit(pairs, h, span),
            EK::Repeat(x, n) => {
                if let Some(Ty::Array(t, len)) = self.lit(h) {
                    let v = self.want(x, &t)?;
                    let n = self.check(n, H::None)?;
                    if fold(&n) != Some(Const::I(len as i128)) {
                        return err("D010", n.span, format!("this array has {len} items"));
                    }
                    if self.needs_drop(&t) {
                        return err("D010", v.span, format!("`{t}` can't be repeated in an array"));
                    }
                    return ok(E::Repeat(Box::new(v), Box::new(n)), Ty::Array(t, len));
                }
                let v = match self.lit(h) {
                    Some(Ty::List(t)) => self.want(x, &t)?,
                    _ => {
                        let v = self.check(x, H::None)?;
                        self.consume(v)?
                    }
                };
                let n = self.check(n, H::Ty(&Ty::Int(INT)))?;
                let n = self.unrange(n);
                if n.ty != Ty::Int(INT) {
                    return self.mismatch(&n.ty, &Ty::Int(INT), n.span);
                }
                let t = Ty::List(Rc::new(v.ty.clone()));
                ok(E::Repeat(Box::new(v), Box::new(n)), t)
            }
            EK::New(t, fields) => self.new_struct(t, fields, h, span),
            EK::Call(f, args) => {
                let asked = std::mem::take(&mut self.cx.keep);
                let sensor = matches!(&f.kind, EK::Ident(n) if self.funcs.get(n).map_or(false, |f| matches!(f.role, Role::Sensor(_)) && matches!(f.ret, TyEx::Opt(_))));
                if self.cx.rule && sensor && !asked {
                    // `water_level() > 5cm` in a rule: without a reading the rule doesn't hold
                    let no = Expr { kind: EK::Return(Some(Box::new(Expr { kind: EK::Bool(false), span }))), span };
                    let read = Expr { kind: EK::Call(f.clone(), args.clone()), span };
                    let or = Expr { kind: EK::Else(Box::new(read), Block { stmts: vec![Stmt::Expr(no)], span }), span };
                    return self.check(&or, h);
                }
                self.call(f, args, h, span)
            }
            EK::Block(b) => {
                let (b, t) = self.block(b, h)?;
                ok(E::Block(b), t)
            }
            EK::If(c, a, b) => {
                let c = self.cond(c)?;
                self.branch(h, span, b.is_some(), |s, h, first| match (first, b) {
                    (true, _) => s.block(a, h),
                    (_, Some(b)) => s.block(b, h),
                    _ => Ok((HB::default(), Ty::Unit)),
                })
                .map(|(a, b, t)| te(E::If(Box::new(c), a, b), t, span))
            }
            EK::IfLet(n, x, a, b) => {
                self.cx.keep = self.cx.rule && matches!(x.kind, EK::Call(..));
                let x = self.check(x, H::None)?;
                if x.ty.as_option().is_none() && x.ty.as_result().is_none() {
                    return err("D010", x.span, format!("`if let` needs a value that can be missing, found `{}`", x.ty));
                }
                let (borrowed, mark) = self.scrutinee(&x);
                let mut pat = HP::Wild;
                let r = self.branch(h, span, b.is_some(), |s, h, first| match (first, b) {
                    (true, _) => s.scoped(|s| {
                        let p = Pat { kind: PK::Bind(n.clone()), span };
                        let v = s.variants(&x.ty)?[0].1[0].clone();
                        pat = HP::Variant(0, vec![s.pattern(&p, &v, borrowed)?]);
                        s.block(a, h)
                    }),
                    (_, Some(b)) => s.block(b, h),
                    _ => Ok((HB::default(), Ty::Unit)),
                });
                self.cx.frozen.truncate(mark);
                let (a, b, t) = r?;
                let owned = !borrowed && self.needs_drop(&x.ty);
                ok(E::Match(Box::new(x), owned, vec![(pat, a), (HP::Wild, b)]), t)
            }
            EK::Match(x, arms) => self.matching(x, arms, h, span),
            EK::Within(d, a, b) => {
                let d = self.duration(d, "a time limit")?;
                let start = self.cx.log.len();
                let entry = self.cx.flow.clone();
                self.cx.within += 1;
                let r = self.block(a, h);
                self.cx.within -= 1;
                let (a, ta) = r?;
                let done = std::mem::replace(&mut self.cx.flow, entry);
                for (v, s) in self.cx.log[start..].to_vec() {
                    self.cx.flow.moved.insert(v, s);
                }
                let h2 = match h {
                    H::None if ta != Ty::Never => H::Ty(&ta),
                    _ => h,
                };
                let (b, tb) = self.block(b, h2)?;
                self.cx.flow = done.join(std::mem::take(&mut self.cx.flow));
                let t = if ta == Ty::Never { tb } else { ta };
                ok(E::Within(Box::new(d), a, b), t)
            }
            EK::Steady(b) => {
                let (b, _) = self.block(b, H::Discard)?;
                ok(E::Prim("steady", vec![te(E::Block(b), Ty::Unit, span)]), Ty::Unit)
            }
            EK::Arena(b) => {
                let outer = self.cx.arena.replace(self.cx.vars.len());
                let r = self.block(b, h);
                let (b, t) = r?;
                self.check_escape(&t, b.tail.as_ref().map_or(span, |t| t.span))?;
                self.cx.arena = outer;
                ok(E::Arena(b), t)
            }
            EK::Try(x) => {
                self.check_leave(span)?;
                self.needs_ret("`?`", span)?;
                let v = self.check(x, H::None)?;
                let v = self.consume(v)?;
                let ret = self.cx.ret.clone().unwrap_or(Ty::Unit);
                let t = if let Some((t, e)) = v.ty.as_result() {
                    self.check_escape(e, span)?;
                    match ret.as_result() {
                        Some((_, e2)) if e == e2 => t.clone(),
                        Some((_, e2)) => return err("D046", span, format!("this fails with `{e}`, but the function fails with `{e2}`")),
                        None => {
                            let hint = if self.cx.is_test { "in a test, use `else panic(\"...\")`".to_string() } else { format!("declare the function as `-> {} ! {e}`, or handle the error with `else`", if ret == Ty::Unit { t.to_string() } else { ret.to_string() }) };
                            return err_hint("D046", span, "`?` passes the error on, but this function can't fail", hint);
                        }
                    }
                } else if let Some(t) = v.ty.as_option() {
                    if ret.as_option().is_none() {
                        return err_hint("D046", span, "`?` returns `none`, but this function doesn't return an optional value", "use `else` to give another value");
                    }
                    t.clone()
                } else {
                    return err("D046", span, format!("`?` needs a value that can be missing or fail, found `{}`", v.ty));
                };
                ok(E::Try(Box::new(v)), t)
            }
            EK::Else(x, b) => {
                self.cx.keep = self.cx.rule && matches!(x.kind, EK::Call(..));
                let v = self.check(x, H::None)?;
                let Some(t) = v.ty.as_option().or(v.ty.as_result().map(|r| r.0)).cloned() else {
                    return err("D046", v.span, format!("`else` needs a value that can be missing or fail, found `{}`", v.ty));
                };
                let v = self.consume(v)?;
                let have = self.cx.flow.clone();
                let (b, _) = self.block(b, if t == Ty::Unit { H::Discard } else { H::Ty(&t) })?;
                self.cx.flow = have.join(std::mem::take(&mut self.cx.flow));
                ok(E::Else(Box::new(v), b), t)
            }
            EK::Return(x) => {
                let Some(ret) = self.cx.ret.clone() else { return err("D008", span, "not allowed in a constant") };
                self.needs_ret("`return`", span)?;
                self.check_leave(span)?;
                self.check_escape(&ret, span)?;
                let v = match x {
                    Some(x) if ret == Ty::Unit => return err("D010", x.span, "this function doesn't return a value"),
                    Some(x) => self.want(x, &ret)?,
                    None if ret == Ty::Unit || ret.as_result().map_or(false, |r| *r.0 == Ty::Unit) => {
                        self.coerce(te(E::Unit, Ty::Unit, span), &ret)?
                    }
                    None => return err("D014", span, format!("this function returns `{ret}`")),
                };
                Ok(self.never(E::Return(Box::new(v)), span))
            }
            EK::Fail(x) => {
                let ret = self.cx.ret.clone().unwrap_or(Ty::Unit);
                self.needs_ret("`fail`", span)?;
                self.check_leave(span)?;
                self.check_escape(&ret, span)?;
                let Some((_, e)) = ret.as_result() else {
                    return err_hint("D046", span, "this function can't fail", "declare it as `fn name() -> type ! MyError`");
                };
                let v = self.want(x, e)?;
                let v = te(E::Variant(1, vec![v]), ret.clone(), span);
                Ok(self.never(E::Return(Box::new(v)), span))
            }
            EK::Lambda(params, ret, body) => {
                let hint = Self::fn_hint(h);
                self.lambda(params, ret, body, hint.as_ref().map(|h| &h.0[..]), hint.as_ref().map(|h| &h.1), span)
            }
            EK::Break => {
                if self.cx.par.map_or(false, |p| p.1 == self.cx.loops.len()) {
                    self.check_leave(span)?;
                }
                let Some(l) = self.cx.loops.last_mut() else { return err("D015", span, "`break` only works inside a loop") };
                l.has_break = true;
                l.exits.push(self.cx.flow.moved.clone());
                Ok(self.never(E::Break, span))
            }
            EK::Continue => {
                if self.cx.loops.is_empty() {
                    return err("D015", span, "`continue` only works inside a loop");
                }
                self.back_edge()?;
                Ok(self.never(E::Continue, span))
            }
        }
    }

    /// Checks two branches from the same starting state and joins them.
    fn branch(&mut self, h: H, span: Span, has_else: bool, mut f: impl FnMut(&mut Self, H, bool) -> Res<(HB, Ty)>) -> Res<(HB, HB, Ty)> {
        if !has_else && !matches!(h, H::Discard) {
            if let H::Ty(t) = h {
                if *t != Ty::Unit && t.as_result().map_or(true, |r| *r.0 != Ty::Unit) {
                    return err("D014", span, format!("this `if` needs an `else` to give a `{t}`"));
                }
            }
        }
        let h = if has_else { h } else { H::Discard };
        let entry = self.cx.flow.clone();
        let (a, ta) = f(self, h, true)?;
        let fa = std::mem::replace(&mut self.cx.flow, entry);
        let h2 = match h {
            H::None if ta != Ty::Never => H::Ty(&ta),
            _ => h,
        };
        let (b, tb) = f(self, h2, false)?;
        self.cx.flow = fa.join(std::mem::take(&mut self.cx.flow));
        let t = if ta == Ty::Never { tb } else { ta };
        Ok((a, b, t))
    }

    fn type_ident(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            EK::Ident(n)
                if self.lookup(n).is_none()
                    && (self.enums.contains_key(n) || self.structs.contains_key(n) || self.ranges.contains_key(n)) =>
            {
                Some(n.clone())
            }
            _ => None,
        }
    }

    fn ident(&mut self, n: &str, h: H, span: Span) -> Res<TE> {
        let found = match self.lookup(n) {
            Some(v) => Some(v),
            None => self.hold(n, span)?,
        };
        if let Some(v) = found {
            self.saw_use(v, span);
            if let Some(s) = self.cx.flow.moved.get(&v).copied() {
                let mut d = diag("D040", span, format!("`{n}` was given away earlier"));
                let ty = self.cx.vars[v].ty.clone();
                d.hint = Some(self.gone_hint(n, &ty));
                d.notes.push(format!("given away at @{}@", s.lo));
                return Err(d);
            }
            return Ok(te(E::Var(v), self.cx.vars[v].ty.clone(), span));
        }
        if let Some(m) = self.cx.machine.clone() {
            let s = self.structs[&m].clone();
            if s.fields.iter().any(|f| f.0 == n) {
                if let Some(v) = self.lookup("self") {
                    let b = te(E::Var(v), self.cx.vars[v].ty.clone(), span);
                    return self.field(b, n, span);
                }
            }
        }
        if let Some(c) = self.consts.get(n) {
            return Ok(TE { span, ..c.clone() });
        }
        if let Some(k) = self.settings.iter().position(|s| s.name == n) {
            let which = te(E::Int(k as i128), Ty::Int(INT), span);
            return Ok(te(E::Prim("setting", vec![which]), self.settings[k].value.ty.clone(), span));
        }
        if n == "none" {
            if let H::Ty(t) = h {
                let t = t.as_result().map_or(t, |r| r.0);
                if t.as_option().is_some() {
                    return Ok(te(E::Variant(1, vec![]), t.clone(), span));
                }
            }
            return err_hint("D016", span, "the type of this `none` isn't known", "give the variable a type, for example `let x: int? = none`");
        }
        if let Some(f) = self.funcs.get(n).cloned() {
            return self.fn_value(&f, h, span);
        }
        if self.frames.contains_key(n) {
            return err_hint("D062", span, format!("`{n}` is a frame, not a value"), format!("a place in it is `{n}.point(x, y, z)`, and a vector `{n}.vec(x, y, z)`"));
        }
        let mut d = diag("D007", span, format!("there is nothing called `{n}` here"));
        let near = self.cx.scope.iter().map(|s| &s.0).chain(self.consts.keys()).filter(|c| close(c, n)).min();
        if self.cx.anon && n == "self" {
            d.hint = Some("an anonymous function has no `self`. Name the value outside, and use that name here".into());
            return Err(d);
        }
        d.hint = match n {
            "null" | "nil" | "None" | "nullptr" => Some("a missing value is `none`".into()),
            "True" | "False" => Some(format!("write `{}`", n.to_lowercase())),
            "self" => Some("only a method has `self`: `fn Joint.step(mut self) { ... }`".into()),
            _ => near.map(|c| format!("did you mean `{c}`?")),
        };
        Err(d)
    }

    fn field(&mut self, b: TE, n: &str, span: Span) -> Res<TE> {
        if let Some(r) = self.frame_field(&b, n, span) {
            return r;
        }
        self.no_handle_field(&b.ty, n, span)?;
        let fields = self.fields(&b.ty)?;
        if let Some((_, t)) = fields.iter().find(|f| f.0 == n) {
            if !is_place(&b) && self.needs_drop(&b.ty) && self.needs_drop(t) {
                return err_hint("D041", span, "this value would be gone before it is used", "put it in a variable first");
            }
            return Ok(te(E::Field(Box::new(b), n.into()), t.clone(), span));
        }
        let mut d = diag("D017", span, format!("`{}` has no field `{n}`", b.ty));
        if let Ty::Named(o, _) = &b.ty {
            if self.funcs.contains_key(&format!("{o}.{n}")) {
                d.hint = Some(format!("`{n}` is a method, call it with `.{n}(...)`"));
            } else if !fields.is_empty() {
                let v: Vec<String> = fields.iter().map(|f| format!("`{}`", f.0)).collect();
                d.hint = Some(format!("it has {}", v.join(", ")));
            }
        }
        Err(d)
    }

    fn list(&mut self, items: &[Expr], h: H, span: Span) -> Res<TE> {
        let (mut t, array) = match self.lit(h) {
            Some(Ty::List(t)) => (Some((*t).clone()), None),
            Some(Ty::Array(t, n)) => (Some((*t).clone()), Some(n)),
            _ => (None, None),
        };
        let mut out = vec![];
        for x in items {
            let v = match &t {
                Some(t) => self.want(x, t)?,
                None => {
                    let v = self.check(x, H::None)?;
                    self.consume(v)?
                }
            };
            t.get_or_insert_with(|| v.ty.clone());
            out.push(v);
        }
        let Some(t) = t else {
            return err_hint("D016", span, "the type of this empty list isn't known", "give the variable a type, for example `var xs: [int] = []`");
        };
        if t == Ty::Unit {
            return err("D014", span, "these items give no value");
        }
        if let Some(n) = array {
            if n as usize != out.len() {
                return err("D010", span, format!("this array needs {n} items, found {}", out.len()));
            }
            return Ok(te(E::List(out), Ty::Array(Rc::new(t), n), span));
        }
        Ok(te(E::List(out), Ty::List(Rc::new(t)), span))
    }

    fn new_struct(&mut self, t: &TyEx, given: &[(String, Expr, Span)], h: H, span: Span) -> Res<TE> {
        let TyEx::Name(n, args, nspan) = t else { unreachable!() };
        let Some(s) = self.structs.get(n).cloned() else {
            return self.unknown_type(n, *nspan);
        };
        self.no_handle_by_hand(n, span)?;
        if s.machine && self.cx.machine.as_deref() != Some(n) {
            return err_hint("D033", span, format!("`{n}` is a machine, so it always starts from its starting values"), format!("write `{n}()`"));
        }
        let sub = self.cx.subst.clone();
        let mut map = Subst::new();
        if !args.is_empty() || s.generics.is_empty() {
            let Ty::Named(_, a) = self.ty(t, &sub)? else { unreachable!() };
            map = Self::sub_of(&s.generics, &a);
        } else if let Some(Ty::Named(m, a)) = self.lit(h) {
            if *m == **n {
                map = Self::sub_of(&s.generics, &a);
            }
        }
        let mut out: Vec<(String, TE)> = vec![];
        for (f, e, fs) in given {
            let Some((_, ft, _)) = s.fields.iter().find(|x| x.0 == *f) else {
                let v: Vec<String> = s.fields.iter().map(|f| format!("`{}`", f.0)).collect();
                return err_hint("D017", *fs, format!("`{n}` has no field `{f}`"), format!("it has {}", v.join(", ")));
            };
            if out.iter().any(|x| x.0 == *f) {
                return err("D005", *fs, format!("field `{f}` is given twice"));
            }
            let v = self.generic_arg(e, ft, &s.generics, &mut map)?;
            out.push((f.clone(), v));
        }
        let missing: Vec<String> = s.fields.iter().filter(|f| !out.iter().any(|o| o.0 == f.0)).map(|f| format!("`{}`", f.0)).collect();
        if !missing.is_empty() {
            return err("D018", span, format!("`{n}` also needs {}", missing.join(", ")));
        }
        let args = self.solved(&s.generics, &map, n, span)?;
        let t = Ty::Named(n.as_str().into(), args.into());
        self.check_finite(&t, &mut vec![], span)?;
        Ok(te(E::New(out), t, span))
    }

    fn solved(&self, generics: &[String], map: &Subst, n: &str, span: Span) -> Res<Vec<Ty>> {
        generics
            .iter()
            .map(|g| map.get(g).cloned().ok_or_else(|| diag("D016", span, format!("can't tell what `{g}` is in `{n}`"))))
            .collect()
    }

    /// Checks an owned value against a type that may still have open parameters.
    fn generic_arg(&mut self, e: &Expr, t: &TyEx, generics: &[String], map: &mut Subst) -> Res<TE> {
        if open(t, generics, map) {
            if let Some(v) = self.lambda_arg(e, t, generics, map)? {
                return Ok(v);
            }
            let v = self.check(e, H::None)?;
            let v = self.consume(v)?;
            unify(t, &v.ty, generics, map);
            if open(t, generics, map) {
                return Ok(v);
            }
            let t = self.ty(t, map)?;
            return self.coerce(v, &t);
        }
        let t = self.ty(t, map)?;
        self.want(e, &t)
    }

    fn variant(&mut self, t: &str, n: &str, args: Option<&[(bool, Expr)]>, h: H, span: Span) -> Res<TE> {
        let Some(e) = self.enums.get(t).cloned() else {
            return err("D017", span, format!("`{t}` has nothing called `{n}`"));
        };
        let Some(i) = e.variants.iter().position(|v| v.0 == n) else {
            let v: Vec<String> = e.variants.iter().map(|v| format!("`{}`", v.0)).collect();
            return err_hint("D017", span, format!("`{t}` has no variant `{n}`"), format!("it has {}", v.join(", ")));
        };
        let tys = &e.variants[i].1;
        let args = args.unwrap_or(&[]);
        if args.len() != tys.len() {
            return err("D018", span, format!("`{n}` takes {}, found {}", values(tys.len()), args.len()));
        }
        let mut map = Subst::new();
        if let H::Ty(want) = h {
            // `ok(x)` for `T ! E` and `some(x)` inside `T? ! E`
            let mut want = want;
            loop {
                match want {
                    Ty::Named(m, a) if **m == *t => {
                        map = Self::sub_of(&e.generics, a);
                        break;
                    }
                    _ => match want.as_option().or(want.as_result().map(|r| r.0)) {
                        Some(x) => want = x,
                        None => break,
                    },
                }
            }
        }
        let mut out = vec![];
        for ((m, a), t) in args.iter().zip(tys) {
            if *m {
                return err("D018", a.span, "`mut` is not used here");
            }
            out.push(self.generic_arg(a, t, &e.generics, &mut map)?);
        }
        let targs = self.solved(&e.generics, &map, n, span).map_err(|mut d| {
            d.hint = Some("give the variable a type".into());
            d
        })?;
        let ty = Ty::Named(t.into(), targs.into());
        self.check_finite(&ty, &mut vec![], span)?;
        Ok(te(E::Variant(i, out), ty, span))
    }

    // ---- operators ----

    fn binary(&mut self, op: &'static str, a: &Expr, b: &Expr, h: H, span: Span) -> Res<TE> {
        if op == "&&" || op == "||" {
            let a = self.cond(a)?;
            let short = self.cx.flow.clone();
            let b = self.cond(b)?;
            self.cx.flow = short.join(std::mem::take(&mut self.cx.flow));
            return Ok(te(E::Bin(op, Box::new(a), Box::new(b)), Ty::Bool, span));
        }
        let cmp = matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=");
        // a bare number takes its type from the other side
        let bare = |e: &Expr| matches!(e.kind, EK::Int(_) | EK::Float(_));
        let hint = self.lit(h).filter(|t| !cmp && t.is_num() && !(matches!(op, "*" | "/") && matches!(t, Ty::Qty(_))));
        let hh = hint.as_ref().map_or(H::None, H::Ty);
        let untyped = |e: &Expr| matches!(&e.kind, EK::Ident(n) if n == "none") || matches!(&e.kind, EK::List(v) if v.is_empty()) || matches!(&e.kind, EK::Map(v) if v.is_empty());
        if (bare(a) && !bare(b)) || (cmp && untyped(a)) {
            let r = self.check(b, hh)?;
            let t = self.base(&r.ty);
            let t = if matches!((op, &t), ("*" | "/", Ty::Qty(_))) || (op == "*" && framed(&t).is_some()) { Ty::F64 } else { t };
            let l = self.check(a, H::Ty(&t))?;
            return self.apply(op, l, r, span);
        }
        let l = self.check(a, hh)?;
        self.arith(op, l, b, span)
    }

    fn arith(&mut self, op: &'static str, l: TE, b: &Expr, span: Span) -> Res<TE> {
        let t = self.base(&l.ty);
        // a plain number next to a measurement is a `float`
        let plain = matches!((op, &t), ("*" | "/", Ty::Qty(_))) || (matches!(op, "*" | "/") && framed(&t).is_some());
        let t = if plain { Ty::F64 } else { t };
        let mark = self.cx.frozen.len();
        if let (Some((r, p)), true) = (root(&l), !self.is_scalar(&l.ty)) {
            self.cx.frozen.push((r, p, "it is being read in the same expression"));
        }
        // An `if`, a `match` or a block would hold what it gives to that
        // `float`. One that gives no plain number has a type of its own:
        // `a / (if far { 2m } else { 50cm })`
        let own = plain && matches!(b.kind, EK::If(..) | EK::IfLet(..) | EK::Match(..) | EK::Block(_)) && !gives_number(b);
        let r = self.check(b, if own { H::None } else { H::Ty(&t) });
        self.cx.frozen.truncate(mark);
        self.apply(op, l, r?, span)
    }

    fn apply(&mut self, op: &'static str, l: TE, r: TE, span: Span) -> Res<TE> {
        let (l, r) = (self.unrange(l), self.unrange(r));
        if matches!(framed(&l.ty).or(framed(&r.ty)), Some(frames::Framed::Vector(..) | frames::Framed::Point(_))) {
            return self.frame_op(op, l, r, span);
        }
        let (a, b) = (l.ty.clone(), r.ty.clone());
        let mk = |t: Ty, l, r| Ok(te(E::Bin(op, Box::new(l), Box::new(r)), t, span));
        let same = || -> Res<()> {
            if a == b {
                return Ok(());
            }
            if let (Ty::Qty(_) | Ty::F64 | Ty::Int(_), Ty::Qty(_)) | (Ty::Qty(_), Ty::F64 | Ty::Int(_)) = (&a, &b) {
                let show = |t: &Ty| if let Ty::Qty(d) = t { format!("in `{}`", d.name()) } else { "a plain number".into() };
                let mut d = diag("D011", span, format!("`{op}` needs the same unit on both sides: left is {}, right is {}", show(&a), show(&b)));
                if let (Ty::Qty(x), Ty::Qty(y)) = (&a, &b) {
                    d.hint = turn_hint(*x, *y).or(turn_hint(*y, *x));
                }
                return Err(d);
            }
            let mut d = diag("D010", span, format!("`{op}` needs the same type on both sides: left is `{a}`, right is `{b}`"));
            match (&a, &b) {
                (Ty::Int(_), Ty::F64) | (Ty::F64, Ty::Int(_)) => d.hint = Some("convert the whole number with `float(...)`".into()),
                (Ty::Int(x), Ty::Int(_)) => d.hint = Some(format!("convert one side, for example with `{}(...)`", x.name())),
                (x, y) if x.as_option() == Some(y) || y.as_option() == Some(x) => {
                    d.hint = Some("one side may be missing. Say what counts then with `else`, or use `if let`".into())
                }
                (Ty::Str, _) if op == "+" => d.hint = Some("put the value in the text: `\"... {x}\"`".into()),
                _ => {}
            }
            Err(d)
        };
        match op {
            "==" | "!=" => {
                same()?;
                if matches!(a, Ty::Unit | Ty::Never) {
                    return err("D014", span, "there are no values to compare");
                }
                self.no_compare(&a, span)?;
                if self.holds_fn(&a) {
                    let what = if matches!(a, Ty::Fn(..)) { "function values can't be compared".to_string() } else { format!("a `{a}` holds a function value, and those can't be compared") };
                    return err_hint("D079", span, what, "two functions can do the same thing and still be two. Compare what they give, or the other fields");
                }
                mk(Ty::Bool, l, r)
            }
            "<" | ">" | "<=" | ">=" => {
                same()?;
                if !a.is_num() && a != Ty::Str {
                    return err("D010", span, format!("`{op}` can't order `{a}`"));
                }
                mk(Ty::Bool, l, r)
            }
            "+" if a == Ty::Str && b == Ty::Str => mk(Ty::Str, l, r),
            "+" | "-" | "%" => {
                same()?;
                if !a.is_num() {
                    return err("D010", span, format!("`{op}` needs numbers, found `{a}`"));
                }
                self.zero(op, &a, &r)?;
                mk(a, l, r)
            }
            "*" | "/" => {
                let dim = |t: &Ty| match t {
                    Ty::Qty(d) => Some(*d),
                    Ty::F64 => Some(Dim::default()),
                    _ => None,
                };
                self.zero(op, &a, &r)?;
                if let (Some(x), Some(y)) = (dim(&a), dim(&b)) {
                    // a product is taken as a whole: the angle counts until its end
                    let whole = |c: &Self, e: &TE, d: Dim| match e.kind {
                        E::Bin("*" | "/", ..) => c.products.get(&(e.span.file, e.span.lo, e.span.hi)).copied().unwrap_or(d),
                        _ => d,
                    };
                    let (x, y) = (whole(self, &l, x), whole(self, &r, y));
                    let d = if op == "*" { x.times(y) } else { x.over(y) };
                    self.products.insert((span.file, span.lo, span.hi), d);
                    let d = d.settle();
                    return mk(if d.is_none() { Ty::F64 } else { Ty::Qty(d) }, l, r);
                }
                if let (Ty::Qty(_), Ty::Int(_)) | (Ty::Int(_), Ty::Qty(_)) = (&a, &b) {
                    return err_hint("D010", span, format!("`{op}` can't mix `{a}` and `{b}`"), "convert the whole number with `float(...)`");
                }
                same()?;
                if !a.is_num() {
                    return err("D010", span, format!("`{op}` needs numbers, found `{a}`"));
                }
                mk(a, l, r)
            }
            _ => {
                same()?;
                if !matches!(a, Ty::Int(_)) {
                    return err("D010", span, format!("`{op}` needs whole numbers, found `{a}`"));
                }
                mk(a, l, r)
            }
        }
    }

    fn zero(&self, op: &str, t: &Ty, r: &TE) -> Res<()> {
        if matches!(op, "/" | "%") && matches!(t, Ty::Int(_)) && fold(r) == Some(Const::I(0)) {
            return err("D009", r.span, "this divides by zero");
        }
        Ok(())
    }

    // ---- calls ----

    fn call(&mut self, f: &Expr, args: &[(bool, Expr)], h: H, span: Span) -> Res<TE> {
        match &f.kind {
            EK::Ident(n) => {
                if self.lookup(n).is_some() || self.outside(n) {
                    let v = self.check(f, H::None)?;
                    if !matches!(v.ty, Ty::Fn(..)) && v.ty.as_option().is_none() && v.ty.as_result().is_none() {
                        return err("D019", f.span, format!("`{n}` is not a function"));
                    }
                    return self.call_value(v, args, span);
                }
                match n.as_str() {
                    "some" => return self.variant("Option", n, Some(args), h, span),
                    "ok" | "err" => return self.variant("Result", n, Some(args), h, span),
                    _ => {}
                }
                if n == "all_sent" {
                    // everything the motor got in this test, the `off` values too
                    let motor = match args {
                        [(false, Expr { kind: EK::Ident(m), .. })] => self.funcs.get(&format!("{m}'all")).cloned(),
                        _ => None,
                    };
                    let Some(d) = motor else {
                        return err_hint("D007", span, "`all_sent` takes the name of a motor", "it gives every value that the motor got in this test, in order: `all_sent(set_pump)`");
                    };
                    if !self.cx.is_test {
                        return err_hint("D061", span, "`all_sent` is for tests", "outside of a test nothing keeps what a motor got. `sent(set_pump)` is the last value");
                    }
                    return self.call_fn(&d, None, &[], h, span);
                }
                if n == "sent" {
                    // `sent(set_pump)`: the argument is the name of a motor, not a value
                    let motor = match args {
                        [(false, Expr { kind: EK::Ident(m), .. })] => self.funcs.get(&format!("{m}'sent")).cloned(),
                        // with a time after it: what it had that long ago
                        [(false, Expr { kind: EK::Ident(m), .. }), (false, _)] => {
                            let d = self.funcs.get(&format!("{m}'past")).cloned();
                            if d.is_some() {
                                self.past.insert(m.clone());
                            }
                            d
                        }
                        _ => None,
                    };
                    let Some(d) = motor else {
                        return err_hint("D007", span, "`sent` takes the name of a motor", "it gives the last value that the motor got: `sent(set_pump)`. With a time after it, what the motor had that long ago: `sent(set_pump, 200ms)`");
                    };
                    return self.call_fn(&d, None, &args[1..], h, span);
                }
                if n == "age" && !self.funcs.contains_key("age") {
                    // `age(range_ahead)`: the argument is the name of a sensor, not a value
                    let sensor = match args {
                        [(false, Expr { kind: EK::Ident(m), .. })] => self.funcs.get(&format!("{m}'age")).cloned(),
                        _ => None,
                    };
                    let Some(d) = sensor else {
                        return err_hint("D007", span, "`age` takes the name of a sensor with `fresh`", "it gives how long ago the reading that the sensor keeps was taken: `age(range_ahead)`");
                    };
                    return self.call_fn(&d, None, &[], h, span);
                }
                if n == "setting'given" {
                    let [(_, Expr { kind: EK::Ident(name), span: at }), (_, value)] = args else { unreachable!() };
                    let Some(k) = self.settings.iter().position(|s| s.name == *name) else {
                        return err_hint("D007", *at, format!("`{name}` is not a setting"), "`given` sets what a sensor reads, `given lid_closed() = true`, or what a setting is, `given speed = 0.1m/s`");
                    };
                    let t = self.settings[k].value.ty.clone();
                    let v = self.want(value, &t)?;
                    return Ok(te(E::Prim("setting_given", vec![te(E::Int(k as i128), Ty::Int(INT), span), v]), Ty::Unit, span));
                }
                if n == "recorded'given" {
                    let path = match args {
                        [(false, Expr { kind: EK::Str(parts), .. })] => match &parts[..] {
                            [Part::Text(t)] => Some(t.clone()),
                            _ => None,
                        },
                        _ => None,
                    };
                    let Some(path) = path else {
                        return err_hint("D064", span, "`given recorded` takes the file of one recording", "write `given recorded(\"run.rec\")`. A recording is made with `dyno run file.dy hw.c --record`");
                    };
                    let at = match self.files.get(span.file as usize) {
                        Some(f) => std::path::Path::new(f).with_file_name(&path).to_string_lossy().into_owned(),
                        None => path,
                    };
                    let i = self.recordings.iter().position(|r| r.0 == at).unwrap_or_else(|| {
                        self.recordings.push((at, span));
                        self.recordings.len() - 1
                    });
                    return Ok(te(E::Prim("recorded", vec![te(E::Int(i as i128), Ty::Int(INT), span)]), Ty::Unit, span));
                }
                if let (Some(s), Some(d)) = (n.strip_suffix("'given"), self.funcs.get(n)) {
                    // the last three are the reading, its delay and its age, the others are what the sensor is asked with
                    let want = d.params.len() - 3;
                    if args.len() - 3 != want {
                        let sig: Vec<String> = d.params[..want].iter().map(|p| p.name.clone()).collect();
                        let hint = if want == 0 { format!("write `given {s}() = ...`") } else { format!("it takes: {}", sig.join(", ")) };
                        return err_hint("D018", f.span, format!("`{s}` takes {want} value{}, found {}", if want == 1 { "" } else { "s" }, args.len() - 3), hint);
                    }
                    let late = &args[args.len() - 1].1;
                    // a group has `'age` when its sensors have `fresh`
                    let keeps = self.funcs.contains_key(&format!("{s}'fresh")) || self.funcs.contains_key(&format!("{s}'age"));
                    if !keeps && !matches!(late.kind, EK::Qty(v, _) if v == 0.0) {
                        return err_hint("D096", late.span, format!("`{}` keeps no reading, so one can't come late", self.shown(s)), "`late` is for a sensor with `fresh`: that one counts from when a reading was taken");
                    }
                }
                if let (Some(s), Some(d)) = (n.strip_suffix("'changing"), self.funcs.get(n).cloned()) {
                    // the reading has to be one that can take a step: a measurement or a `float`
                    let t = self.ty(&d.params[0].ty, &Subst::default())?;
                    if !matches!(t.as_option().unwrap_or(&t), Ty::Qty(_) | Ty::F64) {
                        return err_hint("D065", f.span, format!("`{s}` reads `{t}`, and that can't change by a rate"), "`changing by` is for a sensor that reads a measurement or a `float`. Give this one its readings with `given ... after`");
                    }
                }
                if let Some(d) = self.funcs.get(n).cloned() {
                    return self.call_fn(&d, None, args, h, span);
                }
                if let Some(r) = self.io_call(n, args, span) {
                    return r;
                }
                if let Some(s) = n.strip_suffix("'given") {
                    return err_hint("D007", f.span, format!("`{s}` is not a sensor"), "`given` sets what a `sensor fn` reads in a test: `given lid_closed() = true`");
                }
                if let Some(s) = n.strip_suffix("'changing") {
                    return err_hint("D007", f.span, format!("`{s}` is not a sensor that can be given a rate"), "`changing by` is for a `sensor fn` that is asked without values");
                }
                if PRIMS.contains(&n.as_str()) || IK::parse(n).is_some() || matches!(n.as_str(), "float" | "f32") {
                    return self.prim(n, args, h, span);
                }
                let mut d = diag("D007", f.span, format!("there is no function called `{n}`"));
                let near = self.funcs.keys().map(|s| s.as_str()).filter(|s| !s.contains('\'')).chain(PRIMS.iter().copied()).chain(io::NAMES.iter().copied()).filter(|c| close(c, n)).min();
                d.hint = match n.as_str() {
                    "println" | "printf" => Some("use `print(...)`".into()),
                    "len" => Some("write `x.len`".into()),
                    "delay" | "wait" | "usleep" => Some("`sleep(100ms)` waits".into()),
                    _ => near.map(|c| format!("did you mean `{c}`?")),
                };
                Err(d)
            }
            EK::Field(b, n) => {
                if let Some(f) = self.frame_name(b) {
                    return self.frame_call(&f, n, args, span);
                }
                if let Some(t) = self.type_ident(b) {
                    if let Some(r) = self.ranges.get(&t).cloned() {
                        if n != "clamp" && n != "check" {
                            return err_hint("D017", span, format!("`{t}` has nothing called `{n}`"), "it has `clamp` and `check`");
                        }
                        let [(false, x)] = args else { return err("D018", span, format!("`{n}` takes one value")) };
                        let v = self.check(x, H::Ty(&r.base))?;
                        let v = self.unrange(v);
                        if v.ty != r.base {
                            return self.mismatch(&v.ty, &r.base, v.span);
                        }
                        let rt = Ty::Range(t.as_str().into());
                        return Ok(if n == "clamp" {
                            te(E::Prim("clamp", vec![v]), rt, span)
                        } else {
                            te(E::Prim("check", vec![v]), Ty::option(rt), span)
                        });
                    }
                    return self.variant(&t, n, Some(args), h, span);
                }
                let recv = self.check(b, H::None)?;
                if n == "copy" && args.is_empty() {
                    let t = recv.ty.clone();
                    self.no_copy(&t, span, None)?;
                    if !is_place(&recv) || !self.needs_drop(&t) {
                        return Ok(recv);
                    }
                    return Ok(te(E::Copy(Box::new(recv)), t, span));
                }
                match &recv.ty {
                    Ty::List(_) if LIST_FNS.contains(&n.as_str()) => {
                        let d = self.funcs[&format!("{n}'list")].clone();
                        self.call_fn(&d, Some(recv), args, h, span)
                    }
                    t if self.is_text_method(t, n) => self.text_method(recv, n, args, h, span),
                    Ty::List(_) | Ty::Array(..) | Ty::Str => self.list_method(recv, n, args, span),
                    Ty::Map(..) => self.map_method(recv, n, args, span),
                    t if framed(t).is_some() => self.frame_method(recv, n, args, span),
                    Ty::Named(o, _) => {
                        let Some(d) = self.funcs.get(&format!("{o}.{n}")).cloned() else {
                            // a field that holds a function is called like a method
                            let fields = self.fields(&recv.ty)?;
                            if fields.iter().any(|f| f.0 == *n && matches!(f.1, Ty::Fn(..))) {
                                let v = self.field(recv, n, f.span)?;
                                if let Some(s) = &mut self.seen {
                                    s.types.push((f.span, v.ty.to_string()));
                                }
                                return self.call_value(v, args, span);
                            }
                            let have: Vec<String> = self.funcs.keys().filter_map(|k| k.strip_prefix(&format!("{o}."))).map(|k| format!("`{k}`")).collect();
                            let mut d = diag("D017", span, format!("`{}` has no method `{n}`", recv.ty));
                            if recv.ty.as_option().is_some() || recv.ty.as_result().is_some() {
                                d.hint = Some("take the value out first with `else` or `match`".into());
                            } else if !have.is_empty() {
                                let mut have = have;
                                have.sort();
                                d.hint = Some(format!("it has {}", have.join(", ")));
                            }
                            return Err(d);
                        };
                        self.call_fn(&d, Some(recv), args, h, span)
                    }
                    t => err("D017", span, format!("`{t}` has no method `{n}`")),
                }
            }
            _ => {
                let v = self.check(f, H::None)?;
                if !matches!(v.ty, Ty::Fn(..)) && v.ty.as_option().is_none() && v.ty.as_result().is_none() {
                    return err("D019", f.span, "this is not a function");
                }
                self.call_value(v, args, span)
            }
        }
    }

    fn call_fn(&mut self, f: &Rc<Func>, recv: Option<TE>, args: &[(bool, Expr)], h: H, span: Span) -> Res<TE> {
        let helper = f.name.ends_with("'list") || f.name.ends_with("'text");
        let shown = f.name.split('\'').next().unwrap();
        if !helper {
            self.saw_call(f, span);
        }
        let skip = recv.is_some() as usize;
        if args.len() + skip != f.params.len() {
            let sig: Vec<String> = f.params[skip..].iter().map(|p| p.name.clone()).collect();
            return err_hint(
                "D018",
                span,
                format!("`{shown}` takes {}, found {}", values(f.params.len() - skip), args.len()),
                if sig.is_empty() { "it takes none".to_string() } else { format!("it takes: {}", sig.join(", ")) },
            );
        }
        let mut map = Subst::new();
        let mark = self.cx.frozen.len();
        let mut out: Vec<(Mode, TE)> = vec![];
        let mut recv = recv;
        for (i, p) in f.params.iter().enumerate() {
            let v = if let Some(r) = recv.take() {
                unify(&p.ty, &r.ty, &f.generics, &mut map);
                match p.mode {
                    Mode::Mut => self.check_mutable(&r)?,
                    Mode::Own => {
                        let r = self.consume(r)?;
                        out.push((p.mode, r));
                        continue;
                    }
                    Mode::Borrow => {}
                }
                r
            } else {
                let (m, a) = &args[i - skip];
                if *m && p.mode != Mode::Mut {
                    return err("D043", a.span, format!("`{}` doesn't change this value, so leave out `mut`", f.name));
                }
                match p.mode {
                    Mode::Own => self.generic_arg(a, &p.ty, &f.generics, &mut map)?,
                    Mode::Mut => {
                        let v = self.check(a, H::None)?;
                        if !*m {
                            return err_hint("D043", a.span, format!("`{}` changes this value", f.name), "show it at the call: `mut ...`");
                        }
                        self.check_mutable(&v)?;
                        unify(&p.ty, &v.ty, &f.generics, &mut map);
                        let t = self.ty(&p.ty, &map)?;
                        if t != v.ty {
                            return self.mismatch(&v.ty, &t, v.span);
                        }
                        v
                    }
                    Mode::Borrow => {
                        if open(&p.ty, &f.generics, &map) {
                            match self.lambda_arg(a, &p.ty, &f.generics, &mut map)? {
                                Some(v) => v,
                                None => {
                                    let v = self.check(a, H::None)?;
                                    if matches!(p.ty, TyEx::Fn(..)) && !matches!(v.ty, Ty::Fn(..) | Ty::Never) {
                                        return err_hint("D010", v.span, format!("`{shown}` takes a function here, found `{}`", v.ty), "write one in its place: `fn(x) { ... }`");
                                    }
                                    unify(&p.ty, &v.ty, &f.generics, &mut map);
                                    v
                                }
                            }
                        } else {
                            let t = self.ty(&p.ty, &map)?;
                            let v = self.check(a, H::Ty(&t))?;
                            self.coerce(v, &t)?
                        }
                    }
                }
            };
            if is_place(&v) && (p.mode == Mode::Mut || !self.is_scalar(&v.ty)) {
                if let Some((r, path)) = root(&v) {
                    self.cx.frozen.push((r, path, "it is already used in this call"));
                }
            }
            out.push((p.mode, v));
        }
        self.cx.frozen.truncate(mark);
        self.overlap(&out)?;
        if let H::Ty(t) = h {
            if f.generics.iter().any(|g| !map.contains_key(g)) {
                unify(&f.ret, t, &f.generics, &mut map);
            }
        }
        if helper && shown == "map" && map.get("U") == Some(&Ty::Unit) {
            return err_hint("D014", span, "this function gives nothing back, so `map` has nothing to put in its list", "go through the list with `for`");
        }
        let targs = self.solved(&f.generics, &map, shown, span)?;
        // a borrowed argument was checked before the last parameter was known
        for (i, (m, v)) in out.iter_mut().enumerate() {
            let t = self.ty(&f.params[i].ty, &map)?;
            if v.ty != t {
                let x = std::mem::replace(v, te(E::Unit, Ty::Unit, span));
                *v = if *m == Mode::Mut { return self.mismatch(&x.ty, &t, x.span) } else { self.coerce(x, &t)? };
            }
        }
        let i = self.instance(f, targs, false)?;
        if helper {
            self.asked.entry(i).or_insert(span);
        }
        if self.cx.par.is_some() {
            self.hang[self.cur].shared.push((i, span));
        }
        if self.cx.within > 0 {
            self.hang[self.cur].guarded.push((i, span));
        } else {
            self.hang[self.cur].calls.push(i);
        }
        Ok(te(E::Call(i, out), self.insts[i].ret.clone(), span))
    }

    /// Where a place is. The item that a loop hands out is inside its list.
    fn whole(&self, e: &TE) -> Option<(usize, Vec<Step>)> {
        let (mut r, mut p) = root(e)?;
        while let Some((list, at)) = self.cx.items.get(&r) {
            let mut q = at.clone();
            q.push(Step::Index);
            q.append(&mut p);
            (r, p) = (*list, q);
        }
        Some((r, p))
    }

    /// Two arguments may only share memory if neither of them changes it.
    fn overlap(&mut self, args: &[(Mode, TE)]) -> Res<()> {
        for (i, (m, a)) in args.iter().enumerate() {
            for (n, b) in &args[i + 1..] {
                if *m != Mode::Mut && *n != Mode::Mut {
                    continue;
                }
                let by_ref = |s: &mut Self, m: Mode, e: &TE| m == Mode::Mut || (is_place(e) && !s.is_scalar(&e.ty));
                if !by_ref(self, *m, a) || !by_ref(self, *n, b) {
                    continue;
                }
                if let (Some((ra, pa)), Some((rb, pb))) = (self.whole(a), self.whole(b)) {
                    if ra == rb && pa.iter().zip(&pb).all(|(x, y)| x == y) {
                        // the name as it is written: of the two, the one that holds the other
                        let named = if pa.len() < pb.len() { a } else { b };
                        let n = &self.cx.vars[root(named).map_or(ra, |r| r.0)].name;
                        return err_hint("D042", b.span, format!("this call changes `{n}` while also using it"), format!("pass `{n}.copy()`"));
                    }
                }
            }
        }
        Ok(())
    }

    /// The keys of a map are compared and hashed, so they are values that come
    /// out the same every time.
    fn check_key(&mut self, k: &Ty, span: Span) -> Res<()> {
        let base = self.base(k);
        // `nothing` stands for a type parameter while its struct is declared
        if matches!(base, Ty::Int(_) | Ty::Str | Ty::Bool | Ty::Unit) || self.plain_enum(&base) {
            return Ok(());
        }
        let fix = match &base {
            Ty::F64 | Ty::F32 => "use a whole number as the key, for example `int(round(x))`",
            Ty::Qty(_) => "use a whole number as the key, for example the millimetres: `int(round(x / 1mm))`",
            Ty::Named(n, _) if self.enums.contains_key(&**n) => "an enum is a key when none of its cases holds a value",
            _ => "use a whole number or a text that stands for it",
        };
        let why = match base {
            Ty::Qty(_) => ". A measurement seldom comes out the same twice",
            Ty::F64 | Ty::F32 => ". A number with a fraction seldom comes out the same twice",
            _ => "",
        };
        err_hint("D072", span, format!("a key of a map is a whole number, a text or a `bool`, found `{k}`{why}"), fix)
    }

    /// The key in `m[key]` and in the methods of a map. The map is only read
    /// while the key is worked out.
    fn map_key(&mut self, m: &TE, key: &Expr, k: &Ty) -> Res<TE> {
        let mark = self.cx.frozen.len();
        if let (Some((r, p)), true) = (root(m), is_place(m)) {
            self.cx.frozen.push((r, p, "it is being read in the same expression"));
        }
        let x = self.check(key, H::Ty(k));
        self.cx.frozen.truncate(mark);
        let x = x?;
        if self.base(&x.ty) != self.base(k) && x.ty != Ty::Never {
            return err("D010", x.span, format!("the keys of this map are `{k}`, found `{}`", x.ty));
        }
        self.coerce(x, k)
    }

    /// What a key is, when that is written in the program.
    fn written_key(&mut self, e: &TE) -> Option<String> {
        match &e.kind {
            E::Str(s) => Some(format!("{s:?}")),
            E::Variant(i, v) if v.is_empty() => Some(format!("{}.{}", e.ty, self.variants(&e.ty).ok()?.get(*i)?.0)),
            E::Retag(x) => self.written_key(x),
            _ => match fold(e)? {
                Const::I(n) => Some(n.to_string()),
                Const::B(b) => Some(b.to_string()),
                Const::F(_) => None,
            },
        }
    }

    fn map_lit(&mut self, pairs: &[(Expr, Expr)], h: H, span: Span) -> Res<TE> {
        let (mut k, mut v) = match self.lit(h) {
            Some(Ty::Map(k, v)) => (Some((*k).clone()), Some((*v).clone())),
            _ => (None, None),
        };
        let mut out: Vec<(TE, TE)> = vec![];
        let mut written: HashMap<String, Span> = HashMap::new();
        for (a, b) in pairs {
            let key = match &k {
                Some(t) => {
                    let x = self.check(a, H::Ty(t))?;
                    if self.base(&x.ty) != self.base(t) && x.ty != Ty::Never {
                        return err("D010", x.span, format!("the keys of this map are `{t}`, found `{}`", x.ty));
                    }
                    self.coerce(x, t)?
                }
                None => {
                    let x = self.check(a, H::None)?;
                    if x.ty == Ty::Unit {
                        return err("D014", x.span, "this key gives no value");
                    }
                    self.check_key(&x.ty, x.span)?;
                    x
                }
            };
            k.get_or_insert_with(|| key.ty.clone());
            // a text that is the key is read after its value is worked out. A value
            // that is only a name goes into the map as it is, and the key can still
            // be read from there: `[k: k]`
            fn name(e: &Expr) -> bool {
                match &e.kind {
                    EK::Ident(_) => true,
                    EK::Field(b, _) => name(b),
                    _ => false,
                }
            }
            let mark = self.cx.frozen.len();
            if let (Some((r, p)), false, false) = (root(&key).filter(|_| is_place(&key)), self.is_scalar(&key.ty), name(b)) {
                self.cx.frozen.push((r, p, "it is being read in the same expression"));
            }
            let val = match &v {
                Some(t) => self.want(b, t),
                None => self.check(b, H::None).and_then(|x| self.consume(x)),
            };
            self.cx.frozen.truncate(mark);
            let val = val?;
            v.get_or_insert_with(|| val.ty.clone());
            if let Some(w) = self.written_key(&key) {
                if let Some(first) = written.insert(w.clone(), key.span) {
                    let mut d = diag("D073", key.span, format!("the key `{w}` is in this map twice"));
                    d.notes.push(format!("the first one is at @{}:{}@", first.file, first.lo));
                    d.hint = Some("a key stands for one value. Take one of the two out".into());
                    return Err(d);
                }
            }
            out.push((key, val));
        }
        let (Some(k), Some(v)) = (k, v) else {
            return err_hint("D016", span, "the type of this empty map isn't known", "give the variable a type, for example `var m: [str: int] = [:]`");
        };
        if v == Ty::Unit {
            return err("D014", span, "these values give no value");
        }
        Ok(te(E::Map(out), Ty::Map(Rc::new(k), Rc::new(v)), span))
    }

    fn map_method(&mut self, recv: TE, n: &str, args: &[(bool, Expr)], span: Span) -> Res<TE> {
        let Ty::Map(k, v) = recv.ty.clone() else { unreachable!() };
        let (k, v) = ((*k).clone(), (*v).clone());
        let count = match n {
            "get" | "has" | "remove" => 1,
            "keys" | "clear" => 0,
            "len" => return err_hint("D017", span, "`len` is not called", "write `x.len` without `()`"),
            "push" | "put" | "set" | "insert" | "add" => return err_hint("D017", span, format!("`{}` has no method `{n}`", recv.ty), "a value goes in with `map[key] = value`"),
            _ => return err_hint("D017", span, format!("`{}` has no method `{n}`", recv.ty), "it has `get`, `has`, `remove`, `keys`, `clear`, `copy`"),
        };
        if args.len() != count {
            return err("D018", span, format!("`{n}` takes {count} value{}, found {}", if count == 1 { "" } else { "s" }, args.len()));
        }
        if let Some((_, a)) = args.iter().find(|a| a.0) {
            return err("D043", a.span, "`mut` is not used here");
        }
        if matches!(n, "remove" | "clear") {
            self.check_mutable(&recv)?;
        }
        Ok(match n {
            "keys" => te(E::Prim("map_keys", vec![recv]), Ty::List(Rc::new(k)), span),
            "clear" => te(E::Prim("map_clear", vec![recv]), Ty::Unit, span),
            _ => {
                let key = self.map_key(&recv, &args[0].1, &k)?;
                let (p, t) = match n {
                    "get" => ("map_get", Ty::option(v)),
                    "has" => ("map_has", Ty::Bool),
                    _ => ("map_remove", Ty::option(v)),
                };
                te(E::Prim(p, vec![recv, key]), t, span)
            }
        })
    }

    fn list_method(&mut self, recv: TE, n: &str, args: &[(bool, Expr)], span: Span) -> Res<TE> {
        let int = Ty::Int(INT);
        let mark = self.cx.frozen.len();
        let item = match &recv.ty {
            Ty::List(t) | Ty::Array(t, _) => (**t).clone(),
            _ => Ty::Str,
        };
        let list = matches!(recv.ty, Ty::List(_));
        let known: &[&str] = match recv.ty {
            Ty::List(_) => &["push", "pop", "clear", "reserve", "swap", "copy", "sum", "dot"],
            Ty::Array(..) => &["swap", "copy", "sum", "dot"],
            _ => &["slice", "copy"],
        };
        let base = self.base(&item);
        if let ("sum" | "dot", true, Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_)) = (n, recv.ty != Ty::Str, &base) {
            return self.total(recv, n, args, base, span);
        }
        let want = match n {
            "push" if list => vec![item.clone()],
            "pop" | "clear" if list => vec![],
            "reserve" if list => vec![int.clone()],
            "swap" if recv.ty != Ty::Str => vec![int.clone(), int.clone()],
            "slice" if recv.ty == Ty::Str => vec![int.clone(), int],
            "len" => return err_hint("D017", span, "`len` is not called", "write `x.len` without `()`"),
            _ => {
                let v: Vec<String> = known.iter().map(|k| format!("`{k}`")).collect();
                return err_hint("D017", span, format!("`{}` has no method `{n}`", recv.ty), format!("it has {}", v.join(", ")));
            }
        };
        if want.len() != args.len() {
            return err("D018", span, format!("`{n}` takes {}, found {}", values(want.len()), args.len()));
        }
        if n != "slice" {
            self.check_mutable(&recv)?;
        }
        if let Some((r, p)) = root(&recv) {
            self.cx.frozen.push((r, p, "it is already used in this call"));
        }
        let mut v = vec![recv];
        for (t, (m, a)) in want.iter().zip(args) {
            if *m {
                return err("D043", a.span, "`mut` is not used here");
            }
            v.push(self.want(a, t)?);
        }
        self.cx.frozen.truncate(mark);
        let (p, t) = match n {
            "push" => ("push", Ty::Unit),
            "pop" => ("pop", Ty::option(item)),
            "clear" => ("clear", Ty::Unit),
            "reserve" => ("reserve", Ty::Unit),
            "swap" => ("swap", Ty::Unit),
            _ => ("slice", Ty::Str),
        };
        Ok(te(E::Prim(p, v), t, span))
    }

    /// `xs.sum()` and `xs.dot(ys)`.
    fn total(&mut self, recv: TE, n: &str, args: &[(bool, Expr)], base: Ty, span: Span) -> Res<TE> {
        if n == "sum" {
            if !args.is_empty() {
                return err("D018", span, format!("`sum` takes 0 values, found {}", args.len()));
            }
            return Ok(te(E::Prim("sum", vec![recv]), base, span));
        }
        let [(false, b)] = args else { return err("D018", span, format!("`dot` takes 1 value, found {}", args.len())) };
        let b = self.check(b, H::None)?;
        let other = match &b.ty {
            Ty::List(t) | Ty::Array(t, _) => self.base(t),
            t => return err("D010", b.span, format!("`dot` needs a second list, found `{t}`")),
        };
        // the type of one product is the type of the whole
        let one = self.apply("*", te(E::Unit, base, span), te(E::Unit, other, b.span), span)?;
        if !one.ty.is_float() {
            return err_hint("D010", span, format!("`dot` needs lists of measurements, found `{}`", one.ty), "for whole numbers, write the loop");
        }
        Ok(te(E::Prim("dot", vec![recv, b]), one.ty, span))
    }

    fn prim(&mut self, n: &str, args: &[(bool, Expr)], h: H, span: Span) -> Res<TE> {
        let name = PRIMS.iter().find(|p| **p == n).copied().unwrap_or("cast");
        let count = match name {
            "now" | "program_ends" | "program_crashes" => 0,
            "min" | "max" | "atan2" => 2,
            _ => 1,
        };
        if args.len() != count {
            let mut d = diag("D018", span, format!("`{n}` takes {count} value{}, found {}", if count == 1 { "" } else { "s" }, args.len()));
            if n == "print" && args.len() > 1 {
                d.hint = Some("put them into one text: `print(\"{a} {b}\")`".into());
            }
            return Err(d);
        }
        if let Some((_, a)) = args.iter().find(|a| a.0) {
            return err("D043", a.span, format!("`{n}` doesn't change this value, so leave out `mut`"));
        }
        let second = Ty::Qty(Dim([0, 0, 1, 0, 0, 0]));
        let angle = Ty::Qty(Dim([0, 0, 0, 0, 0, 1]));
        if name == "now" {
            return Ok(te(E::Prim("now", vec![]), second, span));
        }
        if name == "program_ends" || name == "program_crashes" {
            if !self.cx.is_test {
                return err_hint("D061", span, format!("`{name}` is for tests"), "in a test it gives every motor what it gets at that moment, so the test can look at it with `sent`");
            }
            return Ok(te(E::Prim(name, vec![]), Ty::Unit, span));
        }
        if name == "sleep" {
            let d = self.duration(&args[0].1, "a pause")?;
            return Ok(te(E::Prim("sleep", vec![d]), Ty::Unit, span));
        }
        let hint = match name {
            "min" | "max" | "abs" => h,
            "sin" | "cos" | "tan" => H::Ty(&angle),
            "sqrt" | "floor" | "ceil" | "round" | "asin" | "acos" | "atan" | "exp" | "ln" => H::Ty(&Ty::F64),
            _ => H::None,
        };
        let hint = if let H::Discard = hint { H::None } else { hint };
        let v = self.check(&args[0].1, hint)?;
        if name == "print" {
            if matches!(v.ty, Ty::Unit | Ty::Never) {
                return err("D014", v.span, "this gives no value to show");
            }
            return Ok(te(E::Prim("print", vec![v]), Ty::Unit, span));
        }
        if name == "panic" {
            if v.ty != Ty::Str {
                return self.mismatch(&v.ty, &Ty::Str, v.span);
            }
            return Ok(self.never(E::Prim("panic", vec![v]), span));
        }
        let v = self.unrange(v);
        let t = v.ty.clone();
        let s = v.span;
        let bad = |w: &str| err("D010", s, format!("`{n}` needs {w}, found `{t}`"));
        match name {
            "cast" => {
                let to = IK::parse(n).map_or(if n == "f32" { Ty::F32 } else { Ty::F64 }, Ty::Int);
                match &t {
                    Ty::Qty(d) => err_hint("D011", s, format!("this value has a unit: `{}`", d.name()), format!("say which unit you want: `x to {}`", d.name())),
                    Ty::Int(_) | Ty::F64 | Ty::F32 => {
                        if let (Some(Const::I(c)), Ty::Int(k)) = (fold(&v), &to) {
                            if c < k.min() || c > k.max() {
                                return err("D022", s, format!("{c} doesn't fit in `{}`", k.name()));
                            }
                        }
                        Ok(te(E::Cast(Box::new(v)), to, span))
                    }
                    Ty::Bool if matches!(to, Ty::Int(_)) => Ok(te(E::Cast(Box::new(v)), to, span)),
                    _ => bad("a number"),
                }
            }
            "sqrt" => match t {
                Ty::Qty(d) => match d.sqrt() {
                    Some(d) => Ok(te(E::Prim("sqrt", vec![v]), Ty::Qty(d), span)),
                    None => err("D011", s, format!("the square root of `{}` has no unit", d.name())),
                },
                Ty::F64 => Ok(te(E::Prim("sqrt", vec![v]), Ty::F64, span)),
                _ => bad("a `float`"),
            },
            "floor" | "ceil" | "round" => match t {
                Ty::F64 => Ok(te(E::Prim(name, vec![v]), Ty::F64, span)),
                _ => bad("a `float`"),
            },
            // the way back from a plain number to an angle
            "asin" | "acos" | "atan" => match t {
                Ty::F64 => Ok(te(E::Prim(name, vec![v]), angle, span)),
                _ => bad("a `float`"),
            },
            "exp" | "ln" => match t {
                Ty::F64 => Ok(te(E::Prim(name, vec![v]), Ty::F64, span)),
                _ => bad("a `float`"),
            },
            "sin" | "cos" | "tan" => {
                if t != angle {
                    return err_hint("D011", s, format!("`{n}` needs an angle, found `{t}`"), "give the number a unit: `45deg` or `x * 1rad`");
                }
                Ok(te(E::Prim(name, vec![v]), Ty::F64, span))
            }
            "abs" => {
                if !t.is_num() {
                    return bad("a number");
                }
                Ok(te(E::Prim("abs", vec![v]), t, span))
            }
            _ => {
                let w = self.check(&args[1].1, H::Ty(&t))?;
                let w = self.unrange(w);
                if w.ty != t {
                    return self.mismatch(&w.ty, &t, w.span);
                }
                if name == "atan2" {
                    if !t.is_float() {
                        return bad("`float` values");
                    }
                    return Ok(te(E::Prim("atan2", vec![v, w]), angle, span));
                }
                if !t.is_num() {
                    return bad("numbers");
                }
                Ok(te(E::Prim(name, vec![v, w]), t, span))
            }
        }
    }

    // ---- patterns ----

    /// Says whether a match borrows its value, and keeps that value still.
    fn scrutinee(&mut self, x: &TE) -> (bool, usize) {
        let mark = self.cx.frozen.len();
        let borrowed = is_place(x) && self.needs_drop(&x.ty);
        if let (true, Some((r, p))) = (borrowed, root(x)) {
            self.cx.frozen.push((r, p, "it is being matched"));
        }
        (borrowed, mark)
    }

    fn matching(&mut self, x: &Expr, arms: &[(Pat, Block)], h: H, span: Span) -> Res<TE> {
        self.cx.keep = self.cx.rule && matches!(x.kind, EK::Call(..));
        let x = self.check(x, H::None)?;
        if matches!(x.ty, Ty::Unit | Ty::Never | Ty::List(_) | Ty::Array(..)) || x.ty.is_float() {
            return err("D010", x.span, format!("`{}` can't be matched", x.ty));
        }
        let (borrowed, mark) = self.scrutinee(&x);
        let entry = self.cx.flow.clone();
        let mut end = Flow { dead: true, ..Flow::default() };
        let mut ty = Ty::Never;
        let mut out: Vec<(HP, HB)> = vec![];
        for (p, b) in arms {
            if !out.is_empty() {
                let rows: Vec<Vec<HP>> = out.iter().map(|a| vec![a.0.clone()]).collect();
                if self.missing(&rows, &[x.ty.clone()])?.is_none() {
                    return err("D035", p.span, "this case can never match, the ones above cover everything");
                }
            }
            self.cx.flow = entry.clone();
            let h2 = match h {
                H::None if ty != Ty::Never => H::Ty(&ty),
                _ => h,
            };
            let (p, b, t) = self.scoped(|s| {
                let p = s.pattern(p, &x.ty, borrowed)?;
                let (b, t) = s.block(b, h2)?;
                Ok((p, b, t))
            })?;
            if ty == Ty::Never {
                ty = t;
            }
            end = end.join(std::mem::take(&mut self.cx.flow));
            out.push((p, b));
        }
        self.cx.frozen.truncate(mark);
        let rows: Vec<Vec<HP>> = out.iter().map(|a| vec![a.0.clone()]).collect();
        if let Some(w) = self.missing(&rows, &[x.ty.clone()])? {
            return err_hint("D034", span_head(span, x.span), format!("this match doesn't handle `{}`", w[0]), "add a case for it, or `_ => ...`");
        }
        self.cx.flow = end;
        let owned = !borrowed && self.needs_drop(&x.ty);
        Ok(te(E::Match(Box::new(x), owned, out), ty, span))
    }

    fn pattern(&mut self, p: &Pat, t: &Ty, borrowed: bool) -> Res<HP> {
        let wrong = |w: &str| err("D010", p.span, format!("this pattern is {w}, but the value is `{t}`"));
        let base = self.base(t);
        Ok(match &p.kind {
            PK::Wild => HP::Wild,
            PK::Bind(n) => {
                if self.consts.contains_key(n) {
                    return err("D036", p.span, format!("`{n}` is a constant, so it can't be a new name here"));
                }
                let drop = self.needs_drop(t);
                let ptr = borrowed && drop && !self.by_value(t);
                self.saw_next(p.span);
                HP::Bind(self.add_var(n, t.clone(), false, ptr, !(borrowed && drop)))
            }
            PK::Int(n) => match base {
                Ty::Int(_) => HP::Int(*n, *n),
                _ => return wrong("a number"),
            },
            PK::Range(a, b) => match base {
                Ty::Int(_) => HP::Int(*a, *b),
                _ => return wrong("a number range"),
            },
            PK::Bool(b) => match t {
                Ty::Bool => HP::Bool(*b),
                _ => return wrong("a `bool`"),
            },
            PK::Str(s) => match t {
                Ty::Str => HP::Str(s.clone()),
                _ => return wrong("text"),
            },
            PK::Or(v) => {
                let n = self.cx.vars.len();
                let v = v.iter().map(|p| self.pattern(p, t, borrowed)).collect::<Res<Vec<_>>>()?;
                if self.cx.vars.len() != n {
                    return err("D036", p.span, "names can't be used in a pattern with `|`");
                }
                HP::Or(v)
            }
            PK::Variant(owner, n, subs) => {
                let vs = self.variants(t)?;
                if vs.is_empty() {
                    return wrong(&format!("the variant `{n}`"));
                }
                if let (Some(o), Ty::Named(tn, _)) = (owner, t) {
                    if **tn != **o {
                        return wrong(&format!("a variant of `{o}`"));
                    }
                }
                let Some(i) = vs.iter().position(|v| v.0 == *n) else {
                    let v: Vec<String> = vs.iter().map(|v| format!("`{}`", v.0)).collect();
                    return err_hint("D017", p.span, format!("`{t}` has no variant `{n}`"), format!("it has {}", v.join(", ")));
                };
                if vs[i].1.len() != subs.len() {
                    return err("D018", p.span, format!("`{n}` holds {} values, found {}", vs[i].1.len(), subs.len()));
                }
                let mut v = vec![];
                for (s, t) in subs.iter().zip(&vs[i].1) {
                    v.push(self.pattern(s, t, borrowed)?);
                }
                HP::Variant(i, v)
            }
        })
    }

    /// Finds a value that no row covers.
    fn missing(&mut self, rows: &[Vec<HP>], tys: &[Ty]) -> Res<Option<Vec<String>>> {
        let Some(t) = tys.first() else {
            return Ok(rows.is_empty().then(Vec::new));
        };
        let mut flat: Vec<Vec<HP>> = vec![];
        for r in rows {
            fn push(r: &[HP], out: &mut Vec<Vec<HP>>) {
                if let HP::Or(v) = &r[0] {
                    for p in v {
                        let mut n = vec![p.clone()];
                        n.extend_from_slice(&r[1..]);
                        push(&n, out);
                    }
                } else {
                    out.push(r.to_vec());
                }
            }
            push(r, &mut flat);
        }
        let rest = &tys[1..];
        let any = |p: &HP| matches!(p, HP::Wild | HP::Bind(_));
        let tails = |f: &dyn Fn(&HP) -> bool| -> Vec<Vec<HP>> { flat.iter().filter(|r| any(&r[0]) || f(&r[0])).map(|r| r[1..].to_vec()).collect() };
        if *t == Ty::Bool {
            for b in [true, false] {
                if let Some(mut w) = self.missing(&tails(&|p| matches!(p, HP::Bool(x) if *x == b)), rest)? {
                    w.insert(0, b.to_string());
                    return Ok(Some(w));
                }
            }
            return Ok(None);
        }
        let ints = match (t, self.base(t)) {
            (Ty::Range(n), Ty::Int(_)) => match (self.ranges[&**n].lo, self.ranges[&**n].hi) {
                (Const::I(a), Const::I(b)) => Some((a, b)),
                _ => None,
            },
            (_, Ty::Int(k)) => Some((k.min(), k.max())),
            _ => None,
        };
        if let Some((lo, hi)) = ints {
            let mut cuts = vec![lo];
            for r in &flat {
                if let HP::Int(a, b) = r[0] {
                    cuts.extend([a, b + 1]);
                }
            }
            cuts.sort();
            cuts.dedup();
            for c in cuts.into_iter().filter(|c| *c >= lo && *c <= hi) {
                if let Some(mut w) = self.missing(&tails(&|p| matches!(p, HP::Int(a, b) if *a <= c && c <= *b)), rest)? {
                    w.insert(0, c.to_string());
                    return Ok(Some(w));
                }
            }
            return Ok(None);
        }
        let vs = self.variants(t)?;
        if vs.is_empty() {
            let w = self.missing(&tails(&|_| false), rest)?;
            return Ok(w.map(|mut w| {
                w.insert(0, "_".into());
                w
            }));
        }
        for (i, (n, ps)) in vs.iter().enumerate() {
            let mut sub = vec![];
            for r in &flat {
                let mut row = match &r[0] {
                    HP::Variant(j, v) if *j == i => v.clone(),
                    p if any(p) => vec![HP::Wild; ps.len()],
                    _ => continue,
                };
                row.extend_from_slice(&r[1..]);
                sub.push(row);
            }
            let mut t2 = ps.clone();
            t2.extend_from_slice(rest);
            if let Some(w) = self.missing(&sub, &t2)? {
                let mut s = n.clone();
                if !ps.is_empty() {
                    s += &format!("({})", w[..ps.len()].join(", "));
                }
                let mut o = vec![s];
                o.extend_from_slice(&w[ps.len()..]);
                return Ok(Some(o));
            }
        }
        Ok(None)
    }
}

pub const PRIMS: &[&str] = &[
    "print", "panic", "now", "sleep", "sqrt", "abs", "min", "max", "sin", "cos", "tan", "atan2", "floor", "ceil", "round",
    "asin", "acos", "atan", "exp", "ln",
    "sent",
    "all_sent",
    "program_ends",
    "program_crashes",
];

fn stmt_span(s: &Stmt) -> Span {
    match s {
        Stmt::Let { span, .. }
        | Stmt::Assign { span, .. }
        | Stmt::While { span, .. }
        | Stmt::For { span, .. }
        | Stmt::Every { span, .. }
        | Stmt::Together { span, .. }
        | Stmt::Assert { span, .. } => *span,
        Stmt::Expr(e) => e.span,
    }
}

fn span_head(whole: Span, x: Span) -> Span {
    Span { file: whole.file, lo: whole.lo, hi: x.hi }
}

/// Does this type mention a parameter that isn't known yet?
fn open(t: &TyEx, generics: &[String], map: &Subst) -> bool {
    match t {
        TyEx::Name(n, a, _) => (generics.contains(n) && !map.contains_key(n)) || a.iter().any(|t| open(t, generics, map)),
        TyEx::List(t) | TyEx::Array(t, _, _) | TyEx::Opt(t) => open(t, generics, map),
        TyEx::Fallible(a, b) | TyEx::Map(a, b, _) => open(a, generics, map) || open(b, generics, map),
        TyEx::Fn(a, r) => a.iter().any(|t| open(t, generics, map)) || open(r, generics, map),
        _ => false,
    }
}

fn unify(t: &TyEx, a: &Ty, generics: &[String], map: &mut Subst) {
    match (t, a) {
        (TyEx::Name(n, _, _), _) if generics.contains(n) => {
            if *a != Ty::Never && !map.contains_key(n) {
                map.insert(n.clone(), a.clone());
            }
        }
        (TyEx::Name(n, x, _), Ty::Named(m, y)) if **m == *n.trim_start_matches('\'') => x.iter().zip(y.iter()).for_each(|(t, a)| unify(t, a, generics, map)),
        (TyEx::List(t), Ty::List(a)) => unify(t, a, generics, map),
        (TyEx::Array(t, _, _), Ty::Array(a, _)) => unify(t, a, generics, map),
        (TyEx::Map(k, v, _), Ty::Map(a, b)) => {
            unify(k, a, generics, map);
            unify(v, b, generics, map);
        }
        (TyEx::Fn(ts, r), Ty::Fn(xs, y)) => {
            ts.iter().zip(xs.iter()).for_each(|(t, a)| unify(t, a, generics, map));
            unify(r, y, generics, map);
        }
        (TyEx::Opt(t), a) => unify(t, a.as_option().unwrap_or(a), generics, map),
        (TyEx::Fallible(t, e), a) => {
            if let Some((x, y)) = a.as_result() {
                unify(t, x, generics, map);
                unify(e, y, generics, map);
            }
        }
        _ => {}
    }
}

pub fn close(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len() < 3 || b.len() < 3 || a.len().abs_diff(b.len()) > 2 {
        return false;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = std::mem::replace(&mut row[0], i);
        for j in 1..=b.len() {
            let c = (prev + (a[i - 1] != b[j - 1]) as usize).min(row[j] + 1).min(row[j - 1] + 1);
            prev = std::mem::replace(&mut row[j], c);
        }
    }
    row[b.len()] <= 1 + (b.len() > 5) as usize
}

/// `1 value`, `2 values`.
fn values(n: usize) -> String {
    format!("{n} value{}", if n == 1 { "" } else { "s" })
}
