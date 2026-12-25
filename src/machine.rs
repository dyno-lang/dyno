//! Machines: small state models whose `never` rules are checked by visiting
//! every state they can reach.
//!
//! The states are found by running the checked functions of the machine, the
//! same trees the C code is written from, so the names, the types and the
//! order of things are read once and not twice. What can't be worked out
//! exactly here doesn't build.

use crate::ast::*;
use crate::check::{Checker, Const};
use crate::diag::*;
use crate::hir::{walk, FnInst, Node, Ty, E, HB, HP, HS, TE};
use std::collections::{HashMap, HashSet};

const LIMIT: usize = 1_000_000;

fn ex(kind: EK, span: Span) -> Expr {
    Expr { kind, span }
}

/// A machine is a struct with one function per action. Each action returns
/// whether its guard let it run.
pub fn lower(m: &Machine) -> (Struct, Vec<Func>) {
    let span = m.span;
    let me = TyEx::Name(m.name.clone(), vec![], span);
    let boolean = TyEx::Name("bool".into(), vec![], span);
    let s = Struct {
        name: m.name.clone(),
        generics: vec![],
        fields: m.fields.iter().map(|(n, t, _, s)| (n.clone(), t.clone(), *s)).collect(),
        span,
        machine: true,
        columns: false,
    };
    let mk = |name: String, params, ret, stmts, span| Func {
        name,
        generics: vec![],
        params,
        ret,
        body: Block { stmts, span },
        span,
        ext: false,
        role: Role::Plain,
        machine: Some(m.name.clone()),
    };
    let me_param = |mode| Param { name: "self".into(), mode, ty: me.clone(), span };
    let start = m.fields.iter().map(|(n, _, e, s)| (n.clone(), e.clone(), *s)).collect();
    let mut out = vec![mk(m.name.clone(), vec![], me.clone(), vec![Stmt::Expr(ex(EK::New(me.clone(), start), span))], span)];
    for a in &m.actions {
        let mut params = vec![me_param(Mode::Mut)];
        params.extend(a.params.iter().cloned());
        let mut stmts = vec![];
        if let Some(g) = &a.guard {
            let no = ex(EK::Return(Some(Box::new(ex(EK::Bool(false), a.span)))), a.span);
            let g = ex(EK::Un("!", Box::new(g.clone())), g.span);
            let b = Block { stmts: vec![Stmt::Expr(no)], span: a.span };
            stmts.push(Stmt::Expr(ex(EK::If(Box::new(g), b, None), a.span)));
        }
        stmts.push(Stmt::Expr(ex(EK::Block(a.body.clone()), a.span)));
        stmts.push(Stmt::Expr(ex(EK::Bool(true), a.span)));
        out.push(mk(format!("{}.{}", m.name, a.name), params, boolean.clone(), stmts, a.span));
    }
    // no program can write this name, so no action can have it
    for (i, (e, _)) in m.nevers.iter().enumerate() {
        out.push(mk(format!("{}.never'{i}", m.name), vec![me_param(Mode::Borrow)], boolean.clone(), vec![Stmt::Expr(e.clone())], e.span));
    }
    (s, out)
}

enum Domain {
    Bool,
    Enum(Vec<String>),
    Int(i128, i128),
}

impl Domain {
    fn values(&self) -> Vec<i128> {
        match self {
            Domain::Bool => vec![0, 1],
            Domain::Enum(v) => (0..v.len() as i128).collect(),
            Domain::Int(a, b) => (*a..=*b).collect(),
        }
    }
    fn show(&self, v: i128) -> String {
        match self {
            Domain::Bool => (v != 0).to_string(),
            Domain::Enum(n) => n[v as usize].clone(),
            Domain::Int(..) => v.to_string(),
        }
    }
}

enum Stop {
    /// The model does something that breaks at run time.
    Broken(Span, String),
    Error(Box<Diag>),
    /// A `return`, on its way out of the function.
    Return(i128),
}

type Ev<T> = Result<T, Stop>;

struct Run<'a> {
    ck: &'a Checker,
    m: &'a Machine,
    domains: &'a [Domain],
    state: Vec<i128>,
    f: &'a FnInst,
    /// the variable that is `self` in `f`
    me: Option<usize>,
    locals: Vec<Option<i128>>,
}

