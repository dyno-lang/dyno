//! `every 1ms steady { ... }`: a round that has to end in a known time.
//!
//! Nothing in it, and nothing in what it calls, may wait, ask for memory or
//! loop with no end in sight. What C does behind a sensor, a motor or an
//! `extern fn` can't be seen from here. Nothing from C comes back as a text
//! or a list, so a call into C makes none.

use super::*;
use crate::ast::Role;
use crate::hir::{walk, Node};

const WAIT: &str = "can't wait";
const END: &str = "has to end";
const MEMORY: &str = "can't ask for memory";

#[derive(Clone)]
pub(super) struct Slow {
    at: Span,
    /// "`sleep`", "a `while`", "a new list"
    what: String,
    /// "waits"
    why: &'static str,
    rule: &'static str,
    fix: &'static str,
    /// the functions on the way to it, when it is not in the round itself
    through: Vec<String>,
    /// the function that calls itself, when that is what it is
    again: Option<String>,
    /// the first function on the way that was reached through a value, and where it became one
    made: Option<(usize, Span)>,
}

pub(super) fn slow(at: Span, what: impl Into<String>, why: &'static str, rule: &'static str, fix: &'static str) -> Option<Slow> {
    Some(Slow { at, what: what.into(), why, rule, fix, through: vec![], again: None, made: None })
}

impl Checker {
    pub(super) fn check_steady(&mut self) {
        let mut known = HashMap::new();
        for i in 0..self.insts.len() {
            let mut rounds = vec![];
            crate::hir::visit(&self.insts[i].body, &mut |e| {
                if let E::Prim("steady", v) = &e.kind {
                    rounds.push(v[0].clone());
                }
                true
            });
            for r in rounds {
                let E::Block(b) = &r.kind else { continue };
                for (span, s) in self.slows(b, &mut vec![i], &mut known, None) {
                    let mut d = match (s.through.first(), &s.again) {
                        (None, _) => diag("D066", span, format!("{} {}, and a `steady` round {}", s.what, s.why, s.rule)),
                        (Some(f), Some(g)) if f == g => diag("D066", span, format!("`{f}` calls itself, and a `steady` round {}", s.rule)),
                        (Some(f), Some(g)) => diag("D066", span, format!("`{f}` gets to `{g}`, which calls itself, and a `steady` round {}", s.rule)),
                        (Some(f), None) => diag("D066", span, format!("`{f}` has {} in it, and a `steady` round {}", s.what, s.rule)),
                    };
                    if let Some(last) = s.through.last() {
                        let inner = if s.through.len() > 1 { format!(", in `{last}`") } else { String::new() };
                        d.notes.push(format!("it is at @{}:{}@{inner}", s.at.file, s.at.lo));
                    }
                    if let Some((g, at)) = s.made {
                        d.notes.push(self.made_note(g, at));
                    }
                    if !s.fix.is_empty() {
                        d.hint = Some(s.fix.into());
                    }
                    self.errors.push(*d);
                }
            }
        }
    }

