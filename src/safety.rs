//! `dyno safety arm.dy`: what the declarations of a program say about each of
//! its motors, on one page. For every motor its range, its `off` value and
//! its rules, for every rule the sensors it asks, and what is left of the rule
//! while one of them has no reading. Nothing here comes from running the
//! program: it is read off the rules, the way the compiler builds them.

use crate::ast::*;
use crate::check::Checker;
use crate::diag::{quote, Sources, Span};
use std::collections::BTreeSet;

/// How often a running program looks at the rules of its motors.
const LOOK: &str = "5 ms";

/// What is left of a rule while a sensor is quiet: the parts of the rule that
/// are never the ones to ask it.
#[derive(Clone, PartialEq)]
enum F {
    Yes,
    No,
    /// A part of the rule as it is written, the same part turned round, and
    /// which of the two is meant.
    Is(String, String, bool),
    All(Vec<F>),
    Any(Vec<F>),
}

fn turned(f: &F) -> Option<F> {
    match f {
        F::Is(a, b, yes) => Some(F::Is(a.clone(), b.clone(), !yes)),
        _ => None,
    }
}

/// `a || (!a && b)` is `a || b`, and `a || (a && b)` is `a`. The same holds
/// with `&&` and `||` the other way round, which is what `both` says.
fn join(parts: Vec<F>, both: bool) -> F {
    let (none, done) = if both { (F::Yes, F::No) } else { (F::No, F::Yes) };
    let mut flat = vec![];
    for p in parts {
        match p {
            F::All(v) if both => flat.extend(v),
            F::Any(v) if !both => flat.extend(v),
            p if p == none => {}
            p if p == done => return done,
            p => flat.push(p),
        }
    }
    let alone: Vec<F> = flat.iter().filter(|p| matches!(p, F::Is(..))).cloned().collect();
    let mut out: Vec<F> = vec![];
    for p in flat {
        let p = match p {
            F::All(v) | F::Any(v) => {
                if v.iter().any(|x| alone.contains(x)) {
                    continue;
                }
                let kept: Vec<F> = v.into_iter().filter(|x| !turned(x).is_some_and(|t| alone.contains(&t))).collect();
                join(kept, !both)
            }
            p => p,
        };
        if p == done || turned(&p).is_some_and(|t| out.contains(&t)) {
            return done;
        }
        if p != none && !out.contains(&p) {
            out.push(p);
        }
    }
    // Removing a term can expose another group with our own operator.
    // Flatten it now, before a parent treats it as the opposite operator.
    if out.iter().any(|p| matches!((both, p), (true, F::All(_)) | (false, F::Any(_)))) {
        return join(out, both);
    }
    match out.len() {
        0 => none,
        1 => out.pop().unwrap(),
        _ if both => F::All(out),
        _ => F::Any(out),
    }
}

fn show(f: &F, inner: bool) -> String {
    let list = |v: &[F], with: &str| {
        let s = v.iter().map(|x| show(x, true)).collect::<Vec<_>>().join(with);
        if inner {
            format!("({s})")
        } else {
            s
        }
    };
    match f {
        F::Yes => "true".into(),
        F::No => "false".into(),
        F::Is(a, _, true) => a.clone(),
        F::Is(_, b, false) => b.clone(),
        F::All(v) => list(v, " && "),
        F::Any(v) => list(v, " || "),
    }
}

/// Where a part of a rule asks a sensor and takes no care of a missing reading.
#[derive(Default)]
struct Asked {
    /// whenever the part is worked out
    sure: bool,
    /// behind an `if`, a `match` or the right side of `&&` and `||`
    maybe: bool,
    /// with `else`, `if let` or `match` around the call: what stands for a
    /// reading that is missing, where that is one value
    kept: Vec<Option<Span>>,
}