impl Checker {
    fn domain(&mut self, t: &TyEx, span: Span) -> Res<Domain> {
        let t = self.ty(t, &HashMap::new())?;
        if self.plain_enum(&t) {
            return Ok(Domain::Enum(self.variants(&t)?.into_iter().map(|v| v.0).collect()));
        }
        if let Ty::Range(n) = &t {
            if let (Const::I(a), Const::I(b)) = (self.ranges[&**n].lo, self.ranges[&**n].hi) {
                if b - a < LIMIT as i128 {
                    return Ok(Domain::Int(a, b));
                }
            }
        }
        if t == Ty::Bool {
            return Ok(Domain::Bool);
        }
        err_hint(
            "D037",
            span,
            format!("`{t}` has too many values to check every state"),
            "a machine holds `bool`, enums without payloads, and whole number ranges such as `type Level = 0..=5`",
        )
    }

    pub fn explore(&mut self, m: &Machine) -> Res<()> {
        let mut domains = vec![];
        for (n, t, _, s) in &m.fields {
            // in a starting value the name would mean the constant, in an action the field
            if self.consts.contains_key(n) {
                return err_hint("D071", *s, format!("`{n}` is a field of `{}` and also a constant", m.name), "give one of the two another name");
            }
            domains.push(self.domain(t, *s)?);
        }
        let mut inputs: Vec<(usize, Vec<i128>, String)> = vec![];
        for (i, a) in m.actions.iter().enumerate() {
            let mut sets: Vec<(Vec<i128>, Vec<String>)> = vec![(vec![], vec![])];
            for p in &a.params {
                let d = self.domain(&p.ty, p.span)?;
                sets = sets
                    .iter()
                    .flat_map(|(v, n)| {
                        d.values().into_iter().map(|x| ([v.clone(), vec![x]].concat(), [n.clone(), vec![d.show(x)]].concat()))
                    })
                    .collect();
                if sets.len() > 10_000 {
                    return err("D037", p.span, "this action has too many different inputs to check");
                }
            }
            for (v, n) in sets {
                let label = if n.is_empty() { a.name.clone() } else { format!("{}({})", a.name, n.join(", ")) };
                inputs.push((i, v, label));
            }
        }
        let ck = &*self;
        let find = |name: String| ck.insts.iter().find(|f| f.name == name).ok_or_else(|| diag("D038", m.span, format!("`{}` can't be checked", m.name)));
        let begin = find(m.name.clone())?;
        let actions = m.actions.iter().map(|a| find(format!("{}.{}", m.name, a.name))).collect::<Res<Vec<&FnInst>>>()?;
        let nevers = (0..m.nevers.len()).map(|i| find(format!("{}.never'{i}", m.name))).collect::<Res<Vec<&FnInst>>>()?;
        for f in actions.iter().chain(&nevers) {
            only_reads(f)?;
        }
        // `false` from an action means that its `when` didn't hold and nothing happened
        for f in &actions {
            let mut found = None;
            if let Some(HS::Expr(TE { kind: E::Block(b), .. })) = f.body.stmts.last() {
                walk(b, &mut |n| {
                    if let Node::Expr(TE { kind: E::Return(_), span, .. }) = n {
                        found = found.or(Some(*span));
                    }
                    true
                });
            }
            if let Some(span) = found {
                return err_hint("D038", span, "an action can't `return`", "it answers `false` when its `when` doesn't hold, and `true` when it ran");
            }
        }
        let mut run = Run { ck, m, domains: &domains, state: vec![0; m.fields.len()], f: begin, me: None, locals: vec![] };
        let start = run.start(begin)?;
        let mut seen: HashMap<Vec<i128>, usize> = HashMap::from([(start.clone(), 0)]);
        // state, the state before it, and the action that led here
        let mut all: Vec<(Vec<i128>, usize, usize)> = vec![(start, 0, usize::MAX)];
        let mut next = 0;
        while next < all.len() {
            for (f, (e, text)) in nevers.iter().zip(&m.nevers) {
                run.state = all[next].0.clone();
                match run.call(f, &[]) {
                    Ok(0) => {}
                    Ok(_) => {
                        let mut d = diag("D030", e.span, format!("`never {text}` can happen in `{}`", m.name));
                        d.notes.push(run.trace(&all, next, &inputs, None));
                        return Err(d);
                    }
                    Err(Stop::Error(d)) => return Err(d),
                    Err(Stop::Broken(s, w)) => {
                        let mut d = diag("D030", s, w);
                        d.notes.push(run.trace(&all, next, &inputs, None));
                        return Err(d);
                    }
                    Err(Stop::Return(_)) => unreachable!(),
                }
            }
            for (k, (i, args, label)) in inputs.iter().enumerate() {
                run.state = all[next].0.clone();
                match run.call(actions[*i], args) {
                    // whatever it answered, this is where the machine is now
                    Ok(_) => {
                        if !seen.contains_key(&run.state) {
                            seen.insert(run.state.clone(), all.len());
                            all.push((run.state.clone(), next, k));
                        }
                    }
                    Err(Stop::Error(d)) => return Err(d),
                    Err(Stop::Broken(s, w)) => {
                        let mut d = diag("D030", s, w);
                        d.notes.push(run.trace(&all, next, &inputs, Some(label)));
                        return Err(d);
                    }
                    Err(Stop::Return(_)) => unreachable!(),
                }
            }
            if all.len() > LIMIT {
                return err("D037", m.span, format!("`{}` has more than {LIMIT} states, too many to check", m.name));
            }
            next += 1;
        }
        Ok(())
    }
}