    /// What is slow in a block, and where in the block it starts. With `rule`,
    /// the names of the motors, it looks for what a motor's rule may not do.
    fn slows(&mut self, b: &HB, stack: &mut Vec<usize>, known: &mut HashMap<usize, Option<Slow>>, rule: Option<&HashSet<String>>) -> Vec<(Span, Slow)> {
        let mut out = vec![];
        let mut calls = vec![];
        walk(b, &mut |n| {
            let found = match n {
                Node::Stmt(s) if rule.is_some() => match s {
                    HS::Every(p, _) => slow(p.span, "has an `every`", "", "can't wait", ""),
                    _ => None,
                },
                Node::Stmt(s) => self.slow_stmt(s),
                Node::Expr(e) => {
                    let found = match rule {
                        Some(motors) => self.not_asking(e, motors),
                        None => self.slow_expr(e),
                    };
                    match (&found, &e.kind) {
                        (None, E::Call(g, _)) => calls.push((*g, e.span, None)),
                        // a call through a value may reach every function that became a value of its type
                        (None, E::CallValue(f, _)) => calls.extend(self.targets(&f.ty).iter().map(|(g, at)| (*g, e.span, Some((*g, *at))))),
                        _ => {}
                    }
                    found
                }
            };
            match found {
                Some(s) => {
                    out.push((s.at, s));
                    false
                }
                None => true,
            }
        });
        for (g, span, made) in calls {
            if self.insts[g].ext {
                continue;
            }
            let name = self.title(g);
            // what a list helper does, it does where it is called: it has no name or place to show
            let helper = self.is_list_fn(g);
            if stack.contains(&g) && rule.is_some() {
                continue;
            }
            if stack.contains(&g) {
                let mut s = slow(span, format!("`{name}`"), "calls itself here, which can go on forever", END, "write it as a `for` over a range").unwrap();
                s.again = Some(name);
                s.made = made;
                out.push((span, s));
                continue;
            }
            if !known.contains_key(&g) {
                let body = self.insts[g].body.clone();
                stack.push(g);
                let first = self.slows(&body, stack, known, rule).into_iter().next();
                stack.pop();
                known.insert(
                    g,
                    first.map(|(_, mut s)| {
                        if !helper {
                            s.through.insert(0, name);
                        }
                        s
                    }),
                );
            }
            if let Some(mut s) = known[&g].clone() {
                if helper && s.through.is_empty() {
                    s.at = span;
                }
                s.made = s.made.or(made);
                out.push((span, s));
            }
        }
        out.sort_by_key(|(span, _)| (span.file, span.lo));
        out
    }

    /// A rule is looked at every few milliseconds, whoever calls the motor or
    /// nobody at all, so it may only ask: sensors, `sent`, and functions that
    /// do no more than that.
    /// `fresh 0ms` would hold no reading at all, and a time below zero none ever.
    pub(super) fn check_fresh(&mut self) {
        for f in &self.insts {
            let (Some(sensor), Some(t)) = (f.name.strip_suffix("'fresh"), &f.body.tail) else { continue };
            if let Some(Const::F(v)) = fold(t) {
                if v <= 0.0 || v.is_nan() {
                    let mut d = diag("D009", t.span, "the time a reading stays fresh has to be longer than zero");
                    d.hint = Some(format!("say how old a reading of `{sensor}` may be, for example `fresh 200ms`"));
                    self.errors.push(*d);
                }
            }
        }
    }

    pub(super) fn check_rules(&mut self) {
        let mut known = HashMap::new();
        let motors: HashSet<String> = self.insts.iter().filter(|f| matches!(f.role, Role::Motor(..))).filter_map(|f| f.name.strip_suffix("'run").map(String::from)).collect();
        for i in 0..self.insts.len() {
            let Some((motor, k)) = self.insts[i].name.split_once("'when") else { continue };
            if k.is_empty() || !k.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let (motor, body) = (motor.to_string(), self.insts[i].body.clone());
            for (span, s) in self.slows(&body, &mut vec![i], &mut known, Some(&motors)) {
                let mut d = match s.through.last() {
                    None => diag("D067", span, format!("the rule of `{motor}` {}, and this {}", s.rule, s.what)),
                    Some(f) => diag("D067", span, format!("the rule of `{motor}` {}, and `{f}` {}", s.rule, s.what)),
                };
                if !s.through.is_empty() {
                    d.notes.push(format!("it is at @{}:{}@", s.at.file, s.at.lo));
                }
                if let Some((g, at)) = s.made {
                    d.notes.push(self.made_note(g, at));
                }
                d.hint = Some(if s.fix.is_empty() { "a rule is looked at every few milliseconds, also when nobody calls the motor. It can use the new value, sensors and `sent(...)`" } else { s.fix }.into());
                self.errors.push(*d);
            }
        }
    }