fn in_block(b: &Block, s: &str, sure: bool, out: &mut Asked) {
    for st in &b.stmts {
        match st {
            Stmt::Let { value, .. } => asked(value, s, sure, out),
            Stmt::Expr(e) => asked(e, s, sure, out),
            Stmt::Assign { place, value, .. } => {
                asked(place, s, sure, out);
                asked(value, s, sure, out);
            }
            Stmt::Assert { cond, .. } => asked(cond, s, sure, out),
            Stmt::While { cond, body, .. } => {
                asked(cond, s, sure, out);
                in_block(body, s, false, out);
            }
            Stmt::For { iter, body, .. } => {
                match iter {
                    Iter::Range(a, b, _) => {
                        asked(a, s, sure, out);
                        asked(b, s, sure, out);
                    }
                    Iter::Items(x) | Iter::Pairs(_, x) => asked(x, s, sure, out),
                }
                in_block(body, s, false, out);
            }
            Stmt::Every { period, body, .. } => {
                asked(period, s, sure, out);
                in_block(body, s, false, out);
            }
            Stmt::Together { arms, .. } => {
                for (p, b) in arms {
                    asked(p, s, false, out);
                    in_block(b, s, false, out);
                }
            }
        }
    }
}

/// The call of a sensor that something takes the missing reading of.
fn held(x: &Expr, s: &str, sure: bool, instead: Option<Span>, out: &mut Asked) {
    match &x.kind {
        EK::Call(f, args) => {
            if matches!(&f.kind, EK::Ident(n) if n == s) {
                out.kept.push(instead);
            } else {
                asked(f, s, sure, out);
            }
            for (_, a) in args {
                asked(a, s, sure, out);
            }
        }
        _ => asked(x, s, sure, out),
    }
}

fn asked(e: &Expr, s: &str, sure: bool, out: &mut Asked) {
    match &e.kind {
        EK::Call(f, args) => {
            if matches!(&f.kind, EK::Ident(n) if n == s) {
                if sure {
                    out.sure = true;
                } else {
                    out.maybe = true;
                }
            } else {
                asked(f, s, sure, out);
            }
            for (_, a) in args {
                asked(a, s, sure, out);
            }
        }
        EK::Else(x, b) => {
            let one = match &b.stmts[..] {
                [Stmt::Expr(v)] => Some(v.span),
                _ => None,
            };
            held(x, s, sure, one, out);
            in_block(b, s, false, out);
        }
        EK::IfLet(_, x, a, b) => {
            held(x, s, sure, None, out);
            in_block(a, s, false, out);
            if let Some(b) = b {
                in_block(b, s, false, out);
            }
        }
        EK::Match(x, arms) => {
            held(x, s, sure, None, out);
            for (_, b) in arms {
                in_block(b, s, false, out);
            }
        }
        EK::If(c, a, b) => {
            asked(c, s, sure, out);
            in_block(a, s, false, out);
            if let Some(b) = b {
                in_block(b, s, false, out);
            }
        }
        EK::Bin("&&" | "||", a, b) => {
            asked(a, s, sure, out);
            asked(b, s, false, out);
        }
        EK::Bin(_, a, b) | EK::Index(a, b) | EK::Repeat(a, b) => {
            asked(a, s, sure, out);
            asked(b, s, sure, out);
        }
        EK::Un(_, a) | EK::Field(a, _) | EK::Try(a) | EK::To(a, ..) | EK::Fail(a) | EK::Return(Some(a)) => asked(a, s, sure, out),
        EK::List(v) => v.iter().for_each(|x| asked(x, s, sure, out)),
        EK::Map(v) => v.iter().for_each(|(k, x)| {
            asked(k, s, sure, out);
            asked(x, s, sure, out);
        }),
        EK::New(_, fields) => fields.iter().for_each(|f| asked(&f.1, s, sure, out)),
        EK::Str(parts) => parts.iter().for_each(|p| {
            if let Part::Code(x) = p {
                asked(x, s, sure, out);
            }
        }),
        EK::Block(b) => in_block(b, s, sure, out),
        EK::Within(x, a, b) => {
            asked(x, s, sure, out);
            in_block(a, s, false, out);
            in_block(b, s, false, out);
        }
        EK::Arena(b) | EK::Steady(b) | EK::Lambda(_, _, b) => in_block(b, s, false, out),
        EK::Int(_) | EK::Float(_) | EK::Qty(..) | EK::Bool(_) | EK::Ident(_) | EK::Return(None) | EK::Break | EK::Continue => {}
    }
}