/// A `when`, a `never` and every other value only read. If one of them could
/// change a field on the way, what an action did would depend on the order in
/// which its parts are worked out.
fn only_reads(f: &FnInst) -> Res<()> {
    // whatever `e` changes, it has made itself
    fn value(f: &FnInst, e: &TE) -> Res<()> {
        let mut made = HashSet::new();
        let mut changed = vec![];
        visit_all(e, &mut |n| {
            match n {
                Node::Stmt(HS::Let(v, _)) => {
                    made.insert(*v);
                }
                Node::Stmt(HS::Assign(p, ..)) => changed.push(p.clone()),
                _ => {}
            }
            true
        });
        for p in changed {
            let mut root = &p;
            while let E::Field(b, _) | E::Index(b, _) = &root.kind {
                root = b;
            }
            let name = match (&p.kind, &root.kind) {
                (_, E::Var(v)) if made.contains(v) => continue,
                (E::Field(_, n), _) => n.clone(),
                (_, E::Var(v)) => f.vars[*v].name.clone(),
                _ => "this".into(),
            };
            return err_hint("D070", p.span, format!("`{name}` can't change while a value is worked out"), "a `when`, a `never` and the right side of `=` only read. Change it in a line of its own in the action");
        }
        inside(f, e)
    }
    // the lines of a block run one after the other
    fn lines(f: &FnInst, b: &HB) -> Res<()> {
        for s in &b.stmts {
            line(f, s)?;
        }
        b.tail.as_ref().map_or(Ok(()), |e| inside(f, e))
    }
    fn line(f: &FnInst, s: &HS) -> Res<()> {
        match s {
            HS::Let(_, e) | HS::Assert(e) => value(f, e),
            HS::Assign(p, _, e) => {
                value(f, p)?;
                value(f, e)
            }
            HS::Expr(e) => inside(f, e),
            // these don't get past the checker of the states
            HS::While(..) | HS::ForRange(..) | HS::ForItems(..) | HS::ForPairs(..) | HS::Every(..) => Ok(()),
        }
    }
    // the values that `e` is put together from
    fn inside(f: &FnInst, e: &TE) -> Res<()> {
        match &e.kind {
            E::Block(b) => lines(f, b),
            E::If(c, a, b) => {
                value(f, c)?;
                lines(f, a)?;
                lines(f, b)
            }
            E::Match(x, _, arms) => {
                value(f, x)?;
                arms.iter().try_for_each(|a| lines(f, &a.1))
            }
            _ => {
                let (mut top, mut out) = (true, Ok(()));
                visit_all(e, &mut |n| {
                    if std::mem::take(&mut top) {
                        return true;
                    }
                    if out.is_ok() {
                        out = match n {
                            Node::Expr(part) => value(f, part),
                            Node::Stmt(s) => line(f, s),
                        };
                    }
                    false
                });
                out
            }
        }
    }
    for s in &f.body.stmts {
        line(f, s)?;
    }
    // what a function gives back is a value
    f.body.tail.as_ref().map_or(Ok(()), |e| value(f, e))
}