    fn not_asking(&mut self, e: &TE, motors: &HashSet<String>) -> Option<Slow> {
        match &e.kind {
            E::Prim("sleep", _) => slow(e.span, "calls `sleep`", "", "can't wait", ""),
            E::Prim("print", _) => slow(e.span, "does", "", "can't print", ""),
            E::Within(..) => slow(e.span, "has a `within`", "", "can't wait", ""),
            E::Call(g, _) if motors.contains(&self.insts[*g].name) => {
                let name = &self.insts[*g].name;
                slow(e.span, format!("runs `{name}`"), "", "can't run a motor", "a rule is looked at every few milliseconds, also when nobody calls the motor. To know what a motor was told, ask `sent(...)`")
            }
            E::Call(g, _) if self.insts[*g].ext => {
                let name = self.insts[*g].name.split('\'').next().unwrap().to_string();
                match self.insts[*g].role {
                    Role::Motor(..) => slow(e.span, format!("runs `{name}`"), "", "can't run a motor", "a rule is looked at every few milliseconds, also when nobody calls the motor. To know what a motor was told, ask `sent(...)`"),
                    Role::Plain => slow(e.span, format!("calls `{name}`"), "", "can't call C code", "a rule is looked at every few milliseconds, also when nobody calls the motor. If the C function only reads something, declare it as a `sensor fn`"),
                    _ => None,
                }
            }
            _ => self.rule_io(e),
        }
    }

    fn slow_stmt(&mut self, s: &HS) -> Option<Slow> {
        match s {
            HS::While(c, _) if self.together.contains(&c.span) => slow(c.span, "a `together`", "never ends by itself", END, ""),
            HS::While(c, _) => slow(c.span, "a `while`", "can go on forever", END, "a `for` over a range or a list ends: `for i in 0..10`"),
            HS::Every(p, _) => slow(p.span, "an `every`", "never ends by itself", END, "loops with periods of their own go into one `together`"),
            HS::ForItems(_, xs, _, true) => slow(xs.span, "a `parallel for`", "waits for its threads", WAIT, ""),
            _ => None,
        }
    }

    fn slow_expr(&mut self, e: &TE) -> Option<Slow> {
        let list = "make it before the loop, or give it a fixed length: `[float; 4]`";
        let text = "put the text together outside this loop";
        match &e.kind {
            E::List(_) | E::Repeat(..) if matches!(e.ty, Ty::List(_)) => slow(e.span, "a new list", "needs memory", MEMORY, list),
            E::Map(v) if !v.is_empty() => slow(e.span, "a new map", "needs memory", MEMORY, "make it before the loop"),
            E::Interp(_) => slow(e.span, "a text that is put together", "needs memory", MEMORY, text),
            E::Bin("+", ..) if e.ty == Ty::Str => slow(e.span, "a text that is put together", "needs memory", MEMORY, text),
            E::Copy(x) if self.needs_drop(&x.ty) => {
                let what = match x.ty {
                    Ty::Str => "a copy of a text",
                    Ty::List(_) => "a copy of a list",
                    Ty::Map(..) => "a copy of a map",
                    Ty::Fn(..) => "a copy of a function value",
                    _ => "a copy of this",
                };
                slow(e.span, what, "needs memory", MEMORY, "")
            }
            E::Closure(_, held) if !held.is_empty() => slow(e.span, "a function value that holds something from outside", "needs memory", MEMORY, "make it before the loop, and call it here"),
            E::Arena(_) => slow(e.span, "an `arena`", "asks for memory", MEMORY, ""),
            E::Prim("sleep", _) => slow(e.span, "`sleep`", "waits", WAIT, "the `every` around it waits for the next round"),
            E::Prim("print", _) => slow(e.span, "`print`", "can wait for whoever reads it", WAIT, "keep the value, and print it from a loop that is not `steady`"),
            E::Prim("push", _) => slow(e.span, "`push`", "can need more memory for its list", MEMORY, "a list of a fixed length never grows: `[float; 8]`, and a count of how many are in use"),
            E::Prim("reserve", _) => slow(e.span, "`reserve`", "asks for memory", MEMORY, "call it before the loop"),
            E::Prim("map_put", _) => slow(e.span, "a value put into a map", "needs more memory when its key is new", MEMORY, "put every key in before the loop. A value that is there changes in place: `map[key] += 1`, `map[key].field = ...`"),
            E::Prim("map_keys", _) => slow(e.span, "`keys`", "makes a new list, which needs memory", MEMORY, "go through the map itself: `for key, value in map`"),
            E::Prim("map_get", _) if self.needs_drop(&e.ty) => slow(e.span, "`get`", "copies the value, which needs memory here", MEMORY, "ask `has(key)` and read `map[key]`, which copies nothing"),
            E::Prim("slice", _) => slow(e.span, "a piece of a text", "is a new text, which needs memory", MEMORY, text),
            _ => self.slow_io(e),
        }
    }
}