/// Calls `f` on every expression in `e`, the outer ones first.
fn each(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    fn block(b: &Block, f: &mut dyn FnMut(&Expr)) {
        for st in &b.stmts {
            match st {
                Stmt::Let { value, .. } => each(value, f),
                Stmt::Expr(e) | Stmt::Assert { cond: e, .. } => each(e, f),
                Stmt::Assign { place, value, .. } => {
                    each(place, f);
                    each(value, f);
                }
                Stmt::While { cond, body, .. } | Stmt::Every { period: cond, body, .. } => {
                    each(cond, f);
                    block(body, f);
                }
                Stmt::For { iter, body, .. } => {
                    match iter {
                        Iter::Range(a, b, _) => {
                            each(a, f);
                            each(b, f);
                        }
                        Iter::Items(x) | Iter::Pairs(_, x) => each(x, f),
                    }
                    block(body, f);
                }
                Stmt::Together { arms, .. } => {
                    for (p, b) in arms {
                        each(p, f);
                        block(b, f);
                    }
                }
            }
        }
    }
    f(e);
    match &e.kind {
        EK::Call(c, args) => {
            each(c, f);
            for a in args {
                each(&a.1, f);
            }
        }
        EK::Else(x, b) => {
            each(x, f);
            block(b, f);
        }
        EK::IfLet(_, x, a, b) | EK::If(x, a, b) => {
            each(x, f);
            block(a, f);
            if let Some(b) = b {
                block(b, f);
            }
        }
        EK::Match(x, arms) => {
            each(x, f);
            for a in arms {
                block(&a.1, f);
            }
        }
        EK::Bin(_, a, b) | EK::Index(a, b) | EK::Repeat(a, b) => {
            each(a, f);
            each(b, f);
        }
        EK::Un(_, a) | EK::Field(a, _) | EK::Try(a) | EK::To(a, ..) | EK::Fail(a) | EK::Return(Some(a)) => each(a, f),
        EK::List(v) => v.iter().for_each(|x| each(x, f)),
        EK::Map(v) => {
            for (k, x) in v {
                each(k, f);
                each(x, f);
            }
        }
        EK::New(_, fields) => fields.iter().for_each(|x| each(&x.1, f)),
        EK::Str(parts) => {
            for p in parts {
                if let Part::Code(x) = p {
                    each(x, f);
                }
            }
        }
        EK::Within(x, a, b) => {
            each(x, f);
            block(a, f);
            block(b, f);
        }
        EK::Block(b) | EK::Arena(b) | EK::Steady(b) | EK::Lambda(_, _, b) => block(b, f),
        EK::Int(_) | EK::Float(_) | EK::Qty(..) | EK::Bool(_) | EK::Ident(_) | EK::Return(None) | EK::Break | EK::Continue => {}
    }
}

/// What `dyno safety` knows about one rule and one sensor it can reach.
struct Without {
    /// the sensor as the rule writes it, `angle(j)`, or its name
    sensor: String,
    /// `Some` when it can go quiet: what is left of the rule then
    left: Option<Left>,
}

enum Left {
    /// the rule holds only while this does. `F::No`: it doesn't hold
    Only(F),
    /// the rule asks it inside an `if` or a `match`
    Branched,
    /// a function asks it for the rule
    Through(String),
    /// every place that asks it says what a missing reading counts as
    Stands(Vec<String>),
}

struct Rule {
    span: Span,
    text: String,
    /// `when true`
    none: bool,
    asks: Vec<Without>,
    /// the motors whose last value it looks at
    sent: Vec<String>,
}

struct Motor {
    name: String,
    span: Span,
    takes: String,
    ty: String,
    range: Option<String>,
    off: Option<String>,
    crash: bool,
    /// the cases of a group, as `Joint.Pan`
    members: Vec<String>,
    rules: Vec<Rule>,
}

struct Sensor {
    name: String,
    span: Span,
    takes: String,
    gives: String,
    fresh: Option<String>,
    members: Vec<String>,
    /// the motors with a rule that can ask it, each with those rules
    by: Vec<(String, Vec<usize>)>,
}

