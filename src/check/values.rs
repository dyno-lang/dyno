//! Functions as values: `fn(x) { x * 2 }`, a named function without its
//! brackets, and the calls that go through them.
//!
//! A call through a value can't be followed to one function. It may reach
//! every function that became a value of the same type anywhere in the
//! program, so every check that follows calls takes all of them.

use super::*;

/// What a list can do with a function. They are written in Dyno below, and
/// checked like any generic function, once for every type they are used with.
pub(super) const LIST_FNS: &[&str] = &["map", "filter", "any", "all", "find", "sort_by"];

const LISTS: &str = "
fn map<T, U>(xs: [T], f: fn(T) -> U) -> [U] {
    var out: [U] = []
    out.reserve(xs.len)
    for x in xs {
        out.push(f(x))
    }
    out
}

fn filter<T>(xs: [T], f: fn(T) -> bool) -> [T] {
    var out: [T] = []
    for x in xs {
        if f(x) {
            out.push(x.copy())
        }
    }
    out
}

fn any<T>(xs: [T], f: fn(T) -> bool) -> bool {
    for x in xs {
        if f(x) {
            return true
        }
    }
    false
}

fn all<T>(xs: [T], f: fn(T) -> bool) -> bool {
    for x in xs {
        if !f(x) {
            return false
        }
    }
    true
}

fn find<T>(xs: [T], f: fn(T) -> bool) -> T? {
    for x in xs {
        if f(x) {
            return x.copy()
        }
    }
    none
}

fn sort_by<T>(mut xs: [T], before: fn(T, T) -> bool) {
    let n = xs.len
    if n < 2 {
        return
    }
    // `from[i]` is the item that belongs at place `i`. Runs of twice the
    // width are merged until one run is left. An item of the right run only
    // goes first if it is before the left one, so equal items keep their order.
    var from: [int] = []
    from.reserve(n)
    for i in 0..n {
        from.push(i)
    }
    var into: [int] = [0; n]
    var width = 1
    for pass in 0..64 {
        if width >= n {
            break
        }
        var lo = 0
        for run in 0..n {
            if lo >= n {
                break
            }
            var mid = lo + width
            if mid > n {
                mid = n
            }
            var hi = mid + width
            if hi > n {
                hi = n
            }
            var a = lo
            var b = mid
            for k in lo..hi {
                var left = a < mid
                if left && b < hi {
                    left = !before(xs[from[b]], xs[from[a]])
                }
                if left {
                    into[k] = from[a]
                    a += 1
                } else {
                    into[k] = from[b]
                    b += 1
                }
            }
            lo = hi
        }
        let done = from
        from = into
        into = done
        width = width * 2
    }
    // every item goes to its place with swaps, one ring of places at a time
    for i in 0..n {
        var at = i
        for step in 0..n {
            let next = from[at]
            from[at] = at
            if next == i {
                break
            }
            xs.swap(at, next)
            at = next
        }
    }
}
";

/// The function around an anonymous one, while the inner one is checked.
pub(super) struct Outer {
    pub cx: Ctx,
    pub cur: usize,
    pub of: Vec<Option<usize>>,
}

impl Checker {
    /// Adds the list helpers. Their names end in `'list`, which nobody can type.
    pub(super) fn list_fns(&mut self) {
        let mut p = Program::default();
        let mut units = crate::parser::Units::default();
        let r = crate::parser::Parser::new(LISTS, 0, &mut units).and_then(|mut x| x.program(&mut p));
        if let Err(e) = r {
            unreachable!("the list helpers don't parse: {}", e.msg);
        }
        for mut f in p.funcs {
            f.name = format!("{}'list", f.name);
            self.funcs.insert(f.name.clone(), Rc::new(f));
        }
    }

    pub(super) fn is_list_fn(&self, i: usize) -> bool {
        self.insts[i].name.ends_with("'list") || self.insts[i].name.ends_with("'text")
    }

    /// The name of a function as an error says it. An anonymous one is shown
    /// with its parameters: `fn(a, b)`.
    pub fn title(&self, i: usize) -> String {
        let f = &self.insts[i];
        if f.anon {
            let v: Vec<&str> = f.params[f.held..].iter().map(|p| f.vars[p.0].name.as_str()).collect();
            return format!("fn({})", v.join(", "));
        }
        f.name.split('\'').next().unwrap().to_string()
    }