fn visit_all(e: &TE, f: &mut dyn FnMut(Node) -> bool) {
    walk(&HB { stmts: vec![], tail: Some(Box::new(e.clone())) }, f)
}

impl<'a> Run<'a> {
    fn trace(&self, all: &[(Vec<i128>, usize, usize)], end: usize, inputs: &[(usize, Vec<i128>, String)], last: Option<&str>) -> String {
        let mut path = vec![end];
        while *path.last().unwrap() != 0 {
            path.push(all[*path.last().unwrap()].1);
        }
        path.reverse();
        let show = |i: usize, v: i128| format!("{} = {}", self.m.fields[i].0, self.domains[i].show(v));
        let first: Vec<String> = all[0].0.iter().enumerate().map(|(i, v)| show(i, *v)).collect();
        let mut out = format!("shortest way there:\n  start: {}", first.join(", "));
        for (n, w) in path.windows(2).enumerate() {
            let (a, b) = (&all[w[0]].0, &all[w[1]].0);
            let diff: Vec<String> = (0..a.len()).filter(|&i| a[i] != b[i]).map(|i| show(i, b[i])).collect();
            out += &format!("\n  {}. {} -> {}", n + 1, inputs[all[w[1]].2].2, diff.join(", "));
        }
        if let Some(l) = last {
            out += &format!("\n  {}. {l}", path.len());
        }
        out
    }

    fn unsupported<T>(&self, span: Span) -> Ev<T> {
        Err(Stop::Error(
            err_hint::<()>("D038", span, "this can't be used inside a machine", "actions can use fields, numbers, `if`, `match` and `let`").unwrap_err(),
        ))
    }

    /// The starting values. No field is in sight here, only constants.
    fn start(&mut self, f: &'a FnInst) -> Res<Vec<i128>> {
        self.enter(f, &[]);
        let given = match f.body.tail.as_ref().map(|e| &e.kind) {
            Some(E::New(given)) if f.body.stmts.is_empty() => given,
            _ => return err("D038", self.m.span, "this can't be used inside a machine"),
        };
        let mut out = vec![0; self.m.fields.len()];
        for (i, (name, _, _, span)) in self.m.fields.iter().enumerate() {
            let Some((_, e)) = given.iter().find(|g| g.0 == *name) else { return err("D038", *span, "this can't be used inside a machine") };
            out[i] = match self.set(e, name, *span) {
                Ok(v) => v,
                Err(Stop::Error(d)) => return Err(d),
                Err(Stop::Broken(_, w)) => return Err(diag("D030", *span, w)),
                Err(Stop::Return(_)) => return err("D038", *span, "this can't be used inside a machine"),
            };
        }
        Ok(out)
    }

    fn enter(&mut self, f: &'a FnInst, args: &[i128]) {
        self.f = f;
        self.me = f.params.first().map(|p| p.0).filter(|v| f.vars[*v].name == "self");
        self.locals.clear();
        self.locals.resize(f.vars.len(), None);
        for ((v, _), a) in f.params.iter().skip(usize::from(self.me.is_some())).zip(args) {
            self.locals[*v] = Some(*a);
        }
    }

    /// Runs an action or a `never` on the state as it is, and gives its answer.
    fn call(&mut self, f: &'a FnInst, args: &[i128]) -> Ev<i128> {
        self.enter(f, args);
        match self.block(&f.body) {
            Err(Stop::Return(v)) => Ok(v),
            r => r,
        }
    }

    fn block(&mut self, b: &'a HB) -> Ev<i128> {
        for s in &b.stmts {
            self.stmt(s)?;
        }
        match &b.tail {
            Some(e) => self.eval(e),
            None => Ok(0),
        }
    }

    /// A field or an input of the action that is running.
    fn taken(&self, name: &str) -> bool {
        self.m.fields.iter().any(|f| f.0 == name) || self.f.params.iter().any(|p| self.f.vars[p.0].name == name)
    }