struct Report<'a> {
    p: &'a Program,
    ck: &'a Checker,
    src: &'a Sources,
}

impl Report<'_> {
    fn text(&self, s: Span) -> String {
        let all = &self.src.files[s.file as usize].1;
        let (lo, hi) = ((s.lo as usize).min(all.len()), (s.hi as usize).min(all.len()));
        all.get(lo..hi).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn at(&self, s: Span) -> String {
        format!("{}:{}", self.src.files[s.file as usize].0, self.src.line_col(s).0)
    }

    /// What stands after the name of a motor or a sensor: its values between
    /// the brackets, and what it gives.
    fn head(&self, name: Span) -> (String, String) {
        let all = &self.src.files[name.file as usize].1;
        let rest = all.get(name.hi as usize..).unwrap_or("");
        let mut deep = 0;
        let Some(end) = rest.char_indices().find(|(_, c)| {
            deep += (*c == '(') as i32 - (*c == ')') as i32;
            deep == 0
        }) else {
            return (String::new(), String::new());
        };
        let takes = rest[1..end.0].split_whitespace().collect::<Vec<_>>().join(" ");
        let line = rest[end.0 + 1..].lines().next().unwrap_or("");
        let mut gives = line.trim_start().strip_prefix("->").unwrap_or("").split("//").next().unwrap_or("");
        for word in [" fresh ", " topic "] {
            gives = gives.split(word).next().unwrap_or("");
        }
        (takes, gives.trim().to_string())
    }

    /// The first place where an expression calls `s`, as it is written there.
    fn call(&self, e: &Expr, s: &str) -> Option<String> {
        let mut found = None;
        each(e, &mut |x| {
            if let (None, EK::Call(f, args)) = (&found, &x.kind) {
                if matches!(&f.kind, EK::Ident(n) if n == s) {
                    let text = self.text(x.span);
                    // one of a group keeps its brackets: `angle(j)`
                    found = Some(if args.is_empty() && self.family(s).is_none() { text.trim_end_matches("()").to_string() } else { text });
                }
            }
        });
        found
    }

    fn func(&self, name: &str) -> Option<&Func> {
        self.p.funcs.iter().find(|f| f.name == name)
    }

    fn family(&self, member: &str) -> Option<&Family> {
        self.p.families.iter().find(|g| g.members.iter().any(|m| m.0 == member))
    }

    /// One of a group as a program writes it: `angle(Joint.Pan)`.
    fn shown(&self, member: &str) -> String {
        match self.family(member) {
            Some(g) => {
                let m = g.members.iter().find(|m| m.0 == member).unwrap();
                let which: Vec<String> = g.by.iter().zip(&g.cases).zip(&m.1).map(|((by, cases), k)| format!("{}.{}", by.1, cases[*k])).collect();
                format!("{}({})", g.name, which.join(", "))
            }
            None => member.to_string(),
        }
    }

    /// A rule as a formula for the time that `s` has no reading: when the
    /// rule holds, and when it doesn't, without `s` being asked on the way.
    /// A reading that is missing ends the rule with a no where it is asked.
    fn left(&self, e: &Expr, s: &str) -> Option<(F, F)> {
        Some(match &e.kind {
            EK::Bin("||", a, b) => {
                let ((ra, na), (rb, nb)) = (self.left(a, s)?, self.left(b, s)?);
                (join(vec![ra, join(vec![na.clone(), rb], true)], false), join(vec![na, nb], true))
            }
            EK::Bin("&&", a, b) => {
                let ((ra, na), (rb, nb)) = (self.left(a, s)?, self.left(b, s)?);
                (join(vec![ra.clone(), rb], true), join(vec![na, join(vec![ra, nb], true)], false))
            }
            EK::Un("!", a) => {
                let (r, n) = self.left(a, s)?;
                (n, r)
            }
            EK::Bool(true) => (F::Yes, F::No),
            EK::Bool(false) => (F::No, F::Yes),
            _ => {
                let mut how = Asked::default();
                asked(e, s, true, &mut how);
                if how.sure {
                    return Some((F::No, F::No));
                }
                if how.maybe {
                    return None;
                }
                let text = self.text(e.span);
                let not = match &e.kind {
                    EK::Bin("==", a, b) => format!("{} != {}", self.text(a.span), self.text(b.span)),
                    EK::Bin("!=", a, b) => format!("{} == {}", self.text(a.span), self.text(b.span)),
                    EK::Call(..) | EK::Ident(_) | EK::Field(..) => format!("!{text}"),
                    _ => format!("!({text})"),
                };
                (F::Is(text.clone(), not.clone(), true), F::Is(text, not, false))
            }
        })
    }

    /// The functions with this name, as the checker has them.
    fn insts<'a>(&'a self, name: &'a str) -> impl Iterator<Item = usize> + 'a {
        self.ck.insts.iter().enumerate().filter(move |i| i.1.name == name).map(|i| i.0)
    }

    fn rule(&self, f: &Func) -> Rule {
        let Some(Stmt::Expr(e)) = f.body.stmts.first() else { unreachable!() };
        let mut rule = Rule { span: e.span, text: self.text(e.span), none: matches!(e.kind, EK::Bool(true)), asks: vec![], sent: vec![] };
        // everything the rule can end up in
        let mut reached = BTreeSet::new();
        for i in self.insts(&f.name) {
            reached.extend(self.ck.reach(i));
        }
        let (mut sensors, mut sent) = (vec![], BTreeSet::new());
        for i in &reached {
            let inst = &self.ck.insts[*i];
            let base = inst.name.split('\'').next().unwrap().to_string();
            match inst.role {
                Role::Sensor(_) | Role::Age if !sensors.contains(&base) => sensors.push(base),
                Role::Sent => {
                    sent.insert(self.shown(&base));
                }
                _ => {}
            }
        }
        // in the order in which they are declared
        sensors.sort_by_key(|s| self.p.funcs.iter().position(|f| f.name == *s));
        rule.sent = sent.into_iter().collect();
        // every function that the rule calls by its name
        let mut names = BTreeSet::new();
        each(e, &mut |x| {
            if let EK::Call(f, _) = &x.kind {
                if let EK::Ident(n) = &f.kind {
                    names.insert(n.clone());
                }
            }
        });
        for s in sensors {
            let quiet = self.func(&s).is_some_and(|f| matches!(f.ret, TyEx::Opt(_)));
            let mut how = Asked::default();
            asked(e, &s, true, &mut how);
            let direct = how.sure || how.maybe || !how.kept.is_empty();
            // a function of the program that reads it for the rule
            let through = names.iter().find(|n| {
                self.func(n).is_some_and(|f| f.role == Role::Plain && !f.ext) && self.insts(n).any(|i| self.ck.reach(i).iter().any(|r| self.ck.insts[*r].name.split('\'').next() == Some(s.as_str())))
            });
            let sensor = match (self.call(e, &s), self.family(&s)) {
                (Some(written), _) if direct => written,
                (_, Some(g)) if self.reaches_all(&reached, g) => g.name.clone(),
                _ => self.shown(&s),
            };
            if rule.asks.iter().any(|a| a.sensor == sensor) {
                continue;
            }
            let left = match (quiet, through) {
                (false, _) => None,
                (true, Some(f)) => Some(Left::Through(f.clone())),
                (true, None) if !how.sure && !how.maybe => Some(Left::Stands(how.kept.iter().flatten().map(|s| self.text(*s)).collect())),
                (true, None) => Some(self.left(e, &s).map_or(Left::Branched, |l| Left::Only(l.0))),
            };
            rule.asks.push(Without { sensor, left });
        }
        rule
    }

    /// A rule that picks one of a group by a value can end up in each of them.
    fn reaches_all(&self, reached: &BTreeSet<usize>, g: &Family) -> bool {
        g.members.len() > 1 && g.members.iter().all(|m| reached.iter().any(|r| self.ck.insts[*r].name == m.0))
    }

    fn motors(&self) -> Vec<Motor> {
        let mut all: Vec<Motor> = vec![];
        for run in self.p.funcs.iter() {
            let Role::Motor(_, _, crash) = run.role else { continue };
            let name = run.name.split('\'').next().unwrap();
            let Some(f) = self.func(name) else { continue };
            let group = self.family(name);
            let case = self.shown(name);
            if let Some(g) = group {
                // a group is said once, by its first motor
                if let Some(m) = all.iter_mut().find(|m| m.name == g.name) {
                    m.members.push(case[g.name.len() + 1..case.len() - 1].to_string());
                    continue;
                }
            }
            let ty = match &f.params.last().unwrap().ty {
                TyEx::Name(n, ..) => n.clone(),
                _ => String::new(),
            };
            let range = self.p.ranges.iter().find(|r| r.name == ty).map(|r| self.text(Span { file: r.lo.span.file, lo: r.lo.span.lo, hi: r.hi.span.hi }));
            let off = self.func(&format!("{name}'off")).and_then(|f| match f.body.stmts.first() {
                Some(Stmt::Expr(Expr { kind: EK::Call(_, v), .. })) => v.first().map(|v| self.text(v.1.span)),
                _ => None,
            });
            let mut rules = vec![];
            while let Some(w) = self.func(&format!("{name}'when{}", rules.len())) {
                rules.push(self.rule(w));
            }
            let (shown, members) = match group {
                Some(g) => (g.name.clone(), vec![case[g.name.len() + 1..case.len() - 1].to_string()]),
                None => (name.to_string(), vec![]),
            };
            all.push(Motor { name: shown, span: f.span, takes: self.head(f.span).0, ty, range, off, crash, members, rules });
        }
        all
    }

    fn sensors(&self, motors: &[Motor]) -> Vec<Sensor> {
        let mut all: Vec<Sensor> = vec![];
        for f in self.p.funcs.iter().filter(|f| matches!(f.role, Role::Sensor(_))) {
            let group = self.family(&f.name);
            let case = self.shown(&f.name);
            let (name, members) = match group {
                Some(g) => {
                    let case = case[g.name.len() + 1..case.len() - 1].to_string();
                    if let Some(s) = all.iter_mut().find(|s| s.name == g.name) {
                        s.members.push(case);
                        continue;
                    }
                    (g.name.clone(), vec![case])
                }
                None => (f.name.clone(), vec![]),
            };
            let (takes, gives) = self.head(f.span);
            let fresh = self.func(&format!("{}'fresh", f.name)).and_then(|f| match f.body.stmts.first() {
                Some(Stmt::Expr(e)) => Some(self.text(e.span)),
                _ => None,
            });
            let mut by = vec![];
            for m in motors {
                let rules: Vec<usize> = (0..m.rules.len()).filter(|k| m.rules[*k].asks.iter().any(|a| a.sensor == name || a.sensor.starts_with(&format!("{name}(")))).collect();
                if !rules.is_empty() {
                    by.push((m.name.clone(), rules));
                }
            }
            all.push(Sensor { name, span: f.span, takes, gives, fresh, members, by });
        }
        all
    }
}

