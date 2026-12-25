//! Frames, and the points, vectors and ways between them. To the rest of the
//! compiler these are structs of numbers. Their arithmetic is written out here,
//! one number at a time, so the C code needs nothing new.

use super::*;

const M: Dim = Dim([1, 0, 0, 0, 0, 0]);
const RAD: Dim = Dim([0, 0, 0, 0, 0, 1]);
const AXES: [&str; 3] = ["x", "y", "z"];

pub enum Framed {
    /// `m/s in Base`: the unit and the frame
    Vector(Ty, Rc<str>),
    Point(Rc<str>),
    /// `Camera to Base`
    Way(Rc<str>, Rc<str>),
}
use Framed::*;

pub fn framed(t: &Ty) -> Option<Framed> {
    let Ty::Named(n, a) = t else { return None };
    let frame = |t: &Ty| match t {
        Ty::Named(f, _) => f.clone(),
        _ => "".into(),
    };
    match (&**n, &a[..]) {
        ("vector", [u, f]) => Some(Vector(u.clone(), frame(f))),
        ("point", [f]) => Some(Point(frame(f))),
        ("pose", [a, b]) => Some(Way(frame(a), frame(b))),
        _ => None,
    }
}

/// The frame that a point or a vector is in.
pub fn place(t: &Ty) -> Option<Rc<str>> {
    match framed(t)? {
        Vector(_, f) | Point(f) => Some(f),
        Way(..) => None,
    }
}

fn frame(f: &str) -> Ty {
    Ty::Named(f.into(), [].into())
}
fn vector(u: Ty, f: &str) -> Ty {
    Ty::Named("vector".into(), [u, frame(f)].into())
}
fn point(f: &str) -> Ty {
    Ty::Named("point".into(), [frame(f)].into())
}
fn way(a: &str, b: &str) -> Ty {
    Ty::Named("pose".into(), [frame(a), frame(b)].into())
}

/// The structs behind them. A way keeps its turn as nine numbers, row by row, and
/// then its shift. Their names start with a small letter, so no program can
/// declare one.
pub fn structs() -> Vec<Struct> {
    let sp = Span::default();
    let (m, plain) = (TyEx::Qty(M), TyEx::Qty(Dim::default()));
    let axes = |t: &TyEx| AXES.iter().map(|a| (a.to_string(), t.clone(), sp)).collect::<Vec<_>>();
    let mk = |name: &str, generics: &[&str], fields| Struct {
        name: name.into(),
        generics: generics.iter().map(|g| g.to_string()).collect(),
        fields,
        span: sp,
        machine: false,
        columns: false,
    };
    let mut turn = vec![];
    for row in AXES {
        for col in AXES {
            turn.push((format!("{row}{col}"), plain.clone(), sp));
        }
    }
    turn.extend(axes(&m));
    vec![mk("vector", &["U", "F"], axes(&TyEx::Name("U".into(), vec![], sp))), mk("point", &["F"], axes(&m)), mk("pose", &["A", "B"], turn)]
}

/// What a constant is worth: a number, or the numbers of a point, a vector or a way.
#[derive(Clone)]
enum Worth {
    Num(f64),
    All(Vec<f64>, Vec<String>),
}