    fn stmt(&mut self, s: &'a HS) -> Ev<()> {
        match s {
            HS::Let(v, e) => {
                // a second meaning for a name would confuse whoever reads the action
                let name = &self.f.vars[*v].name;
                if self.taken(name) {
                    return self.unsupported(e.span);
                }
                self.locals[*v] = Some(self.set(e, name, e.span)?);
            }
            HS::Assign(p, op, e) => {
                let span = p.span.to(e.span);
                let name = match &p.kind {
                    E::Var(v) => &self.f.vars[*v].name,
                    E::Field(_, n) => n,
                    _ => return self.unsupported(p.span),
                };
                let old = if op.is_some() { self.eval(p)? } else { 0 };
                let mut v = self.set(e, name, span)?;
                if let Some(op) = op {
                    v = self.op(op, old, v, &p.ty, span)?;
                }
                match &p.kind {
                    E::Var(i) if self.locals[*i].is_some() => self.locals[*i] = Some(v),
                    E::Field(b, n) if matches!(b.kind, E::Var(i) if Some(i) == self.me) => {
                        let Some(i) = self.m.fields.iter().position(|f| f.0 == *n) else { return self.unsupported(p.span) };
                        if let Domain::Int(a, b) = self.domains[i] {
                            if v < a || v > b {
                                return Err(Stop::Broken(span, format!("`{n}` can become {v}, but its range is {a}..={b}")));
                            }
                        }
                        self.state[i] = v;
                    }
                    _ => return self.unsupported(p.span),
                }
            }
            HS::Expr(e) => {
                self.eval(e)?;
            }
            HS::Assert(e) => {
                if self.eval(e)? == 0 {
                    return Err(Stop::Broken(e.span, "this assertion can fail".into()));
                }
            }
            HS::While(e, _) | HS::Every(e, _) | HS::ForRange(_, e, ..) | HS::ForItems(_, e, ..) | HS::ForPairs(_, _, e, _) => return self.unsupported(e.span),
        }
        Ok(())
    }

    /// A value on its way into something with a name. When it has to be in a
    /// range for that, the name is in what is said.
    fn set(&mut self, e: &'a TE, name: &str, span: Span) -> Ev<i128> {
        if let (E::Prim("in_range", x), Ty::Range(t)) = (&e.kind, &e.ty) {
            let v = self.eval(&x[0])?;
            let (a, b) = self.range(t, e.span)?;
            if v < a || v > b {
                return Err(Stop::Broken(span, format!("`{name}` can become {v}, but its range is {a}..={b}")));
            }
            return Ok(v);
        }
        self.eval(e)
    }

    fn range(&self, name: &str, span: Span) -> Ev<(i128, i128)> {
        match self.ck.ranges.get(name).map(|r| (&r.base, r.lo, r.hi)) {
            Some((Ty::Int(_), Const::I(a), Const::I(b))) => Ok((a, b)),
            _ => self.unsupported(span),
        }
    }

    fn op(&self, op: &str, a: i128, b: i128, t: &Ty, span: Span) -> Ev<i128> {
        let r = match op {
            "+" => a.checked_add(b),
            "-" => a.checked_sub(b),
            "*" => a.checked_mul(b),
            "/" if b != 0 => a.checked_div(b),
            "%" if b != 0 => a.checked_rem(b),
            "/" | "%" => None,
            "==" => Some((a == b) as i128),
            "!=" => Some((a != b) as i128),
            "<" => Some((a < b) as i128),
            ">" => Some((a > b) as i128),
            "<=" => Some((a <= b) as i128),
            ">=" => Some((a >= b) as i128),
            "&" => Some(a & b),
            "|" => Some(a | b),
            "^" => Some(a ^ b),
            _ => return self.unsupported(span),
        };
        let Some(r) = r else { return Err(Stop::Broken(span, format!("`{a} {op} {b}` has no result"))) };
        // the program works with the type it has, and a sum that leaves it stops or wraps around
        if let (Ty::Int(k), "+" | "-" | "*" | "/" | "%") = (t, op) {
            if r < k.min() || r > k.max() {
                return Err(Stop::Broken(span, format!("`{a} {op} {b}` is {r}, which doesn't fit `{}`", k.name())));
            }
        }
        Ok(r)
    }