/// The lines under "worth a look": what a reader of the rules may not have
/// meant, each with its place.
fn notes(r: &Report, motors: &[Motor], sensors: &[Sensor]) -> Vec<(Span, String)> {
    let mut all = vec![];
    for m in motors {
        if m.rules.iter().all(|r| r.none) {
            all.push((m.span, format!("`{}` has no rule. Only the program stops it, and the end of the program", m.name)));
        }
        if m.crash {
            all.push((m.span, format!("`{}` gets its `off` value only when the program fails or crashes. It keeps what it has when `main` ends", m.name)));
        }
        for (k, rule) in m.rules.iter().enumerate() {
            let which = if m.rules.len() == 1 { format!("the rule of `{}`", m.name) } else { format!("rule {} of `{}`", k + 1, m.name) };
            for a in &rule.asks {
                match &a.left {
                    Some(Left::Stands(v)) if !v.is_empty() => {
                        all.push((rule.span, format!("{which} goes on without a reading of `{}`: it takes `{}` then", a.sensor, v.join("` or `"))));
                    }
                    Some(Left::Stands(_)) => all.push((rule.span, format!("{which} says itself what a missing reading of `{}` means", a.sensor))),
                    Some(Left::Through(f)) => all.push((rule.span, format!("{which} asks `{}` through `{f}`, and `{f}` says what a missing reading means", a.sensor))),
                    Some(Left::Branched) => all.push((rule.span, format!("{which} asks `{}` inside an `if` or a `match`, so this page can't say in one line what a missing reading leaves of it", a.sensor))),
                    _ => {}
                }
            }
        }
    }
    for s in sensors {
        if s.by.is_empty() {
            all.push((s.span, format!("no rule asks `{}`", s.name)));
        } else if s.fresh.is_none() {
            all.push((s.span, format!("`{}` always answers, so a rule can't tell when it has stopped measuring. With `-> {}?` and `fresh` a reading can run out", s.name, s.gives)));
        }
    }
    all.sort_by_key(|n| (n.0.file, r.src.line_col(n.0).0));
    all
}

