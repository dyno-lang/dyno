//! Machines: small state models whose `never` rules are checked by visiting
//! every state they can reach.

use crate::ast::*;
use crate::check::{Checker, Const};
use crate::diag::*;
use crate::hir::{Ty, E};
use std::collections::HashMap;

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
    for (i, (e, _)) in m.nevers.iter().enumerate() {
        out.push(mk(format!("{}.never{i}", m.name), vec![me_param(Mode::Borrow)], boolean.clone(), vec![Stmt::Expr(e.clone())], e.span));
    }
    (s, out)
}

enum Domain {
    Bool,
    Enum(Vec<String>),
    Int(i128, i128),
}

impl Domain {
    fn values(&self) -> Vec<i64> {
        match self {
            Domain::Bool => vec![0, 1],
            Domain::Enum(v) => (0..v.len() as i64).collect(),
            Domain::Int(a, b) => (*a as i64..=*b as i64).collect(),
        }
    }
    fn show(&self, v: i64) -> String {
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
}

type Ev<T> = Result<T, Stop>;

struct Run<'a> {
    ck: &'a Checker,
    m: &'a Machine,
    domains: &'a [Domain],
    state: Vec<i64>,
    locals: Vec<(String, i64)>,
    action: Option<usize>,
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
        for (_, t, _, s) in &m.fields {
            domains.push(self.domain(t, *s)?);
        }
        let mut inputs: Vec<(usize, Vec<i64>, String)> = vec![];
        for (i, a) in m.actions.iter().enumerate() {
            let mut sets: Vec<(Vec<i64>, Vec<String>)> = vec![(vec![], vec![])];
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
        let mut run = Run { ck, m, domains: &domains, state: vec![0; m.fields.len()], locals: vec![], action: None };
        let mut start = vec![];
        for (_, _, e, s) in &m.fields {
            start.push(run.eval(e).map_err(|s2| run.plain(s2, *s))?);
        }
        let mut seen: HashMap<Vec<i64>, usize> = HashMap::from([(start.clone(), 0)]);
        // state, the state before it, and the action that led here
        let mut all: Vec<(Vec<i64>, usize, usize)> = vec![(start, 0, usize::MAX)];
        let mut next = 0;
        while next < all.len() {
            run.state = all[next].0.clone();
            for (e, text) in &m.nevers {
                run.locals.clear();
                run.action = None;
                match run.eval(e) {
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
                }
            }
            for (k, (i, args, label)) in inputs.iter().enumerate() {
                run.state = all[next].0.clone();
                let a = &m.actions[*i];
                run.action = Some(*i);
                run.locals = a.params.iter().map(|p| p.name.clone()).zip(args.iter().copied()).collect();
                let r = (|| {
                    if let Some(g) = &a.guard {
                        if run.eval(g)? == 0 {
                            return Ok(false);
                        }
                    }
                    run.block(&a.body)?;
                    Ok(true)
                })();
                match r {
                    Ok(false) => {}
                    Ok(true) => {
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

impl Run<'_> {
    fn plain(&self, s: Stop, span: Span) -> Box<Diag> {
        match s {
            Stop::Error(d) => d,
            Stop::Broken(_, w) => diag("D030", span, w),
        }
    }

    fn trace(&self, all: &[(Vec<i64>, usize, usize)], end: usize, inputs: &[(usize, Vec<i64>, String)], last: Option<&str>) -> String {
        let mut path = vec![end];
        while *path.last().unwrap() != 0 {
            path.push(all[*path.last().unwrap()].1);
        }
        path.reverse();
        let show = |i: usize, v: i64| format!("{} = {}", self.m.fields[i].0, self.domains[i].show(v));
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

    fn block(&mut self, b: &Block) -> Ev<i64> {
        let n = self.locals.len();
        let mut last = 0;
        for s in &b.stmts {
            last = 0;
            match s {
                Stmt::Let { name, value, ty, mutable, span } => {
                    // a second meaning for a name would confuse the lookups below
                    if self.declared(name).is_some() {
                        return self.unsupported(*span);
                    }
                    let v = self.eval(value)?;
                    if let Some(TyEx::Name(t, _, _)) = ty {
                        if let Some(r) = self.ck.ranges.get(t) {
                            let (Const::I(a), Const::I(b), false) = (r.lo, r.hi, *mutable) else { return self.unsupported(*span) };
                            if (v as i128) < a || (v as i128) > b {
                                return Err(Stop::Broken(*span, format!("`{name}` can become {v}, but its range is {a}..={b}")));
                            }
                        }
                    }
                    self.locals.push((name.clone(), v));
                }
                Stmt::Assign { place, op, value, span } => {
                    let v = self.eval(value)?;
                    let v = match op {
                        Some(op) => {
                            let old = self.eval(place)?;
                            self.op(op, old, v, *span)?
                        }
                        None => v,
                    };
                    let EK::Ident(n) = &place.kind else { return self.unsupported(place.span) };
                    if let Some(l) = self.locals.iter_mut().rev().find(|l| l.0 == *n) {
                        l.1 = v;
                    } else if let Some(i) = self.m.fields.iter().position(|f| f.0 == *n) {
                        if let Domain::Int(a, b) = self.domains[i] {
                            if (v as i128) < a || (v as i128) > b {
                                return Err(Stop::Broken(*span, format!("`{n}` can become {v}, but its range is {a}..={b}")));
                            }
                        }
                        self.state[i] = v;
                    } else {
                        return self.unsupported(place.span);
                    }
                }
                Stmt::Expr(e) => last = self.eval(e)?,
                Stmt::Assert { cond, span } => {
                    if self.eval(cond)? == 0 {
                        return Err(Stop::Broken(*span, "this assertion can fail".into()));
                    }
                }
                Stmt::While { span, .. } | Stmt::For { span, .. } | Stmt::Every { span, .. } | Stmt::Together { span, .. } => {
                    return self.unsupported(*span)
                }
            }
        }
        self.locals.truncate(n);
        Ok(last)
    }

    fn op(&self, op: &str, a: i64, b: i64, span: Span) -> Ev<i64> {
        let r = match op {
            "+" => a.checked_add(b),
            "-" => a.checked_sub(b),
            "*" => a.checked_mul(b),
            "/" => a.checked_div(b),
            "%" => a.checked_rem(b),
            "==" => Some((a == b) as i64),
            "!=" => Some((a != b) as i64),
            "<" => Some((a < b) as i64),
            ">" => Some((a > b) as i64),
            "<=" => Some((a <= b) as i64),
            ">=" => Some((a >= b) as i64),
            "&" => Some(a & b),
            "|" => Some(a | b),
            "^" => Some(a ^ b),
            _ => return self.unsupported(span),
        };
        r.ok_or_else(|| Stop::Broken(span, format!("`{a} {op} {b}` has no result")))
    }

    fn eval(&mut self, e: &Expr) -> Ev<i64> {
        Ok(match &e.kind {
            EK::Int(n) => match i64::try_from(*n) {
                Ok(n) => n,
                Err(_) => return self.unsupported(e.span),
            },
            EK::Bool(b) => *b as i64,
            EK::Ident(n) => {
                if let Some(l) = self.locals.iter().rev().find(|l| l.0 == *n) {
                    return Ok(l.1);
                }
                if let Some(i) = self.m.fields.iter().position(|f| f.0 == *n) {
                    return Ok(self.state[i]);
                }
                match self.ck.consts.get(n).map(|c| &c.kind) {
                    Some(E::Int(n)) => *n as i64,
                    Some(E::Bool(b)) => *b as i64,
                    _ => return self.unsupported(e.span),
                }
            }
            EK::Field(b, n) => {
                let EK::Ident(t) = &b.kind else { return self.unsupported(e.span) };
                match self.ck.enums.get(t).and_then(|d| d.variants.iter().position(|v| v.0 == *n)) {
                    Some(i) => i as i64,
                    None => return self.unsupported(e.span),
                }
            }
            EK::Un(op, x) => {
                let v = self.eval(x)?;
                if *op == "!" { (v == 0) as i64 } else { -v }
            }
            EK::Bin("&&", a, b) => (self.eval(a)? != 0 && self.eval(b)? != 0) as i64,
            EK::Bin("||", a, b) => (self.eval(a)? != 0 || self.eval(b)? != 0) as i64,
            EK::Bin(op, a, b) => {
                let (x, y) = (self.eval(a)?, self.eval(b)?);
                self.op(op, x, y, e.span)?
            }
            EK::If(c, a, b) => {
                if self.eval(c)? != 0 {
                    self.block(a)?
                } else if let Some(b) = b {
                    self.block(b)?
                } else {
                    0
                }
            }
            EK::Block(b) => self.block(b)?,
            EK::Match(x, arms) => {
                let v = self.eval(x)?;
                let vars = self.variants_of(x);
                for (p, b) in arms {
                    let n = self.locals.len();
                    if self.pat(p, v, &vars)? {
                        let r = self.block(b)?;
                        self.locals.truncate(n);
                        return Ok(r);
                    }
                }
                0
            }
            EK::Call(f, args) => {
                let EK::Ident(n) = &f.kind else { return self.range_call(f, args, e.span) };
                let v = args.iter().map(|a| self.eval(&a.1)).collect::<Ev<Vec<_>>>()?;
                match (n.as_str(), v.as_slice()) {
                    ("min", [a, b]) => *a.min(b),
                    ("max", [a, b]) => *a.max(b),
                    ("abs", [a]) => a.abs(),
                    ("int", [a]) => *a,
                    _ => return self.unsupported(e.span),
                }
            }
            _ => return self.unsupported(e.span),
        })
    }

    fn range_call(&mut self, f: &Expr, args: &[(bool, Expr)], span: Span) -> Ev<i64> {
        if let (EK::Field(b, n), [(_, x)]) = (&f.kind, args) {
            if let (EK::Ident(t), "clamp") = (&b.kind, n.as_str()) {
                if let Some((Const::I(a), Const::I(b))) = self.ck.ranges.get(t).map(|r| (r.lo, r.hi)) {
                    return Ok((self.eval(x)? as i128).clamp(a, b) as i64);
                }
            }
        }
        self.unsupported(span)
    }

    /// The type a field or input was declared with.
    fn declared(&self, name: &str) -> Option<&TyEx> {
        let inputs = self.action.map_or(&[][..], |i| &self.m.actions[i].params);
        let input = inputs.iter().find(|p| p.name == name).map(|p| &p.ty);
        input.or_else(|| self.m.fields.iter().find(|f| f.0 == name).map(|f| &f.1))
    }

    fn variants_of(&self, x: &Expr) -> Option<Vec<String>> {
        let EK::Ident(n) = &x.kind else { return None };
        let TyEx::Name(t, _, _) = self.declared(n)? else { return None };
        Some(self.ck.enums.get(t)?.variants.iter().map(|v| v.0.clone()).collect())
    }

    fn pat(&mut self, p: &Pat, v: i64, vars: &Option<Vec<String>>) -> Ev<bool> {
        Ok(match &p.kind {
            PK::Wild => true,
            PK::Bind(n) => {
                if self.declared(n).is_some() {
                    return self.unsupported(p.span);
                }
                self.locals.push((n.clone(), v));
                true
            }
            PK::Int(n) => *n == v as i128,
            PK::Range(a, b) => (*a..=*b).contains(&(v as i128)),
            PK::Bool(b) => *b as i64 == v,
            PK::Variant(_, n, _) => match vars {
                Some(vars) => vars.get(v as usize) == Some(n),
                None => return self.unsupported(p.span),
            },
            PK::Or(ps) => {
                for p in ps {
                    if self.pat(p, v, vars)? {
                        return Ok(true);
                    }
                }
                false
            }
            PK::Str(_) => return self.unsupported(p.span),
        })
    }
}