fn worth(e: &TE, known: &mut HashMap<usize, Worth>) -> Option<Worth> {
    let num = |e: &TE, known: &mut HashMap<usize, Worth>| match worth(e, known)? {
        Worth::Num(v) => Some(v),
        _ => None,
    };
    Some(match &e.kind {
        E::Float(v) => Worth::Num(*v),
        E::Var(v) => known.get(v)?.clone(),
        E::Retag(x) => worth(x, known)?,
        E::Neg(x) => Worth::Num(-num(x, known)?),
        E::Bin(op, a, b) => {
            let (a, b) = (num(a, known)?, num(b, known)?);
            Worth::Num(match *op {
                "+" => a + b,
                "-" => a - b,
                "*" => a * b,
                "/" => a / b,
                "to" => crate::units::to(a, b),
                _ => return None,
            })
        }
        E::Prim(f, v) if v.len() == 1 => {
            let x = num(&v[0], known)?;
            Worth::Num(match *f {
                "sin" => x.sin(),
                "cos" => x.cos(),
                "sqrt" => x.sqrt(),
                _ => return None,
            })
        }
        E::Prim("turn_scale", v) if v.len() == 4 => {
            let q = v.iter().map(|x| num(x, known)).collect::<Option<Vec<_>>>()?;
            let n: f64 = q.iter().map(|x| x * x).sum();
            if !(n > 0.98 * 0.98 && n < 1.02 * 1.02) {
                return None;
            }
            Worth::Num(2.0 / n)
        }
        E::Field(x, n) => match worth(x, known)? {
            Worth::All(v, names) => Worth::Num(v[names.iter().position(|f| f == n)?]),
            _ => return None,
        },
        E::New(fields) => {
            let v = fields.iter().map(|f| num(&f.1, known)).collect::<Option<Vec<_>>>()?;
            Worth::All(v, fields.iter().map(|f| f.0.clone()).collect())
        }
        E::Block(b) => {
            for s in &b.stmts {
                let HS::Let(v, x) = s else { return None };
                let x = worth(x, known)?;
                known.insert(*v, x);
            }
            worth(b.tail.as_ref()?, known)?
        }
        _ => return None,
    })
}

fn many(n: usize) -> String {
    format!("{n} value{}", if n == 1 { "" } else { "s" })
}