    /// The functions that a call through a value of this type may reach, and
    /// where each of them became a value.
    pub fn targets(&self, t: &Ty) -> &[(usize, Span)] {
        self.values.get(t).map_or(&[], |v| &v[..])
    }

    /// Says where a function became a value, for an error about a call that reaches it.
    pub(super) fn made_note(&self, g: usize, at: Span) -> String {
        format!("`{}` became a value at @{}:{}@, and a call through a value may reach every function of its type", self.title(g), at.file, at.lo)
    }

    /// The note for a call that reached `g` through a value, if it did.
    pub(super) fn via_note(&self, call: Span, g: usize) -> Option<String> {
        self.via.get(&(call, g)).map(|at| self.made_note(g, *at))
    }

    /// After every body is checked: a call through a value becomes a call to
    /// each function it may reach, for the checks that follow calls.
    pub(super) fn link_values(&mut self) {
        for i in 0..self.hang.len() {
            for (t, span, guarded, shared) in self.hang[i].through.clone() {
                for (g, at) in self.targets(&t).to_vec() {
                    self.via.insert((span, g), at);
                    if shared {
                        self.hang[i].shared.push((g, span));
                    }
                    if guarded {
                        self.hang[i].guarded.push((g, span));
                    } else {
                        self.hang[i].calls.push(g);
                    }
                }
            }
        }
    }

    /// Does a value of this type have a function value somewhere in it?
    pub fn holds_fn(&mut self, t: &Ty) -> bool {
        fn go(c: &mut Checker, t: &Ty, seen: &mut HashSet<Ty>) -> bool {
            match t {
                Ty::Fn(..) => true,
                Ty::List(x) | Ty::Array(x, _) => go(c, x, seen),
                Ty::Map(k, v) => go(c, k, seen) || go(c, v, seen),
                Ty::Named(..) => seen.insert(t.clone()) && c.parts(t).unwrap_or_default().iter().any(|p| go(c, p, seen)),
                _ => false,
            }
        }
        go(self, t, &mut HashSet::new())
    }

    fn no_values_here(&self, span: Span) -> Res<()> {
        if self.cx.machine.is_some() {
            return err_hint("D080", span, "a machine can't use function values yet", "every state of a machine is looked at before the program runs, and a function value can't be followed there. Call the function by its name");
        }
        if self.cx.ret.is_none() {
            return err("D008", span, "not allowed in a constant");
        }
        Ok(())
    }

    /// Is this a name from around the anonymous function that is being checked?
    pub(super) fn outside(&self, n: &str) -> bool {
        if !self.cx.anon {
            return false;
        }
        for o in self.outer.iter().rev() {
            if o.cx.scope.iter().any(|s| s.0 == n) || o.cx.held.iter().any(|h| h.0 == n) {
                return true;
            }
            if !o.cx.anon {
                break;
            }
        }
        false
    }

    /// A name from around the anonymous function that is being checked. The
    /// function gets its own copy of the value as a parameter in front of the
    /// ones it declares, and so does every anonymous function in between.
    pub(super) fn hold(&mut self, n: &str, span: Span) -> Res<Option<usize>> {
        if !self.cx.anon {
            return Ok(None);
        }
        let mut found = None;
        for (k, o) in self.outer.iter().enumerate().rev() {
            let here = o.cx.scope.iter().rev().find(|s| s.0 == n).map(|s| s.1);
            if let Some(v) = here.or_else(|| o.cx.held.iter().find(|h| h.0 == n).map(|h| h.1)) {
                found = Some((k, v));
                break;
            }
            if !o.cx.anon {
                break;
            }
        }
        let Some((k, mut v)) = found else { return Ok(None) };
        if let Some(s) = self.outer[k].cx.flow.moved.get(&v).copied() {
            let mut d = diag("D040", span, format!("`{n}` was given away earlier"));
            let ty = self.outer[k].cx.vars[v].ty.clone();
            d.hint = Some(self.gone_hint(n, &ty));
            d.notes.push(format!("given away at @{}@", s.lo));
            return Err(d);
        }
        let ty = self.outer[k].cx.vars[v].ty.clone();
        let ptr = !self.by_value(&ty);
        let mut no = self.outer[k].of.get(v).copied().flatten();
        for j in k + 1..=self.outer.len() {
            let last = j == self.outer.len();
            let cx = if last { &mut self.cx } else { &mut self.outer[j].cx };
            let i = cx.vars.len();
            cx.vars.push(Var { name: n.replace('\'', "_"), ty: ty.clone(), mutable: false, ptr, owned: false, moved: false });
            cx.held.push((n.to_string(), i, v));
            if last {
                no = self.saw_held(i, no);
            } else {
                let of = &mut self.outer[j].of;
                of.resize(i + 1, None);
                of[i] = no;
            }
            v = i;
        }
        Ok(Some(v))
    }