    /// Only what is a whole number in the C code, with a type that says which
    /// numbers, can be followed here.
    fn fits(&self, v: i128, e: &TE) -> Ev<i128> {
        match &e.ty {
            Ty::Bool | Ty::Unit | Ty::Never => {}
            Ty::Int(k) => {
                if v < k.min() || v > k.max() {
                    return Err(Stop::Broken(e.span, format!("{v} doesn't fit `{}`", k.name())));
                }
            }
            Ty::Range(n) => {
                let (a, b) = self.range(n, e.span)?;
                if v < a || v > b {
                    return Err(Stop::Broken(e.span, format!("this can become {v}, but the range of `{n}` is {a}..={b}")));
                }
            }
            Ty::Named(n, _) if self.ck.enums.get(&**n).map_or(false, |d| d.variants.iter().all(|v| v.1.is_empty())) => {}
            _ => return self.unsupported(e.span),
        }
        Ok(v)
    }

    fn eval(&mut self, e: &'a TE) -> Ev<i128> {
        let v = match &e.kind {
            E::Unit => 0,
            E::Int(n) => *n,
            E::Bool(b) => *b as i128,
            E::Var(i) | E::Move(i) => match self.locals[*i] {
                Some(v) => v,
                None => return self.unsupported(e.span),
            },
            E::Field(b, n) => {
                let at = self.m.fields.iter().position(|f| f.0 == *n);
                match (&b.kind, at) {
                    (E::Var(v), Some(i)) if Some(*v) == self.me => self.state[i],
                    _ => return self.unsupported(e.span),
                }
            }
            E::Retag(x) | E::Cast(x) | E::Copy(x) => self.eval(x)?,
            E::Neg(x) => {
                let v = self.eval(x)?;
                self.op("-", 0, v, &e.ty, e.span)?
            }
            E::Not(x) if e.ty == Ty::Bool => (self.eval(x)? == 0) as i128,
            E::Bin("&&", a, b) => (self.eval(a)? != 0 && self.eval(b)? != 0) as i128,
            E::Bin("||", a, b) => (self.eval(a)? != 0 || self.eval(b)? != 0) as i128,
            E::Bin(op, a, b) => {
                let (x, y) = (self.eval(a)?, self.eval(b)?);
                self.op(op, x, y, &e.ty, e.span)?
            }
            E::Prim(p, args) => match (*p, &args[..]) {
                ("min", [a, b]) => self.eval(a)?.min(self.eval(b)?),
                ("max", [a, b]) => self.eval(a)?.max(self.eval(b)?),
                ("abs", [a]) => self.eval(a)?.abs(),
                ("clamp", [a]) => {
                    let Ty::Range(t) = &e.ty else { return self.unsupported(e.span) };
                    let (lo, hi) = self.range(t, e.span)?;
                    self.eval(a)?.clamp(lo, hi)
                }
                ("in_range", [a]) => self.eval(a)?,
                _ => return self.unsupported(e.span),
            },
            E::Variant(i, payload) if payload.is_empty() => *i as i128,
            E::If(c, a, b) => {
                if self.eval(c)? != 0 {
                    self.block(a)?
                } else {
                    self.block(b)?
                }
            }
            E::Match(x, _, arms) => {
                let v = self.eval(x)?;
                let mut out = None;
                for (p, b) in arms {
                    if self.pat(p, v, x.span)? {
                        out = Some(self.block(b)?);
                        break;
                    }
                }
                match out {
                    Some(v) => v,
                    None => return self.unsupported(e.span),
                }
            }
            E::Block(b) => self.block(b)?,
            E::Return(x) => {
                let v = self.eval(x)?;
                return Err(Stop::Return(v));
            }
            _ => return self.unsupported(e.span),
        };
        self.fits(v, e)
    }

    fn pat(&mut self, p: &HP, v: i128, span: Span) -> Ev<bool> {
        Ok(match p {
            HP::Wild => true,
            HP::Bind(i) => {
                if self.taken(&self.f.vars[*i].name) {
                    return self.unsupported(span);
                }
                self.locals[*i] = Some(v);
                true
            }
            HP::Int(a, b) => *a <= v && v <= *b,
            HP::Bool(b) => *b as i128 == v,
            HP::Variant(i, inner) if inner.is_empty() => *i as i128 == v,
            HP::Or(ps) => {
                for p in ps {
                    if self.pat(p, v, span)? {
                        return Ok(true);
                    }
                }
                false
            }
            HP::Variant(..) | HP::Str(_) => return self.unsupported(span),
        })
    }
}