impl Checker {
    /// The frame that a name stands for, unless a variable has that name.
    pub(super) fn frame_name(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            EK::Ident(n) if self.lookup(n).is_none() && self.frames.contains_key(n) => Some(n.clone()),
            _ => None,
        }
    }

    /// `m/s in Base`, `point in Base` and `Camera to Base`, as the parser hands them over.
    pub(super) fn frame_type(&mut self, n: &str, args: &[TyEx], sub: &Subst, span: Span) -> Res<Ty> {
        let known = |c: &Self, t: &TyEx| match t {
            TyEx::Name(f, a, _) if a.is_empty() && c.frames.contains_key(f) => Ok(frame(f)),
            TyEx::Name(f, _, s) if c.structs.contains_key(f) || c.enums.contains_key(f) || c.ranges.contains_key(f) || !f.starts_with(|l: char| l.is_ascii_uppercase()) => {
                err_hint("D062", *s, format!("`{f}` is not a frame"), "a frame is a name of its own, declared at the top of the file: `frame Base`")
            }
            TyEx::Name(f, _, s) => err_hint("D062", *s, format!("`{f}` is not a frame"), format!("declare it at the top of the file: `frame {f}`")),
            _ => err("D062", span, "a frame has a name, such as `Base`"),
        };
        match (n, args) {
            ("point", [f]) => Ok(Ty::Named("point".into(), [known(self, f)?].into())),
            ("pose", [a, b]) => Ok(Ty::Named("pose".into(), [known(self, a)?, known(self, b)?].into())),
            ("vector", [u, f]) => {
                let f = known(self, f)?;
                let u = self.ty(u, sub)?;
                if !matches!(u, Ty::F64 | Ty::Qty(_)) {
                    return err_hint("D062", span, format!("a vector is made of measurements or `float`s, not of `{u}`"), "write its unit before `in`, as in `m/s in Base`, or `point` for a place");
                }
                Ok(Ty::Named("vector".into(), [u, f].into()))
            }
            _ => err("D062", span, "a frame has a name, such as `Base`"),
        }
    }

    /// A constant that is a point, a vector or a way, or a number made from
    /// them, worked out here. What it was made of may use variables that only
    /// exist while it is checked.
    pub(super) fn frame_const(&mut self, v: &TE) -> Option<E> {
        match worth(v, &mut HashMap::new())? {
            Worth::Num(x) if matches!(v.ty, Ty::F64 | Ty::Qty(_)) => Some(E::Float(x)),
            Worth::All(all, _) => {
                let fields = self.fields(&v.ty).ok()?;
                Some(E::New(fields.into_iter().zip(all).map(|((n, t), x)| (n, te(E::Float(x), t, v.span))).collect()))
            }
            _ => None,
        }
    }

    // ---- building blocks ----

    /// Keeps a value in a variable of its own, so that it is worked out once.
    fn once(&mut self, e: TE, pre: &mut Vec<HS>) -> TE {
        if let E::Var(_) = e.kind {
            return e;
        }
        let v = self.add_var("_", e.ty.clone(), false, false, false);
        let out = te(E::Var(v), e.ty.clone(), e.span);
        pre.push(HS::Let(v, e));
        out
    }

    fn wrap(pre: Vec<HS>, tail: TE) -> TE {
        if pre.is_empty() {
            return tail;
        }
        let (ty, span) = (tail.ty.clone(), tail.span);
        te(E::Block(HB { stmts: pre, tail: Some(Box::new(tail)) }), ty, span)
    }

    /// One number of a point, a vector or a way.
    fn part(&self, v: &TE, n: &str) -> TE {
        let t = match framed(&v.ty) {
            Some(Vector(u, _)) => u,
            Some(Way(..)) if n.len() == 2 => Ty::F64,
            _ => Ty::Qty(M),
        };
        te(E::Field(Box::new(v.clone()), n.into()), t, v.span)
    }

    /// Arithmetic on two numbers. The units were looked at before.
    fn num(&mut self, op: &'static str, a: TE, b: TE) -> TE {
        let span = a.span;
        self.apply(op, a, b, span).expect("the units fit")
    }

    fn sum(&mut self, parts: Vec<TE>) -> TE {
        let mut parts = parts.into_iter();
        let first = parts.next().unwrap();
        parts.fold(first, |s, p| self.num("+", s, p))
    }

    /// The same operation on x, y and z.
    fn each(&mut self, ty: Ty, span: Span, mut f: impl FnMut(&mut Self, &str) -> TE) -> TE {
        let fields = AXES.iter().map(|a| (a.to_string(), f(self, a))).collect();
        te(E::New(fields), ty, span)
    }

    fn one<'a>(&self, what: &str, args: &'a [(bool, Expr)], span: Span) -> Res<&'a Expr> {
        match args {
            [(false, x)] => Ok(x),
            [(true, x)] => err("D043", x.span, format!("`{what}` doesn't change this value, so leave out `mut`")),
            _ => err("D018", span, format!("`{what}` takes one value, found {}", args.len())),
        }
    }

    fn measures(&mut self, args: &[(bool, Expr)], want: &Ty) -> Res<Vec<TE>> {
        let mut out = vec![];
        for (changes, x) in args {
            if *changes {
                return err("D043", x.span, "this value isn't changed, so leave out `mut`");
            }
            let v = self.want(x, want)?;
            out.push(self.unrange(v));
        }
        Ok(out)
    }

    // ---- making them ----

    /// `Base.point(x, y, z)`, `Base.vec(x, y, z)` and `Camera.on(Base, ...)`.
    pub(super) fn frame_call(&mut self, f: &str, n: &str, args: &[(bool, Expr)], span: Span) -> Res<TE> {
        let m = Ty::Qty(M);
        match n {
            "point" => {
                if args.len() != 3 {
                    return err_hint("D018", span, format!("a point has three lengths, found {}", many(args.len())), format!("`{f}.point(x, y, z)`"));
                }
                let v = self.measures(args, &m)?;
                Ok(te(E::New(AXES.iter().map(|a| a.to_string()).zip(v).collect()), point(f), span))
            }
            "vec" => {
                if args.len() != 3 {
                    return err_hint("D018", span, format!("a vector has three numbers, found {}", many(args.len())), format!("`{f}.vec(x, y, z)`"));
                }
                if args[0].0 {
                    return err("D043", args[0].1.span, "this value isn't changed, so leave out `mut`");
                }
                let first = self.check(&args[0].1, H::None)?;
                let first = self.unrange(first);
                let u = first.ty.clone();
                if !matches!(u, Ty::F64 | Ty::Qty(_)) {
                    return err_hint("D062", first.span, format!("a vector is made of measurements or `float`s, found `{u}`"), "give the numbers a unit, as in `0.2m/s`, or write `1.0`");
                }
                let mut v = vec![first];
                v.extend(self.measures(&args[1..], &u)?);
                Ok(te(E::New(AXES.iter().map(|a| a.to_string()).zip(v).collect()), vector(u, f), span))
            }
            "on" => {
                let how = format!("`{f}.on(Base, x, y, z)`, and then roll, pitch and yaw if it is turned, or the turn as x, y, z, w");
                let Some(((_, first), rest)) = args.split_first() else {
                    return err_hint("D018", span, format!("what does `{f}` sit on, and where?"), how);
                };
                let Some(g) = self.frame_name(first) else {
                    return err_hint("D062", first.span, format!("this has to be the frame that `{f}` sits on"), how);
                };
                if g == f {
                    return err("D062", first.span, format!("`{f}` can't sit on itself"));
                }
                if ![3, 6, 7].contains(&rest.len()) {
                    return err_hint("D018", span, format!("`on` takes the place, or the place and the turn, found {}", many(rest.len())), how);
                }
                let shift = self.measures(&rest[..3], &m)?;
                let turn = if rest.len() == 7 {
                    let q = self.measures(&rest[3..], &Ty::F64)?;
                    self.turn_of_four(q, span)?
                } else if rest.len() == 6 {
                    let angles = self.measures(&rest[3..], &Ty::Qty(RAD))?;
                    self.turn(angles, span)
                } else {
                    (vec![], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0].map(|v| te(E::Float(v), Ty::F64, span)).to_vec())
                };
                let (pre, turn) = turn;
                let names = structs().pop().unwrap().fields.into_iter().map(|f| f.0);
                Ok(Self::wrap(pre, te(E::New(names.zip(turn.into_iter().chain(shift)).collect()), way(f, &g), span)))
            }
            _ => {
                let hint = match n {
                    "vector" => format!("a vector is made with `{f}.vec(x, y, z)`"),
                    "at" | "pt" | "pos" | "position" => format!("a place is made with `{f}.point(x, y, z)`"),
                    "to" | "in" | "from" => format!("the way to another frame is made from where this one sits: `{f}.on(Base, x, y, z)`"),
                    _ => "a frame has `point`, `vec` and `on`".into(),
                };
                err_hint("D017", span, format!("the frame `{f}` has nothing called `{n}`"), hint)
            }
        }
    }

    /// The nine numbers of a turn by roll, pitch and yaw, as a robot description
    /// has them: first about x, then about the y, then about the z of the frame
    /// it sits on.
    fn turn(&mut self, angles: Vec<TE>, span: Span) -> (Vec<HS>, Vec<TE>) {
        let mut pre = vec![];
        let mut of = |c: &mut Self, f: &'static str, a: &TE| c.once(te(E::Prim(f, vec![a.clone()]), Ty::F64, span), &mut pre);
        let (sr, cr) = (of(self, "sin", &angles[0]), of(self, "cos", &angles[0]));
        let (sp, cp) = (of(self, "sin", &angles[1]), of(self, "cos", &angles[1]));
        let (sy, cy) = (of(self, "sin", &angles[2]), of(self, "cos", &angles[2]));
        let mul = |c: &mut Self, v: &[&TE]| v[1..].iter().fold(v[0].clone(), |a, b| c.num("*", a, (*b).clone()));
        let two = |c: &mut Self, op: &'static str, a: &[&TE], b: &[&TE]| {
            let (a, b) = (mul(c, a), mul(c, b));
            c.num(op, a, b)
        };
        let out = vec![
            two(self, "*", &[&cy], &[&cp]),
            two(self, "-", &[&cy, &sp, &sr], &[&sy, &cr]),
            two(self, "+", &[&cy, &sp, &cr], &[&sy, &sr]),
            two(self, "*", &[&sy], &[&cp]),
            two(self, "+", &[&sy, &sp, &sr], &[&cy, &cr]),
            two(self, "-", &[&sy, &sp, &cr], &[&cy, &sr]),
            te(E::Neg(Box::new(sp.clone())), Ty::F64, span),
            two(self, "*", &[&cp], &[&sr]),
            two(self, "*", &[&cp], &[&cr]),
        ];
        (pre, out)
    }

    /// The nine numbers of a turn that is written as x, y, z and w, the way ROS
    /// and most libraries hand it out.
    fn turn_of_four(&mut self, q: Vec<TE>, span: Span) -> Res<(Vec<HS>, Vec<TE>)> {
        let fixed: Option<Vec<f64>> = q.iter().map(|x| fold(x).and_then(|c| if let Const::F(v) = c { Some(v) } else { None })).collect();
        if let Some(v) = fixed {
            let long = v.iter().map(|x| x * x).sum::<f64>().sqrt();
            if !(long > 0.98 && long < 1.02) {
                let hint = "the four numbers are x, y, z and w. No turn at all is `0.0, 0.0, 0.0, 1.0`";
                return err_hint("D062", span, format!("these four numbers are no turn: together they are {} long, and a turn is 1 long", (long * 1000.0).round() / 1000.0), hint);
            }
        }
        let mut pre = vec![];
        let q: Vec<TE> = q.into_iter().map(|x| self.once(x, &mut pre)).collect();
        let scale = self.once(te(E::Prim("turn_scale", q.clone()), Ty::F64, span), &mut pre);
        let (x, y, z, w) = (&q[0], &q[1], &q[2], &q[3]);
        let one = te(E::Float(1.0), Ty::F64, span);
        // s * (a * b + sign * c * d)
        let cell = |c: &mut Self, lead: bool, op: &'static str, a: &TE, b: &TE, k: &TE, d: &TE| {
            let (ab, kd) = (c.num("*", a.clone(), b.clone()), c.num("*", k.clone(), d.clone()));
            let both = c.num(op, ab, kd);
            let scaled = c.num("*", scale.clone(), both);
            if lead {
                c.num("-", one.clone(), scaled)
            } else {
                scaled
            }
        };
        let out = vec![
            cell(self, true, "+", y, y, z, z),
            cell(self, false, "-", x, y, z, w),
            cell(self, false, "+", x, z, y, w),
            cell(self, false, "+", x, y, z, w),
            cell(self, true, "+", x, x, z, z),
            cell(self, false, "-", y, z, x, w),
            cell(self, false, "-", x, z, y, w),
            cell(self, false, "+", y, z, x, w),
            cell(self, true, "+", x, x, y, y),
        ];
        Ok((pre, out))
    }

    // ---- arithmetic ----

    /// `+`, `-`, `*`, `/` and the comparisons, when a point or a vector is on one side.
    pub(super) fn frame_op(&mut self, op: &'static str, l: TE, r: TE, span: Span) -> Res<TE> {
        let (a, b) = (framed(&l.ty), framed(&r.ty));
        if let (Some(f), Some(g)) = (place(&l.ty), place(&r.ty)) {
            if f != g && matches!(op, "+" | "-" | "==" | "!=") {
                return err_hint(
                    "D063",
                    span,
                    format!("`{op}` needs both sides in the same frame: left is in `{f}`, right is in `{g}`"),
                    format!("take one side over first, with a `{g} to {f}`: `way.apply(...)`"),
                );
            }
        }
        if op == "==" || op == "!=" {
            if l.ty != r.ty {
                return err("D010", span, format!("`{op}` needs the same type on both sides: left is `{}`, right is `{}`", l.ty, r.ty));
            }
            return Ok(te(E::Bin(op, Box::new(l), Box::new(r)), Ty::Bool, span));
        }
        let scalar = |t: &Ty| matches!(t, Ty::F64 | Ty::Qty(_));
        let units = |u: &Ty, w: &Ty| {
            if u == w {
                return Ok(());
            }
            err("D011", span, format!("`{op}` needs the same unit on both sides: left is in `{u}`, right is in `{w}`"))
        };
        let moves = |u: &Ty| {
            if *u == Ty::Qty(M) {
                return Ok(());
            }
            err_hint("D011", span, format!("a point moves by a length, and this vector is in `{u}`"), "a speed times a time is a length: `p + v * 100ms`")
        };
        let out = match (op, &a, &b) {
            ("+" | "-", Some(Vector(u, f)), Some(Vector(w, _))) => {
                units(u, w)?;
                vector(u.clone(), f)
            }
            ("-", Some(Point(f)), Some(Point(_))) => vector(Ty::Qty(M), f),
            ("+" | "-", Some(Point(f)), Some(Vector(u, _))) | ("+", Some(Vector(u, _)), Some(Point(f))) => {
                moves(u)?;
                point(f)
            }
            ("+", Some(Point(_)), Some(Point(_))) => {
                return err_hint("D063", span, "two points can't be added", "the vector from one to the other is `b - a`");
            }
            ("*" | "/", Some(Vector(_, f)), None) if scalar(&r.ty) => {
                let mut pre = vec![];
                let (l, r) = (self.once(l, &mut pre), self.once(r, &mut pre));
                let x = self.part(&l, "x");
                let u = self.num(op, x, r.clone()).ty;
                let v = self.each(vector(u, f), span, |c, a| {
                    let x = c.part(&l, a);
                    c.num(op, x, r.clone())
                });
                return Ok(Self::wrap(pre, v));
            }
            ("*", None, Some(Vector(_, f))) if scalar(&l.ty) => {
                let mut pre = vec![];
                let (l, r) = (self.once(l, &mut pre), self.once(r, &mut pre));
                let x = self.part(&r, "x");
                let u = self.num(op, l.clone(), x).ty;
                let v = self.each(vector(u, f), span, |c, a| {
                    let x = c.part(&r, a);
                    c.num(op, l.clone(), x)
                });
                return Ok(Self::wrap(pre, v));
            }
            ("*", Some(Vector(..)), Some(Vector(..))) => {
                return err_hint("D063", span, "`*` between two vectors can mean two things", "write `a.dot(b)` or `a.cross(b)`");
            }
            ("*" | "/", Some(Vector(..)), None) | ("*", None, Some(Vector(..))) if matches!(l.ty, Ty::Int(_)) || matches!(r.ty, Ty::Int(_)) => {
                return err_hint("D010", span, format!("`{op}` can't mix `{}` and `{}`", l.ty, r.ty), "convert the whole number with `float(...)`");
            }
            ("*" | "/", Some(Point(_)), _) | ("*", _, Some(Point(_))) => {
                return err_hint("D063", span, "a point can't be made longer or shorter", "only a vector can. The vector between two points is `b - a`");
            }
            ("<" | ">" | "<=" | ">=", ..) => {
                return err_hint("D010", span, format!("`{op}` can't order a `{}`", l.ty), "compare how long two vectors are, `a.length < b.length`, or one of `x`, `y` and `z`");
            }
            _ => return err("D010", span, format!("`{op}` can't be used on `{}` and `{}`", l.ty, r.ty)),
        };
        let mut pre = vec![];
        let (l, r) = (self.once(l, &mut pre), self.once(r, &mut pre));
        let v = self.each(out, span, |c, a| {
            let (x, y) = (c.part(&l, a), c.part(&r, a));
            c.num(op, x, y)
        });
        Ok(Self::wrap(pre, v))
    }

    /// `-v`
    pub(super) fn frame_neg(&mut self, v: TE, span: Span) -> Res<TE> {
        let Some(Vector(u, _)) = framed(&v.ty) else {
            return err_hint("D063", span, format!("`-` can't turn a `{}` around", v.ty), "only a vector has a direction");
        };
        let mut pre = vec![];
        let v = self.once(v, &mut pre);
        let out = self.each(v.ty.clone(), span, |c, a| te(E::Neg(Box::new(c.part(&v, a))), u.clone(), span));
        Ok(Self::wrap(pre, out))
    }

    /// `v.length`, and the fields that a way keeps to itself. `None` for the plain
    /// fields `x`, `y` and `z`.
    pub(super) fn frame_field(&mut self, b: &TE, n: &str, span: Span) -> Option<Res<TE>> {
        match framed(&b.ty)? {
            Vector(u, _) if n == "length" => {
                let mut pre = vec![];
                let v = self.once(b.clone(), &mut pre);
                let squares = AXES
                    .iter()
                    .map(|a| {
                        let (x, y) = (self.part(&v, a), self.part(&v, a));
                        self.num("*", x, y)
                    })
                    .collect();
                let all = self.sum(squares);
                Some(Ok(Self::wrap(pre, te(E::Prim("sqrt", vec![all]), u, span))))
            }
            Vector(..) | Point(_) if AXES.contains(&n) => None,
            Vector(..) => Some(err_hint("D017", span, format!("`{}` has no field `{n}`", b.ty), match n {
                "len" | "norm" | "size" | "magnitude" | "abs" => "how long it is: `v.length`",
                _ => "it has `x`, `y`, `z` and `length`",
            })),
            Point(_) => Some(err_hint("D017", span, format!("`{}` has no field `{n}`", b.ty), match n {
                "length" | "len" | "norm" => "a point has no length. How far two points are apart is `(a - b).length`",
                _ => "it has `x`, `y` and `z`",
            })),
            Way(..) => Some(err_hint("D017", span, format!("`{}` has no field `{n}`", b.ty), "it has `apply`, `then` and `back`")),
        }
    }

    /// `a.dot(b)`, `a.cross(b)`, and what a way can do: `apply`, `then`, `back`.
    pub(super) fn frame_method(&mut self, recv: TE, n: &str, args: &[(bool, Expr)], span: Span) -> Res<TE> {
        let ty = recv.ty.clone();
        let none = |hint: &str| err_hint("D017", span, format!("`{ty}` has no method `{n}`"), hint);
        match (framed(&ty).unwrap(), n) {
            (Vector(u, f), "dot" | "cross") => {
                let x = self.one(n, args, span)?;
                let other = self.check(x, H::None)?;
                let Some(Vector(w, g)) = framed(&other.ty) else {
                    return err("D010", other.span, format!("`{n}` takes another vector, found `{}`", other.ty));
                };
                if f != g {
                    return err_hint(
                        "D063",
                        span,
                        format!("`{n}` needs both vectors in the same frame: this one is in `{f}`, the other in `{g}`"),
                        format!("take one over first, with a `{g} to {f}`: `way.apply(...)`"),
                    );
                }
                let _ = (u, w);
                let mut pre = vec![];
                let (a, b) = (self.once(recv, &mut pre), self.once(other, &mut pre));
                let times = |c: &mut Self, i: &str, j: &str| {
                    let (x, y) = (c.part(&a, i), c.part(&b, j));
                    c.num("*", x, y)
                };
                if n == "dot" {
                    let parts = AXES.iter().map(|i| times(self, i, i)).collect();
                    return Ok(Self::wrap(pre, self.sum(parts)));
                }
                let mut fields = vec![];
                for (i, j, k) in [("x", "y", "z"), ("y", "z", "x"), ("z", "x", "y")] {
                    let (p, q) = (times(self, j, k), times(self, k, j));
                    fields.push((i.to_string(), self.num("-", p, q)));
                }
                let out = vector(fields[0].1.ty.clone(), &f);
                Ok(Self::wrap(pre, te(E::New(fields), out, span)))
            }
            (Vector(_, f), _) => none(&match n {
                "length" | "len" | "norm" | "magnitude" => "how long it is has no brackets: `v.length`".to_string(),
                "normalize" | "normalized" | "unit" | "direction" => format!("its direction is `v / v.length`, a `float in {f}`"),
                _ => "it has `dot` and `cross`, and `length` without brackets".to_string(),
            }),
            (Point(_), _) => none(match n {
                "dist" | "distance" | "distance_to" => "how far two points are apart is `(a - b).length`",
                _ => "it has `x`, `y` and `z`, and `b - a` is the vector from `a` to `b`",
            }),
            (Way(from, to), "back") => {
                if !args.is_empty() {
                    return err("D018", span, format!("`back` takes no values, found {}", args.len()));
                }
                let mut pre = vec![];
                let w = self.once(recv, &mut pre);
                let mut fields = vec![];
                for i in AXES {
                    for j in AXES {
                        fields.push((format!("{i}{j}"), self.part(&w, &format!("{j}{i}"))));
                    }
                }
                for i in AXES {
                    let parts = AXES
                        .iter()
                        .map(|k| {
                            let (t, s) = (self.part(&w, &format!("{k}{i}")), self.part(&w, k));
                            self.num("*", t, s)
                        })
                        .collect();
                    // from zero, so that no shift is shown as `-0 m`
                    let s = self.sum(parts);
                    fields.push((i.to_string(), self.num("-", te(E::Float(0.0), Ty::Qty(M), span), s)));
                }
                Ok(Self::wrap(pre, te(E::New(fields), way(&to, &from), span)))
            }
            (Way(from, to), "then") => {
                let x = self.one(n, args, span)?;
                let next = self.check(x, H::None)?;
                let Some(Way(start, end)) = framed(&next.ty) else {
                    return err("D010", next.span, format!("`then` takes the next way, from `{to}` on, found `{}`", next.ty));
                };
                if start != to {
                    let hint = if end == to { "turn it around with `.back()`".to_string() } else { format!("a `{to} to {start}` is missing in between") };
                    return err_hint("D063", next.span, format!("this way ends in `{to}`, and the next one starts in `{start}`"), hint);
                }
                let mut pre = vec![];
                let (a, b) = (self.once(recv, &mut pre), self.once(next, &mut pre));
                let mut fields = vec![];
                for i in AXES {
                    for j in AXES {
                        let parts = AXES
                            .iter()
                            .map(|k| {
                                let (p, q) = (self.part(&b, &format!("{i}{k}")), self.part(&a, &format!("{k}{j}")));
                                self.num("*", p, q)
                            })
                            .collect();
                        fields.push((format!("{i}{j}"), self.sum(parts)));
                    }
                }
                for i in AXES {
                    let mut parts: Vec<TE> = AXES
                        .iter()
                        .map(|k| {
                            let (p, q) = (self.part(&b, &format!("{i}{k}")), self.part(&a, k));
                            self.num("*", p, q)
                        })
                        .collect();
                    parts.push(self.part(&b, i));
                    fields.push((i.to_string(), self.sum(parts)));
                }
                Ok(Self::wrap(pre, te(E::New(fields), way(&from, &end), span)))
            }
            (Way(from, to), "apply") => {
                let x = self.one(n, args, span)?;
                let v = self.check(x, H::None)?;
                let (out, at, shifted) = match framed(&v.ty) {
                    Some(Point(f)) => (point(&to), f, true),
                    Some(Vector(u, f)) => (vector(u, &to), f, false),
                    _ if v.ty.as_option().map_or(false, |t| matches!(framed(t), Some(Point(_) | Vector(..)))) => {
                        return err_hint("D010", v.span, format!("this may be missing: `{}`", v.ty), "take the value out first with `else` or `if let`");
                    }
                    _ => return err("D010", v.span, format!("`apply` takes a point or a vector in `{from}`, found `{}`", v.ty)),
                };
                if at != from {
                    let hint = if at == to { format!("it is in `{to}` already. The way back is `.back()`") } else { format!("it needs a `{at} to {to}`") };
                    return err_hint("D063", v.span, format!("this way starts in `{from}`, and the value is in `{at}`"), hint);
                }
                let mut pre = vec![];
                let (w, v) = (self.once(recv, &mut pre), self.once(v, &mut pre));
                let moved = self.each(out, span, |c, i| {
                    let mut parts: Vec<TE> = AXES
                        .iter()
                        .map(|k| {
                            let (t, x) = (c.part(&w, &format!("{i}{k}")), c.part(&v, k));
                            c.num("*", t, x)
                        })
                        .collect();
                    if shifted {
                        parts.push(c.part(&w, i));
                    }
                    c.sum(parts)
                });
                Ok(Self::wrap(pre, moved))
            }
            (Way(..), _) => none(match n {
                "inverse" | "inv" | "inverted" | "invert" => "the way back is `.back()`",
                "transform" | "mul" | "move" | "of" => "take a point or a vector over with `.apply(...)`",
                "compose" | "chain" | "and_then" => "put two ways one after the other with `.then(...)`",
                _ => "it has `apply`, `then` and `back`",
            }),
        }
    }
}
