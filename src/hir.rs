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
    /// A struct or enum with its type arguments.
    Named(Rc<str>, Rc<[Ty]>),
    Range(Rc<str>),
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
            Ty::Range(n) => write!(f, "{n}"),
            Ty::Named(n, a) => {
                match (&**n, &a[..]) {
                    ("vector", [unit, frame]) => return write!(f, "{unit} in {frame}"),
                    ("point", [frame]) => return write!(f, "point in {frame}"),
                    ("pose", [from, to]) => return write!(f, "{from} to {to}"),
                    _ => {}
                }
                if let Some(t) = self.as_option() {
                    return write!(f, "{t}?");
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
}

/// Calls `f` on every expression in a block. `f` says whether to look inside.
pub fn visit(b: &HB, f: &mut dyn FnMut(&TE) -> bool) {
    for s in &b.stmts {
        match s {
            HS::Let(_, e) | HS::Assert(e) | HS::Expr(e) => visit_expr(e, f),
            HS::Assign(p, _, e) => {
                visit_expr(p, f);
                visit_expr(e, f);
            }
            HS::While(e, b) | HS::ForItems(_, e, b, _) | HS::Every(e, b) => {
                visit_expr(e, f);
                visit(b, f);
            }
            HS::ForRange(_, x, y, _, b) => {
                visit_expr(x, f);
                visit_expr(y, f);
                visit(b, f);
            }
        }
    }
    if let Some(e) = &b.tail {
        visit_expr(e, f);
    }
}

pub fn visit_expr(e: &TE, f: &mut dyn FnMut(&TE) -> bool) {
    if !f(e) {
        return;
    }
    match &e.kind {
        E::Unit | E::Int(_) | E::Float(_) | E::Bool(_) | E::Str(_) | E::Var(_) | E::Move(_) | E::Break | E::Continue => {}
        E::Interp(v) => {
            for p in v {
                if let HPart::Value(e) = p {
                    visit_expr(e, f);
                }
            }
        }
        E::Field(x, _) | E::Copy(x) | E::Neg(x) | E::Not(x) | E::Try(x) | E::Cast(x) | E::Retag(x) | E::Return(x) => visit_expr(x, f),
        E::Index(x, y) | E::Bin(_, x, y) | E::Repeat(x, y) => {
            visit_expr(x, f);
            visit_expr(y, f);
        }
        E::Call(_, v) => v.iter().for_each(|a| visit_expr(&a.1, f)),
        E::New(v) => v.iter().for_each(|a| visit_expr(&a.1, f)),
        E::Prim(_, v) | E::Variant(_, v) | E::List(v) => v.iter().for_each(|a| visit_expr(a, f)),
        E::If(c, a, b) | E::Within(c, a, b) => {
            visit_expr(c, f);
            visit(a, f);
            visit(b, f);
        }
        E::Match(x, _, arms) => {
            visit_expr(x, f);
            arms.iter().for_each(|a| visit(&a.1, f));
        }
        E::Block(b) | E::Arena(b) => visit(b, f),
        E::Else(x, b) => {
            visit_expr(x, f);
            visit(b, f);
        }
    }
}