fn rules(v: &[usize], of: usize) -> String {
    if of == 1 {
        return String::new();
    }
    let n: Vec<String> = v.iter().map(|k| (k + 1).to_string()).collect();
    match n.len() {
        1 => format!(", rule {}", n[0]),
        _ => format!(", rules {} and {}", n[..n.len() - 1].join(", "), n[n.len() - 1]),
    }
}

pub fn report(p: &Program, ck: &Checker, src: &Sources, json: bool) -> String {
    let r = Report { p, ck, src };
    let motors = r.motors();
    let sensors = r.sensors(&motors);
    let notes = notes(&r, &motors, &sensors);
    if json {
        return as_json(&r, &motors, &sensors, &notes);
    }
    let mut o = String::new();
    if motors.is_empty() {
        return "this program has no motors\n".into();
    }
    for m in &motors {
        o += &format!("{}({})  {}\n", m.name, m.takes, r.at(m.span));
        if !m.members.is_empty() {
            o += &format!("    one for each of {}\n", m.members.join(", "));
        }
        if let Some(range) = &m.range {
            o += &format!("    range   {range}\n");
        }
        match (&m.off, m.crash) {
            (Some(off), false) => o += &format!("    off     {off}, also when the program ends, fails or crashes\n"),
            (Some(off), true) => o += &format!("    off     {off}, also when the program fails or crashes\n"),
            _ => {}
        }
        for (k, rule) in m.rules.iter().enumerate() {
            let head = if m.rules.len() == 1 { "rule    ".to_string() } else { format!("rule {:<3}", k + 1) };
            if rule.none {
                o += &format!("    {head}none: `when true`\n");
                continue;
            }
            o += &format!("    {head}{}\n", rule.text);
            let mut asks: Vec<String> = rule.asks.iter().map(|a| a.sensor.clone()).collect();
            asks.extend(rule.sent.iter().map(|s| format!("what {s} was sent")));
            if asks.is_empty() {
                o += "            asks no sensor\n";
                continue;
            }
            o += &format!("            asks {}\n", asks.join(", "));
            for a in &rule.asks {
                match &a.left {
                    Some(Left::Only(F::No)) => o += &format!("            without a reading of {}: doesn't hold\n", a.sensor),
                    Some(Left::Only(f)) => o += &format!("            without a reading of {}: holds only while {}\n", a.sensor, show(f, false)),
                    Some(Left::Stands(v)) if !v.is_empty() => o += &format!("            without a reading of {}: takes {}\n", a.sensor, v.join(" or ")),
                    Some(Left::Stands(_)) => o += &format!("            without a reading of {}: the rule says what that means\n", a.sensor),
                    Some(Left::Through(f)) => o += &format!("            without a reading of {}: `{f}` says what that means\n", a.sensor),
                    Some(Left::Branched) => o += &format!("            without a reading of {}: not said here\n", a.sensor),
                    None => {}
                }
            }
        }
        o.push('\n');
    }
    if !sensors.is_empty() {
        o += "sensors\n";
        for s in &sensors {
            o += &format!("    {}({}) -> {}  {}\n", s.name, s.takes, s.gives, r.at(s.span));
            if !s.members.is_empty() {
                o += &format!("        one for each of {}\n", s.members.join(", "));
            }
            match &s.fresh {
                Some(f) => o += &format!("        fresh {f}\n"),
                None => o += "        always answers\n",
            }
            for (m, v) in &s.by {
                let of = motors.iter().find(|x| x.name == *m).map_or(1, |x| x.rules.len());
                o += &format!("        asked for {m}{}\n", rules(v, of));
            }
        }
        o += &format!("\nA reading runs out when it is as old as `fresh` says, and a rule that asks it is\nthen without one. The rules of a motor that is on are looked at every {LOOK}.\n\n");
    }
    let order: Vec<String> = motors.iter().map(|m| m.name.clone()).collect();
    if order.len() > 1 {
        o += &format!("the motors get their `off` values in this order: {}\n\n", order.join(", "));
    }
    if !notes.is_empty() {
        o += "worth a look\n";
        for (at, text) in &notes {
            o += &format!("    {}  {text}\n", r.at(*at));
        }
        o.push('\n');
    }
    o += "This page is read off the declarations. It doesn't say that the rules are the\nright ones for the robot, or that the C code does what it is told.\n";
    o
}

