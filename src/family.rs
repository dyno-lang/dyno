//! `motor fn speed(j: Joint, v: Speed)` and `sensor fn angle(j: Joint) -> rad?`:
//! a motor or a sensor for every case of an enum. Each becomes one of its own
//! here, `speed_pan`, with the case written into its rules, so the rest of the
//! compiler sees plain motors and sensors. A call that names its case goes
//! straight to that one, and a call with a value picks by `match`.

use crate::ast::*;
use crate::diag::*;
use crate::parser::{motor_funcs, sensor_funcs};
use std::collections::HashMap;

/// More of them than this is a mistake, or a table that belongs in C.
const MOST: usize = 64;

type Res<T> = Result<T, Box<Diag>>;

/// `Shoulder` is `shoulder`, and `LeftKnee` is `left_knee`.
fn snake(case: &str) -> String {
    let mut out = String::new();
    for (i, c) in case.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn at(kind: EK, span: Span) -> Expr {
    Expr { kind, span }
}

fn case_of(e: &str, case: &str, span: Span) -> Expr {
    at(EK::Field(Box::new(at(EK::Ident(e.to_string()), span)), case.to_string()), span)
}

/// Every expression in a block, the inner ones first. `binds` is told each name
/// that the code gives to a value of its own.
fn in_block(b: &mut Block, f: &mut dyn FnMut(&mut Expr) -> Res<()>, binds: &mut dyn FnMut(&str, Span) -> Res<()>) -> Res<()> {
    for s in &mut b.stmts {
        match s {
            Stmt::Let { name, value, span, .. } => {
                binds(name, *span)?;
                in_expr(value, f, binds)?;
            }
            Stmt::Assign { place, value, .. } => {
                in_expr(place, f, binds)?;
                in_expr(value, f, binds)?;
            }
            Stmt::While { cond, body, .. } => {
                in_expr(cond, f, binds)?;
                in_block(body, f, binds)?;
            }
            Stmt::For { name, iter, body, span, .. } => {
                binds(name, *span)?;
                match iter {
                    Iter::Range(a, b, _) => {
                        in_expr(a, f, binds)?;
                        in_expr(b, f, binds)?;
                    }
                    Iter::Items(e) => in_expr(e, f, binds)?,
                    Iter::Pairs(value, e) => {
                        binds(value, *span)?;
                        in_expr(e, f, binds)?;
                    }
                }
                in_block(body, f, binds)?;
            }
            Stmt::Every { period, body, .. } => {
                in_expr(period, f, binds)?;
                in_block(body, f, binds)?;
            }
            Stmt::Together { arms, .. } => {
                for (period, body) in arms {
                    in_expr(period, f, binds)?;
                    in_block(body, f, binds)?;
                }
            }
            Stmt::Assert { cond, .. } => in_expr(cond, f, binds)?,
            Stmt::Expr(e) => in_expr(e, f, binds)?,
        }
    }
    Ok(())
}

fn in_pat(p: &Pat, binds: &mut dyn FnMut(&str, Span) -> Res<()>) -> Res<()> {
    match &p.kind {
        PK::Bind(n) => binds(n, p.span),
        PK::Variant(_, _, inner) | PK::Or(inner) => inner.iter().try_for_each(|p| in_pat(p, binds)),
        _ => Ok(()),
    }
}

fn in_expr(e: &mut Expr, f: &mut dyn FnMut(&mut Expr) -> Res<()>, binds: &mut dyn FnMut(&str, Span) -> Res<()>) -> Res<()> {
    let span = e.span;
    match &mut e.kind {
        EK::Str(parts) => {
            for p in parts {
                if let Part::Code(e) = p {
                    in_expr(e, f, binds)?;
                }
            }
        }
        EK::Field(a, _) | EK::Un(_, a) | EK::Try(a) | EK::To(a, ..) | EK::Fail(a) => in_expr(a, f, binds)?,
        EK::Index(a, b) | EK::Bin(_, a, b) | EK::Repeat(a, b) => {
            in_expr(a, f, binds)?;
            in_expr(b, f, binds)?;
        }
        EK::Call(to, args) => {
            in_expr(to, f, binds)?;
            for (_, a) in args {
                in_expr(a, f, binds)?;
            }
        }
        EK::List(all) => all.iter_mut().try_for_each(|a| in_expr(a, f, binds))?,
        EK::Map(all) => {
            for (k, v) in all {
                in_expr(k, f, binds)?;
                in_expr(v, f, binds)?;
            }
        }
        EK::New(_, fields) => fields.iter_mut().try_for_each(|x| in_expr(&mut x.1, f, binds))?,
        EK::If(c, a, b) => {
            in_expr(c, f, binds)?;
            in_block(a, f, binds)?;
            if let Some(b) = b {
                in_block(b, f, binds)?;
            }
        }
        EK::IfLet(name, c, a, b) => {
            binds(name, span)?;
            in_expr(c, f, binds)?;
            in_block(a, f, binds)?;
            if let Some(b) = b {
                in_block(b, f, binds)?;
            }
        }
        EK::Match(on, arms) => {
            in_expr(on, f, binds)?;
            for (pat, body) in arms {
                in_pat(pat, binds)?;
                in_block(body, f, binds)?;
            }
        }
        EK::Block(b) | EK::Arena(b) | EK::Steady(b) => in_block(b, f, binds)?,
        EK::Within(limit, a, b) => {
            in_expr(limit, f, binds)?;
            in_block(a, f, binds)?;
            in_block(b, f, binds)?;
        }
        EK::Else(a, b) => {
            in_expr(a, f, binds)?;
            in_block(b, f, binds)?;
        }
        EK::Return(a) => {
            if let Some(a) = a {
                in_expr(a, f, binds)?;
            }
        }
        EK::Lambda(params, _, body) => {
            for p in params.iter() {
                binds(&p.0, p.2)?;
            }
            in_block(body, f, binds)?;
        }
        EK::Int(_) | EK::Float(_) | EK::Qty(..) | EK::Bool(_) | EK::Ident(_) | EK::Break | EK::Continue => {}
    }
    f(e)
}

struct Group {
    family: Family,
    /// the cases of each enum that says which one
    cases: Vec<Vec<String>>,
    /// a motor with `off`, which `sent` needs, or a sensor with `fresh`, which `age` needs
    off: bool,
}

impl Group {
    /// The one that these values name, if every one of them is a case written out.
    fn named(&self, args: &[(bool, Expr)]) -> Option<&str> {
        let mut which = vec![];
        for (k, (e, cases)) in self.family.by.iter().zip(&self.cases).enumerate() {
            let EK::Field(owner, case) = &args.get(k)?.1.kind else { return None };
            if !matches!(&owner.kind, EK::Ident(n) if *n == e.1) {
                return None;
            }
            which.push(cases.iter().position(|c| c == case)?);
        }
        self.family.members.iter().find(|m| m.1 == which).map(|m| m.0.as_str())
    }
}

/// Makes every group into its motors and sensors, and sends the calls to them.
pub fn expand(p: &mut Program) -> Res<()> {
    // an enum whose cases are names and nothing else
    let plain: HashMap<String, Vec<String>> =
        p.enums.iter().filter(|e| e.generics.is_empty() && e.variants.iter().all(|v| v.1.is_empty())).map(|e| (e.name.clone(), e.variants.iter().map(|v| v.0.clone()).collect())).collect();
    // `sent(speed, j, 200ms)` with a case that is not written out: the group
    // needs a function that picks one of its motors for it
    let mut by_value: Vec<String> = vec![];
    if !p.raw.is_empty() {
        let mut look = |e: &mut Expr| -> Res<()> {
            let EK::Call(to, args) = &e.kind else { return Ok(()) };
            if matches!(&to.kind, EK::Ident(n) if n == "sent") && args.len() > 2 {
                if let EK::Ident(m) = &args[0].1.kind {
                    by_value.push(m.clone());
                }
            }
            Ok(())
        };
        let mut no = |_: &str, _: Span| Ok(());
        for f in &mut p.funcs {
            in_block(&mut f.body, &mut look, &mut no)?;
        }
        for f in &mut p.tests {
            in_block(&mut f.body, &mut look, &mut no)?;
        }
        for m in &mut p.machines {
            for a in &mut m.actions {
                in_block(&mut a.body, &mut look, &mut no)?;
            }
        }
    }
    // from the last one back, so that the places of the others stay right
    let mut raw: Vec<(usize, Raw)> = std::mem::take(&mut p.raw);
    raw.reverse();
    raw.sort_by_key(|r| std::cmp::Reverse(r.0));
    let mut groups: Vec<Group> = vec![];
    for (place, r) in raw {
        let mut made = vec![];
        let (f, motor) = match &r {
            Raw::Motor { f, .. } => (f, true),
            Raw::Sensor { f, .. } => (f, false),
        };
        let by = &f.params[..f.params.len() - motor as usize];
        let which: Option<Vec<(String, String)>> = by
            .iter()
            .map(|q| match &q.ty {
                TyEx::Name(n, a, _) if a.is_empty() && plain.contains_key(n) && q.mode == Mode::Borrow => Some((q.name.clone(), n.clone())),
                _ => None,
            })
            .collect();
        let Some(by) = which else {
            match r {
                // a sensor that is asked with values
                Raw::Sensor { f, fresh } => sensor_funcs(f, fresh, &mut made),
                Raw::Motor { f, .. } => {
                    return err_hint("D003", f.span, "a motor takes one value and gives nothing back", "for example `motor fn set_speed(speed: Speed) when true off 0m/s`. One motor for each case of an enum has the enum first: `motor fn speed(j: Joint, v: Speed)`");
                }
            }
            p.funcs.splice(place..place, made);
            continue;
        };
        let cases: Vec<Vec<String>> = by.iter().map(|b| plain[&b.1].clone()).collect();
        let count: usize = cases.iter().map(Vec::len).product();
        if count == 0 || count > MOST {
            return err_hint("D095", f.span, format!("`{}` would be {count} {}", f.name, if motor { "motors" } else { "sensors" }), format!("a group has one for each case of its enums, and at most {MOST}"));
        }
        let mut family = Family { name: f.name.clone(), span: f.span, motor, by, cases: cases.clone(), members: vec![] };
        let mut which = vec![0; cases.len()];
        loop {
            let words: Vec<String> = which.iter().zip(&cases).map(|(k, c)| snake(&c[*k])).collect();
            family.members.push((format!("{}_{}", f.name, words.join("_")), which.clone()));
            let Some(k) = (0..which.len()).rev().find(|k| which[*k] + 1 < cases[*k].len()) else { break };
            which[k] += 1;
            which[k + 1..].fill(0);
        }
        // each one with its cases written where the rules say `j`
        let put = |e: &mut Expr, which: &[usize]| -> Res<()> {
            let mut shadow = |n: &str, span: Span| match family.by.iter().any(|b| b.0 == n) {
                true => err_hint("D095", span, format!("`{n}` says which of `{}` this is", family.name), "give this value another name"),
                false => Ok(()),
            };
            in_expr(
                e,
                &mut |e| {
                    if let EK::Ident(n) = &e.kind {
                        if let Some(k) = family.by.iter().position(|b| b.0 == *n) {
                            *e = case_of(&family.by[k].1, &cases[k][which[k]], e.span);
                        }
                    }
                    Ok(())
                },
                &mut shadow,
            )
        };
        for (name, which) in &family.members {
            match &r {
                Raw::Motor { f, off, whens, crash } => {
                    let (mut off, mut whens) = (off.clone(), whens.clone());
                    for e in off.iter_mut().chain(&mut whens) {
                        put(e, which)?;
                    }
                    let one = Func { name: name.clone(), params: vec![f.params.last().unwrap().clone()], ..f.clone() };
                    motor_funcs(one, off, whens, *crash, &mut made);
                }
                Raw::Sensor { f, fresh } => {
                    let mut fresh = fresh.clone();
                    if let Some(e) = &mut fresh {
                        put(e, which)?;
                    }
                    sensor_funcs(Func { name: name.clone(), params: vec![], ..f.clone() }, fresh, &mut made);
                }
            }
        }
        // and the ones that pick by a value: `speed(j, v)`
        let sp = f.span;
        let ident = |n: &str| at(EK::Ident(n.to_string()), sp);
        let plain_sensor = matches!(&r, Raw::Sensor { fresh: None, .. });
        let pick = |suffix: &str, rest: &[Param], ret: TyEx, made: &mut Vec<Func>| {
            fn arms(family: &Family, cases: &[Vec<String>], k: usize, which: &mut Vec<usize>, sp: Span, leaf: &dyn Fn(&str) -> Expr) -> Expr {
                if k == cases.len() {
                    let member = &family.members.iter().find(|m| m.1 == *which).unwrap().0;
                    return leaf(member);
                }
                let mut all = vec![];
                for (i, c) in cases[k].iter().enumerate() {
                    which.push(i);
                    let inner = arms(family, cases, k + 1, which, sp, leaf);
                    which.pop();
                    let pat = Pat { kind: PK::Variant(Some(family.by[k].1.clone()), c.clone(), vec![]), span: sp };
                    all.push((pat, Block { stmts: vec![Stmt::Expr(inner)], span: sp }));
                }
                at(EK::Match(Box::new(at(EK::Ident(family.by[k].0.clone()), sp)), all), sp)
            }
            // sensors without `fresh` keep no reading, so none of theirs comes late
            let pass: Vec<(bool, Expr)> = rest.iter().map(|q| (false, if q.name == "late" && plain_sensor { at(EK::Qty(0.0, crate::parser::SECONDS), sp) } else { ident(&q.name) })).collect();
            let leaf = |member: &str| at(EK::Call(Box::new(ident(&format!("{member}{suffix}"))), pass.clone()), sp);
            let body = arms(&family, &cases, 0, &mut vec![], sp, &leaf);
            let mut params = f.params[..family.by.len()].to_vec();
            params.extend(rest.iter().cloned());
            made.push(Func { name: format!("{}{suffix}", f.name), params, ret, body: Block { stmts: vec![Stmt::Expr(body)], span: sp }, ext: false, role: Role::Plain, ..f.clone() });
        };
        let mut has_off = false;
        match &r {
            Raw::Motor { f, off, .. } => {
                let value = f.params.last().unwrap().clone();
                pick("", &[value.clone()], TyEx::Name("bool".into(), vec![], sp), &mut made);
                if off.is_some() {
                    pick("'sent", &[], value.ty.clone(), &mut made);
                }
                if off.is_some() && by_value.contains(&f.name) {
                    let ago = Param { name: "ago".into(), mode: Mode::Borrow, ty: TyEx::Qty(crate::parser::SECONDS), span: sp };
                    pick("'past", &[ago], TyEx::Opt(Box::new(value.ty.clone())), &mut made);
                }
                pick("'all", &[], TyEx::List(Box::new(value.ty.clone())), &mut made);
                has_off = off.is_some();
            }
            Raw::Sensor { f, fresh } => {
                pick("", &[], f.ret.clone(), &mut made);
                if !matches!(f.ret, TyEx::Unit) {
                    let reading = Param { name: "reading".into(), mode: Mode::Borrow, ty: f.ret.clone(), span: sp };
                    let after = Param { name: "after".into(), mode: Mode::Borrow, ty: TyEx::Qty(crate::parser::SECONDS), span: sp };
                    let late = Param { name: "late".into(), ..after.clone() };
                    pick("'given", &[reading, after, late], TyEx::Unit, &mut made);
                }
                if fresh.is_some() {
                    pick("'age", &[], TyEx::Opt(Box::new(TyEx::Qty(crate::parser::SECONDS))), &mut made);
                }
            }
        }
        p.funcs.splice(place..place, made);
        groups.push(Group { family, cases, off: has_off || matches!(&r, Raw::Sensor { fresh: Some(_), .. }) });
    }
    groups.reverse();
    if groups.is_empty() {
        return Ok(());
    }
    // a name can be taken once
    for g in &groups {
        for (m, _) in &g.family.members {
            if let Some(other) = p.funcs.iter().find(|f| f.name == *m && f.span != g.family.span) {
                return err_hint("D005", other.span, format!("`{m}` is one of `{}`", g.family.name), "give this one another name");
            }
        }
    }
    let by_name: HashMap<&str, &Group> = groups.iter().map(|g| (g.family.name.as_str(), g)).collect();
    // the rate of a `changing by` is a function with the sensor in its name
    let mut renamed: Vec<(String, String, String)> = vec![];
    let mut send = |e: &mut Expr, in_test: bool| -> Res<()> {
        let span = e.span;
        let EK::Call(to, args) = &mut e.kind else { return Ok(()) };
        let EK::Ident(name) = &mut to.kind else { return Ok(()) };
        if name == "sent" || name == "all_sent" || name == "age" {
            let Some(EK::Ident(m)) = args.first().map(|a| &a.1.kind) else { return Ok(()) };
            let Some(g) = by_name.get(m.as_str()).filter(|g| g.family.motor == (name != "age")) else { return Ok(()) };
            let (m, n) = (m.clone(), g.family.by.len());
            if name == "sent" && g.off && args.len() == n + 2 {
                // with a time after it: what that motor had so long ago
                if let Some(member) = g.named(&args[1..]) {
                    let ago = args.pop().unwrap();
                    *args = vec![(false, at(EK::Ident(member.to_string()), args[0].1.span)), ago];
                    return Ok(());
                }
                *name = format!("{m}'past");
                args.remove(0);
                return Ok(());
            }
            if args.len() != n + 1 {
                let hint = format!("say which one after its name: `{name}({m}, {})`", g.family.by.iter().zip(&g.cases).map(|(b, c)| format!("{}.{}", b.1, c[0])).collect::<Vec<_>>().join(", "));
                return err_hint("D018", span, format!("`{m}` is {} {}", g.family.members.len(), if g.family.motor { "motors" } else { "sensors" }), hint);
            }
            if name == "age" && !g.off {
                return err_hint("D007", span, "`age` takes the name of a sensor with `fresh`", "it gives how long ago the reading that the sensor keeps was taken: `age(range_ahead)`");
            }
            if name == "sent" && !g.off {
                return err_hint("D007", span, "`sent` takes the name of a motor", "it gives the last value that the motor got: `sent(set_pump)`");
            }
            if let Some(member) = g.named(&args[1..]) {
                *args = vec![(false, at(EK::Ident(member.to_string()), args[0].1.span))];
                return Ok(());
            }
            if name == "all_sent" && !in_test {
                return err_hint("D061", span, "`all_sent` is for tests", "outside of a test nothing keeps what a motor got. `sent(set_pump)` is the last value");
            }
            *name = format!("{m}{}", match name.as_str() {
                "sent" => "'sent",
                "age" => "'age",
                _ => "'all",
            });
            args.remove(0);
            return Ok(());
        }
        let (base, suffix) = match name.split_once('\'') {
            Some((b, s)) => (b.to_string(), format!("'{s}")),
            None => (name.clone(), String::new()),
        };
        let Some(g) = by_name.get(base.as_str()) else { return Ok(()) };
        let n = g.family.by.len();
        if suffix == "'changing" {
            // `given angle(Joint.Pan) = 0rad changing by ...`: the cases, the reading and which rate
            let Some(member) = g.named(args).filter(|_| args.len() == n + 2) else {
                return err_hint("D003", span, format!("say which of `{base}` changes, with its case"), format!("as in `given {base}({}) = ... changing by ...`", g.family.by.iter().zip(&g.cases).map(|(b, c)| format!("{}.{}", b.1, c[0])).collect::<Vec<_>>().join(", ")));
            };
            if let Some(EK::Int(which)) = args.last().map(|a| &a.1.kind) {
                let rate = format!("'rate'{}_{}", which >> 32, which & 0xffff_ffff);
                renamed.push((format!("{base}{rate}"), format!("{member}{rate}"), member.to_string()));
            }
            *name = format!("{member}{suffix}");
            args.drain(..n);
            return Ok(());
        }
        if args.len() >= n {
            if let Some(member) = g.named(args) {
                *name = format!("{member}{suffix}");
                args.drain(..n);
            }
        }
        Ok(())
    };
    let mut no = |_: &str, _: Span| Ok(());
    for f in &mut p.funcs {
        in_block(&mut f.body, &mut |e| send(e, false), &mut no)?;
    }
    for f in &mut p.tests {
        in_block(&mut f.body, &mut |e| send(e, true), &mut no)?;
    }
    for m in &mut p.machines {
        for x in &mut m.fields {
            in_expr(&mut x.2, &mut |e| send(e, false), &mut no)?;
        }
        for a in &mut m.actions {
            if let Some(g) = &mut a.guard {
                in_expr(g, &mut |e| send(e, false), &mut no)?;
            }
            in_block(&mut a.body, &mut |e| send(e, false), &mut no)?;
        }
        for n in &mut m.nevers {
            in_expr(&mut n.0, &mut |e| send(e, false), &mut no)?;
        }
    }
    for (old, new, member) in renamed {
        let Some(f) = p.funcs.iter_mut().find(|f| f.name == old) else { continue };
        let reading = |t: &mut TyEx| {
            if let TyEx::Name(n, ..) = t {
                if n.ends_with("'reading") {
                    *n = format!("{member}'reading");
                }
            }
        };
        f.name = new;
        f.params.iter_mut().for_each(|q| reading(&mut q.ty));
        reading(&mut f.ret);
    }
    p.families.extend(groups.into_iter().map(|g| g.family));
    Ok(())
}
