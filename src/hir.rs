//! The checked program: every type is known and every move is explicit.

use crate::ast::Mode;
use crate::diag::Span;
use crate::units::Dim;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IK {
    pub bits: u8,
    pub signed: bool,
}

pub const INT: IK = IK { bits: 64, signed: true };

impl IK {
    pub fn parse(n: &str) -> Option<IK> {
        Some(match n {
            "int" | "i64" => INT,
            "i8" => IK { bits: 8, signed: true },
            "i16" => IK { bits: 16, signed: true },
            "i32" => IK { bits: 32, signed: true },
            "u8" => IK { bits: 8, signed: false },
            "u16" => IK { bits: 16, signed: false },
            "u32" => IK { bits: 32, signed: false },
            "u64" => IK { bits: 64, signed: false },
            _ => return None,
        })
    }
    pub fn name(self) -> String {
        if self == INT {
            return "int".into();
        }
        format!("{}{}", if self.signed { "i" } else { "u" }, self.bits)
    }
    pub fn min(self) -> i128 {
        if self.signed { -(1i128 << (self.bits - 1)) } else { 0 }
    }
    pub fn max(self) -> i128 {
        if self.signed { (1i128 << (self.bits - 1)) - 1 } else { (1i128 << self.bits) - 1 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    Int(IK),
    F64,
    F32,
    Qty(Dim),
    Bool,
    Str,
    Unit,
    Never,
    List(Rc<Ty>),
    Array(Rc<Ty>, u64),
    /// Keys and what they stand for, in the order the keys came.
    Map(Rc<Ty>, Rc<Ty>),
    /// A struct or enum with its type arguments.
    Named(Rc<str>, Rc<[Ty]>),
    Range(Rc<str>),
    /// A function value: what it takes, and what it gives.
    Fn(Rc<[Ty]>, Rc<Ty>),
}

impl Ty {
    pub fn option(t: Ty) -> Ty {
        Ty::Named("Option".into(), [t].into())
    }
    pub fn result(t: Ty, e: Ty) -> Ty {
        Ty::Named("Result".into(), [t, e].into())
    }
    pub fn as_option(&self) -> Option<&Ty> {
        match self {
            Ty::Named(n, a) if &**n == "Option" => Some(&a[0]),
            _ => None,
        }
    }
    pub fn as_result(&self) -> Option<(&Ty, &Ty)> {
        match self {
            Ty::Named(n, a) if &**n == "Result" => Some((&a[0], &a[1])),
            _ => None,
        }
    }
    pub fn is_num(&self) -> bool {
        matches!(self, Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_))
    }
    pub fn is_float(&self) -> bool {
        matches!(self, Ty::F64 | Ty::F32 | Ty::Qty(_))
    }
}

impl std::fmt::Display for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Ty::Int(k) => write!(f, "{}", k.name()),
            Ty::F64 => write!(f, "float"),
            Ty::F32 => write!(f, "f32"),
            Ty::Qty(d) => write!(f, "{}", d.name()),
            Ty::Bool => write!(f, "bool"),
            Ty::Str => write!(f, "str"),
            Ty::Unit => write!(f, "nothing"),
            Ty::Never => write!(f, "never"),
            Ty::List(t) => write!(f, "[{t}]"),
            Ty::Array(t, n) => write!(f, "[{t}; {n}]"),
            Ty::Map(k, v) => write!(f, "[{k}: {v}]"),
            Ty::Range(n) => write!(f, "{n}"),
            Ty::Fn(a, r) => {
                let v: Vec<String> = a.iter().map(|t| t.to_string()).collect();
                write!(f, "fn({})", v.join(", "))?;
                match &**r {
                    Ty::Unit => Ok(()),
                    r => write!(f, " -> {r}"),
                }
            }
            Ty::Named(n, a) => {
                match (&**n, &a[..]) {
                    ("vector", [unit, frame]) => return write!(f, "{unit} in {frame}"),
                    ("point", [frame]) => return write!(f, "point in {frame}"),
                    ("pose", [from, to]) => return write!(f, "{from} to {to}"),
                    _ => {}
                }
                // `fn(int) -> int?` gives a value that may be missing, so one
                // that may be missing itself needs brackets
                if let Some(t @ Ty::Fn(..)) = self.as_option() {
                    return write!(f, "({t})?");
                }
                if let Some(t) = self.as_option() {
                    return write!(f, "{t}?");
                }
                if let Some((t @ Ty::Fn(..), e)) = self.as_result() {
                    return write!(f, "({t}) ! {e}");
                }
                if let Some((t, e)) = self.as_result() {
                    return write!(f, "{t} ! {e}");
                }
                write!(f, "{n}")?;
                if !a.is_empty() {
                    let v: Vec<String> = a.iter().map(|t| t.to_string()).collect();
                    write!(f, "<{}>", v.join(", "))?;
                }
                Ok(())
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct TE {
    pub kind: E,
    pub ty: Ty,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum HPart {
    Text(String),
    Value(TE),
}

#[derive(Clone, Debug)]
pub enum E {
    Unit,
    Int(i128),
    Float(f64),
    Bool(bool),
    Str(String),
    Interp(Vec<HPart>),
    Var(usize),
    Field(Box<TE>, String),
    Index(Box<TE>, Box<TE>),
    Move(usize),
    Copy(Box<TE>),
    Neg(Box<TE>),
    Not(Box<TE>),
    Bin(&'static str, Box<TE>, Box<TE>),
    Call(usize, Vec<(Mode, TE)>),
    Prim(&'static str, Vec<TE>),
    New(Vec<(String, TE)>),
    Variant(usize, Vec<TE>),
    List(Vec<TE>),
    /// A map with these pairs. A key that is not a place is given to the map.
    Map(Vec<(TE, TE)>),
    Repeat(Box<TE>, Box<TE>),
    If(Box<TE>, HB, HB),
    Match(Box<TE>, bool, Vec<(HP, HB)>),
    Block(HB),
    Within(Box<TE>, HB, HB),
    Arena(HB),
    Try(Box<TE>),
    Else(Box<TE>, HB),
    Cast(Box<TE>),
    /// Same bits, other type: a range and its base.
    Retag(Box<TE>),
    Return(Box<TE>),
    Break,
    Continue,
    /// A function as a value: the function, and its own copies of what it
    /// uses from around it. They are its first parameters.
    Closure(usize, Vec<TE>),
    /// A call through a function value.
    CallValue(Box<TE>, Vec<TE>),
}

#[derive(Clone, Debug, Default)]
pub struct HB {
    pub stmts: Vec<HS>,
    pub tail: Option<Box<TE>>,
}

#[derive(Clone, Debug)]
pub enum HS {
    Let(usize, TE),
    Assign(TE, Option<&'static str>, TE),
    While(TE, HB),
    ForRange(usize, TE, TE, bool, HB),
    /// The flag is set for loops that run on all cores.
    ForItems(usize, TE, HB, bool),
    /// The key and the value of every pair of a map, in the order of the keys.
    ForPairs(usize, usize, TE, HB),
    Every(TE, HB),
    Assert(TE),
    Expr(TE),
}

#[derive(Clone, Debug)]
pub enum HP {
    Wild,
    Bind(usize),
    Int(i128, i128),
    Bool(bool),
    Str(String),
    Variant(usize, Vec<HP>),
    Or(Vec<HP>),
}

#[derive(Clone, Debug)]
pub struct Var {
    pub name: String,
    pub ty: Ty,
    pub mutable: bool,
    /// The C variable is a pointer to a value that lives elsewhere.
    pub ptr: bool,
    /// This variable frees its value when it goes out of scope.
    pub owned: bool,
    /// Moved out somewhere, so it needs a live flag at run time.
    pub moved: bool,
}

#[derive(Clone, Debug)]
pub struct FnInst {
    pub name: String,
    pub args: Vec<Ty>,
    pub params: Vec<(usize, Mode)>,
    pub ret: Ty,
    pub vars: Vec<Var>,
    pub body: HB,
    pub test: bool,
    pub ext: bool,
    pub role: crate::ast::Role,
    /// How many of the first parameters are copies of what an anonymous
    /// function uses from around it.
    pub held: usize,
    /// Written as `fn(x) { ... }`, with no name of its own.
    pub anon: bool,
}

pub enum Node<'a> {
    Stmt(&'a HS),
    Expr(&'a TE),
}

/// Calls `f` on every expression in a block. `f` says whether to look inside.
pub fn visit(b: &HB, f: &mut dyn FnMut(&TE) -> bool) {
    walk(b, &mut |n| match n {
        Node::Expr(e) => f(e),
        Node::Stmt(_) => true,
    })
}

pub fn visit_expr(e: &TE, f: &mut dyn FnMut(&TE) -> bool) {
    walk_expr(e, &mut |n| match n {
        Node::Expr(e) => f(e),
        Node::Stmt(_) => true,
    })
}

/// The same, and `f` sees the statements too.
pub fn walk(b: &HB, f: &mut dyn FnMut(Node) -> bool) {
    for s in &b.stmts {
        if !f(Node::Stmt(s)) {
            continue;
        }
        match s {
            HS::Let(_, e) | HS::Assert(e) | HS::Expr(e) => walk_expr(e, f),
            HS::Assign(p, _, e) => {
                walk_expr(p, f);
                walk_expr(e, f);
            }
            HS::While(e, b) | HS::ForItems(_, e, b, _) | HS::ForPairs(_, _, e, b) | HS::Every(e, b) => {
                walk_expr(e, f);
                walk(b, f);
            }
            HS::ForRange(_, x, y, _, b) => {
                walk_expr(x, f);
                walk_expr(y, f);
                walk(b, f);
            }
        }
    }
    if let Some(e) = &b.tail {
        walk_expr(e, f);
    }
}

fn walk_expr(e: &TE, f: &mut dyn FnMut(Node) -> bool) {
    if !f(Node::Expr(e)) {
        return;
    }
    match &e.kind {
        E::Unit | E::Int(_) | E::Float(_) | E::Bool(_) | E::Str(_) | E::Var(_) | E::Move(_) | E::Break | E::Continue => {}
        E::Interp(v) => {
            for p in v {
                if let HPart::Value(e) = p {
                    walk_expr(e, f);
                }
            }
        }
        E::Field(x, _) | E::Copy(x) | E::Neg(x) | E::Not(x) | E::Try(x) | E::Cast(x) | E::Retag(x) | E::Return(x) => walk_expr(x, f),
        E::Index(x, y) | E::Bin(_, x, y) | E::Repeat(x, y) => {
            walk_expr(x, f);
            walk_expr(y, f);
        }
        E::Call(_, v) => v.iter().for_each(|a| walk_expr(&a.1, f)),
        E::New(v) => v.iter().for_each(|a| walk_expr(&a.1, f)),
        E::Prim(_, v) | E::Variant(_, v) | E::List(v) | E::Closure(_, v) => v.iter().for_each(|a| walk_expr(a, f)),
        E::Map(v) => v.iter().for_each(|(k, x)| {
            walk_expr(k, f);
            walk_expr(x, f);
        }),
        E::CallValue(x, v) => {
            walk_expr(x, f);
            v.iter().for_each(|a| walk_expr(a, f));
        }
        E::If(c, a, b) | E::Within(c, a, b) => {
            walk_expr(c, f);
            walk(a, f);
            walk(b, f);
        }
        E::Match(x, _, arms) => {
            walk_expr(x, f);
            arms.iter().for_each(|a| walk(&a.1, f));
        }
        E::Block(b) | E::Arena(b) => walk(b, f),
        E::Else(x, b) => {
            walk_expr(x, f);
            walk(b, f);
        }
    }
}