fn as_json(r: &Report, motors: &[Motor], sensors: &[Sensor], notes: &[(Span, String)]) -> String {
    let list = |v: &[String]| format!("[{}]", v.iter().map(|s| quote(s)).collect::<Vec<_>>().join(","));
    let maybe = |s: &Option<String>| s.as_ref().map_or("null".to_string(), |s| quote(s));
    let place = |s: Span| format!("\"file\":{},\"line\":{}", quote(&r.src.files[s.file as usize].0), r.src.line_col(s).0);
    let mut ms = vec![];
    for m in motors {
        let mut rs = vec![];
        for rule in &m.rules {
            let mut asks = vec![];
            for a in &rule.asks {
                let (how, holds) = match &a.left {
                    None => ("always answers", None),
                    Some(Left::Only(F::No)) => ("the rule doesn't hold", Some("false".to_string())),
                    Some(Left::Only(f)) => ("the rule holds only while `holds` does", Some(show(f, false))),
                    Some(Left::Branched) => ("asked inside an `if` or a `match`", None),
                    Some(Left::Through(_)) => ("a function asks it, and says what a missing reading means", None),
                    Some(Left::Stands(_)) => ("the rule says what a missing reading means", None),
                };
                asks.push(format!("{{\"sensor\":{},\"without_a_reading\":{},\"holds\":{}}}", quote(&a.sensor), quote(how), maybe(&holds)));
            }
            rs.push(format!("{{{},\"text\":{},\"asks\":[{}],\"looks_at_sent\":{}}}", place(rule.span), quote(&rule.text), asks.join(","), list(&rule.sent)));
        }
        ms.push(format!(
            "{{\"name\":{},{},\"type\":{},\"range\":{},\"off\":{},\"off_only_on_crash\":{},\"one_for_each_of\":{},\"rules\":[{}]}}",
            quote(&m.name),
            place(m.span),
            quote(&m.ty),
            maybe(&m.range),
            maybe(&m.off),
            m.crash,
            list(&m.members),
            rs.join(",")
        ));
    }
    let mut ss = vec![];
    for s in sensors {
        let by: Vec<String> = s.by.iter().map(|(m, v)| format!("{{\"motor\":{},\"rules\":[{}]}}", quote(m), v.iter().map(|k| (k + 1).to_string()).collect::<Vec<_>>().join(","))).collect();
        ss.push(format!("{{\"name\":{},{},\"gives\":{},\"fresh\":{},\"one_for_each_of\":{},\"asked_for\":[{}]}}", quote(&s.name), place(s.span), quote(&s.gives), maybe(&s.fresh), list(&s.members), by.join(",")));
    }
    let ns: Vec<String> = notes.iter().map(|(at, text)| format!("{{{},\"text\":{}}}", place(*at), quote(text))).collect();
    let order: Vec<String> = motors.iter().map(|m| m.name.clone()).collect();
    format!("{{\"motors\":[{}],\"sensors\":[{}],\"off_order\":{},\"rules_looked_at_every\":{},\"worth_a_look\":[{}]}}\n", ms.join(","), ss.join(","), list(&order), quote(LOOK), ns.join(","))
}