    /// What is known about an anonymous function from the type that is wanted where it stands.
    pub(super) fn fn_hint(h: H) -> Option<(Vec<Option<Ty>>, Ty)> {
        let H::Ty(t) = h else { return None };
        let t = t.as_option().or(t.as_result().map(|r| r.0)).unwrap_or(t);
        match t {
            Ty::Fn(a, r) => Some((a.iter().cloned().map(Some).collect(), (**r).clone())),
            _ => None,
        }
    }

    /// `fn(x) { x * 2 }`. `takes` and `gives` are the types that are known from
    /// where it stands; the rest has to be written, and the result can be read
    /// off the body.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lambda(&mut self, params: &[(String, Option<TyEx>, Span)], ret: &Option<TyEx>, body: &Block, takes: Option<&[Option<Ty>]>, gives: Option<&Ty>, span: Span) -> Res<TE> {
        self.no_values_here(span)?;
        let sub = self.cx.subst.clone();
        if let Some(t) = takes {
            if t.len() != params.len() {
                let s = |n: usize| if n == 1 { "" } else { "s" };
                return err("D018", span, format!("this function takes {} value{}, and one that takes {} is wanted here", params.len(), s(params.len()), t.len()));
            }
        }
        let mut tys = vec![];
        for (k, (n, t, s)) in params.iter().enumerate() {
            let known = takes.and_then(|t| t[k].clone());
            let ty = match (t, known) {
                (Some(t), known) => {
                    let t = self.ty(t, &sub)?;
                    match known {
                        Some(k) if k != t => return err("D010", *s, format!("`{n}` is a `{k}` here, and it is declared as `{t}`")),
                        _ => t,
                    }
                }
                (None, Some(k)) => k,
                (None, None) => {
                    return err_hint("D077", *s, format!("can't tell the type of `{n}`"), format!("write it: `fn({n}: int) {{ ... }}`. It is only left out where the function is passed or kept as a type that is written"))
                }
            };
            tys.push(ty);
        }
        let gives = match ret {
            Some(t) => Some(self.ty(t, &sub)?),
            None => gives.cloned(),
        };
        let i = self.insts.len();
        self.insts.push(FnInst { name: "fn".into(), args: vec![], params: vec![], ret: Ty::Unit, vars: vec![], body: HB::default(), test: false, ext: false, role: Role::Plain, held: 0, anon: true });
        self.hang.push(Hang::default());
        let cx = Ctx {
            ret: Some(gives.clone().unwrap_or(Ty::Unit)),
            open_ret: gives.is_none(),
            subst: sub,
            is_test: self.cx.is_test,
            anon: true,
            takes: params.len(),
            ..Ctx::default()
        };
        let of = self.saw_inner();
        self.outer.push(Outer { cx: std::mem::replace(&mut self.cx, cx), cur: std::mem::replace(&mut self.cur, i), of });
        let r = self.lambda_body(params, &tys, body, &gives);
        let o = self.outer.pop().unwrap();
        let mut cx = std::mem::replace(&mut self.cx, o.cx);
        self.cur = o.cur;
        self.saw_outer(o.of);
        let (b, ret) = r?;
        // its own copies of what it uses from around it, made here
        let held = std::mem::take(&mut cx.held);
        let mut copies = vec![];
        for (n, _, out) in &held {
            let t = self.cx.vars[*out].ty.clone();
            self.no_copy(&t, span, Some(n))?;
            let e = te(E::Var(*out), t.clone(), span);
            copies.push(if self.needs_drop(&t) { te(E::Copy(Box::new(e)), t, span) } else { e });
        }
        let f = &mut self.insts[i];
        f.params = held.iter().map(|h| (h.1, Mode::Borrow)).chain((0..params.len()).map(|v| (v, Mode::Borrow))).collect();
        f.held = held.len();
        f.ret = ret.clone();
        f.vars = std::mem::take(&mut cx.vars);
        f.body = b;
        let t = Ty::Fn(tys.into(), Rc::new(ret));
        self.values.entry(t.clone()).or_default().push((i, span));
        Ok(te(E::Closure(i, copies), t, span))
    }

    fn lambda_body(&mut self, params: &[(String, Option<TyEx>, Span)], tys: &[Ty], body: &Block, gives: &Option<Ty>) -> Res<(HB, Ty)> {
        for ((n, _, s), t) in params.iter().zip(tys) {
            if *t == Ty::Unit {
                return err("D014", *s, format!("`{n}` would hold no value"));
            }
            self.saw_next(*s);
            let ptr = !self.by_value(t);
            self.add_var(n, t.clone(), false, ptr, false);
        }
        match gives {
            Some(Ty::Unit) => Ok((self.block(body, H::Discard)?.0, Ty::Unit)),
            Some(g) => Ok((self.block(body, H::Ty(g))?.0, g.clone())),
            None => {
                let (b, t) = self.block(body, H::None)?;
                Ok((b, if t == Ty::Never { Ty::Unit } else { t }))
            }
        }
    }

    /// `return`, `?` and `fail` need to know what the function gives.
    pub(super) fn needs_ret(&self, what: &str, span: Span) -> Res<()> {
        if self.cx.open_ret {
            return err_hint("D077", span, format!("{what} needs to know what this function gives back"), "write it behind the parameters: `fn(x) -> int { ... }`");
        }
        Ok(())
    }

    /// How a call to this function is written inside an anonymous one.
    fn wrapped(f: &Func) -> String {
        let (name, method) = match f.name.split_once('.') {
            Some((_, m)) => (m, true),
            None => (f.name.as_str(), false),
        };
        let ps: Vec<&str> = f.params.iter().map(|p| p.name.as_str()).collect();
        let ps: Vec<&str> = ps.iter().map(|p| if *p == "self" { "it" } else { p }).collect();
        if method {
            return format!("fn({}) {{ {}.{name}({}) }}", ps.join(", "), ps[0], ps[1..].join(", "));
        }
        format!("fn({}) {{ {name}({}) }}", ps.join(", "), ps.join(", "))
    }

    /// Why a function can't be a value by its name, if it can't.
    pub(super) fn not_a_value(&self, f: &Func, shown: &str, span: Span) -> Res<()> {
        let wrap = format!("wrap the call, which keeps it in sight of every check: `{}`", Self::wrapped(f));
        let what = match f.role {
            // the function a program calls for a motor is a plain one that looks at the rule first
            _ if self.funcs.contains_key(&format!("{}'run", f.name)) => "a motor",
            Role::Motor(..) => "a motor",
            Role::Sensor(_) => "a sensor",
            Role::Export => "an `export fn`",
            _ if f.ext => "an `extern fn`",
            _ if f.name.contains('.') => "a method",
            _ => "",
        };
        if !what.is_empty() {
            return err_hint("D076", span, format!("`{shown}` is {what}, so it can't be a value by its name"), wrap);
        }
        if let Some(p) = f.params.iter().find(|p| p.mode != Mode::Borrow) {
            let (word, fix) = match p.mode {
                Mode::Mut => ("mut", format!("a function value only looks at what it gets. Write one that gives the new value back: `fn({0}) {{ ... }}`", p.name)),
                _ => ("own", format!("a function value only looks at what it gets. Wrap the call and pass a copy: `fn({0}) {{ {1}({0}.copy()) }}`", p.name, f.name)),
            };
            return err_hint("D076", span, format!("`{shown}` takes `{word} {}`, so it can't be a function value yet", p.name), fix);
        }
        Ok(())
    }

    /// A function by its name, without brackets: `let f = double`.
    pub(super) fn fn_value(&mut self, f: &Rc<Func>, h: H, span: Span) -> Res<TE> {
        self.no_values_here(span)?;
        self.not_a_value(f, &f.name, span)?;
        let mut map = Subst::new();
        if !f.generics.is_empty() {
            // the types come from where it is used
            if let Some((takes, gives)) = Self::fn_hint(h) {
                if takes.len() == f.params.len() {
                    for (p, t) in f.params.iter().zip(&takes) {
                        unify(&p.ty, t.as_ref().unwrap(), &f.generics, &mut map);
                    }
                    unify(&f.ret, &gives, &f.generics, &mut map);
                }
            }
            if let Some(g) = f.generics.iter().find(|g| !map.contains_key(*g)) {
                return err_hint("D016", span, format!("can't tell what `{g}` is in `{}`", f.name), format!("say the type where the function is kept: `let f: fn(int) -> int = {}`", f.name));
            }
        }
        let targs: Vec<Ty> = f.generics.iter().map(|g| map[g].clone()).collect();
        let i = self.instance(f, targs, false)?;
        self.saw_call(f, span);
        let inst = &self.insts[i];
        let takes: Vec<Ty> = inst.params.iter().map(|p| inst.vars[p.0].ty.clone()).collect();
        let t = Ty::Fn(takes.into(), Rc::new(inst.ret.clone()));
        // once is enough, however often it is used: the first place is the one an error shows
        let known = self.values.entry(t.clone()).or_default();
        if !known.iter().any(|v| v.0 == i) {
            known.push((i, span));
        }
        Ok(te(E::Closure(i, vec![]), t, span))
    }

    /// A call through a value: `f(3)`.
    pub(super) fn call_value(&mut self, f: TE, args: &[(bool, Expr)], span: Span) -> Res<TE> {
        let Ty::Fn(takes, gives) = f.ty.clone() else {
            let mut d = diag("D019", f.span, format!("this is a `{}`, not a function", f.ty));
            let inner = f.ty.as_option().or(f.ty.as_result().map(|r| r.0));
            if matches!(inner, Some(Ty::Fn(..))) {
                d.hint = Some("take the function out first with `else` or `if let`".into());
            }
            return Err(d);
        };
        self.no_values_here(span)?;
        if args.len() != takes.len() {
            let s = |n: usize| if n == 1 { "" } else { "s" };
            return err_hint("D018", span, format!("this function takes {} value{}, found {}", takes.len(), s(takes.len()), args.len()), format!("it is a `{}`", f.ty));
        }
        let mark = self.cx.frozen.len();
        if let (Some((r, p)), true) = (root(&f), is_place(&f)) {
            self.cx.frozen.push((r, p, "it is being called in the same expression"));
        }
        let mut out = vec![];
        for (t, (m, a)) in takes.iter().zip(args) {
            if *m {
                return err_hint("D043", a.span, "a function value doesn't change what it gets, so leave out `mut`", "it gives the new value back as its result");
            }
            let v = self.check(a, H::Ty(t))?;
            let v = self.coerce(v, t)?;
            if is_place(&v) && !self.is_scalar(&v.ty) {
                if let Some((r, p)) = root(&v) {
                    self.cx.frozen.push((r, p, "it is already used in this call"));
                }
            }
            out.push(v);
        }
        self.cx.frozen.truncate(mark);
        let (guarded, shared) = (self.cx.within > 0, self.cx.par.is_some());
        self.hang[self.cur].through.push((f.ty.clone(), span, guarded, shared));
        Ok(te(E::CallValue(Box::new(f), out), (*gives).clone(), span))
    }

    /// An anonymous function as an argument, where the parameter is a function
    /// type that still has open parts: `each(xs, fn(x) { x * 2 })` with
    /// `f: fn(T) -> U`. What is known is given to it, and the rest is read off it.
    pub(super) fn lambda_arg(&mut self, a: &Expr, t: &TyEx, generics: &[String], map: &mut Subst) -> Res<Option<TE>> {
        let (TyEx::Fn(ps, r), EK::Lambda(params, ret, body)) = (t, &a.kind) else { return Ok(None) };
        let mut takes = vec![];
        for p in ps {
            takes.push(if open(p, generics, map) { None } else { Some(self.ty(p, map)?) });
        }
        let gives = if open(r, generics, map) { None } else { Some(self.ty(r, map)?) };
        let v = self.lambda(params, ret, body, Some(&takes), gives.as_ref(), a.span);
        self.saw(a, &v);
        let v = v?;
        unify(t, &v.ty, generics, map);
        Ok(Some(v))
    }
}
