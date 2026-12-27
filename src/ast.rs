use crate::diag::Span;
use crate::units::Dim;

#[derive(Clone, Debug, PartialEq)]
pub enum TyEx {
    Name(String, Vec<TyEx>, Span),
    Qty(Dim),
    List(Box<TyEx>),
    /// With the place of the length.
    Array(Box<TyEx>, u64, Span),
    /// `[K: V]`, with the place of the key type.
    Map(Box<TyEx>, Box<TyEx>, Span),
    Opt(Box<TyEx>),
    Fallible(Box<TyEx>, Box<TyEx>),
    /// `fn(int, m) -> bool`: what a function value takes and gives.
    Fn(Vec<TyEx>, Box<TyEx>),
    Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Borrow,
    Mut,
    Own,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub mode: Mode,
    pub ty: TyEx,
    pub span: Span,
}

/// What a function from C is connected to.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Role {
    #[default]
    Plain,
    /// A command that stays on. The flags say whether `off` and `when` are there,
    /// and whether `off` is only for crashes.
    Motor(bool, bool, bool),
    /// The same motor, when it gets its `off` value.
    Stop,
    /// The flag says whether `fresh` is there.
    Sensor(bool),
    /// `given` in a test: what a sensor reads from now on.
    Given,
    /// `given ... changing by` in a test: a reading that changes while time passes.
    Changing,
    /// `age(sensor)`: how long ago its last reading was taken.
    Age,
    /// `sent(motor, 200ms)`: what the motor had that long ago.
    Past,
    /// `sent`: the last value a motor got.
    Sent,
    /// In a test, a motor remembers which of its rules stopped it.
    Missed,
    /// a motor that got its `off` value from the program is not on
    Rest,
    /// `all_sent(motor)`: everything it got in this test
    Log,
    /// `export fn`: C code can call it when the program is built as a library.
    Export,
}

#[derive(Clone, Debug)]
pub struct Func {
    pub name: String,
    pub generics: Vec<String>,
    pub params: Vec<Param>,
    pub ret: TyEx,
    pub body: Block,
    pub span: Span,
    /// Set for functions made from a machine, which may write its fields.
    pub machine: Option<String>,
    /// The body is somewhere else, in C.
    pub ext: bool,
    pub role: Role,
}

#[derive(Clone, Debug)]
pub struct Struct {
    pub name: String,
    pub generics: Vec<String>,
    pub fields: Vec<(String, TyEx, Span)>,
    pub span: Span,
    pub machine: bool,
    /// Lists keep each field in its own column.
    pub columns: bool,
}

#[derive(Clone, Debug)]
pub struct Enum {
    pub name: String,
    pub generics: Vec<String>,
    pub variants: Vec<(String, Vec<TyEx>, Span)>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Range {
    pub name: String,
    pub lo: Expr,
    pub hi: Expr,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub name: String,
    pub fields: Vec<(String, TyEx, Expr, Span)>,
    pub actions: Vec<Action>,
    pub nevers: Vec<(Expr, String)>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Action {
    pub name: String,
    pub params: Vec<Param>,
    pub guard: Option<Expr>,
    pub body: Block,
    pub span: Span,
}

/// A motor or a sensor with more parameters than the parser can decide about:
/// which of them are the cases of an enum is known when every file is read.
#[derive(Clone, Debug)]
pub enum Raw {
    Motor { f: Func, off: Option<Expr>, whens: Vec<Expr>, crash: bool },
    Sensor { f: Func, fresh: Option<Expr> },
}

/// `motor fn speed(j: Joint, v: Speed)`: a motor or a sensor for every case of
/// an enum.
#[derive(Clone, Debug)]
pub struct Family {
    pub name: String,
    pub span: Span,
    pub motor: bool,
    /// The parameters that say which one: the name and its enum.
    pub by: Vec<(String, String)>,
    /// The cases of each of those enums, in their order.
    pub cases: Vec<Vec<String>>,
    /// Each one: its name, and the number of its case for every such parameter.
    pub members: Vec<(String, Vec<usize>)>,
}

/// One step into a ROS 2 message: `linear`, `[2]`, or `[j]` for one of a group.
#[derive(Clone, Debug, PartialEq)]
pub enum Seg {
    Field(String),
    At(usize),
    By(String),
}

/// `topic "cmd_vel" geometry_msgs/Twist.linear.x` under a motor or a sensor:
/// where its value is in a ROS 2 node.
#[derive(Clone, Debug)]
pub struct Wire {
    /// the motor, the sensor or the group
    pub of: String,
    pub topic: String,
    pub package: String,
    pub message: String,
    pub path: Vec<Seg>,
    /// the message has a header, and its stamp is the time of the reading
    pub stamped: bool,
    /// one of a group: the name of its case, as a joint is named in a message
    pub named: Option<String>,
    pub span: Span,
}

#[derive(Clone, Debug, Default)]
pub struct Program {
    pub funcs: Vec<Func>,
    /// The motors and sensors that say which ROS 2 message they are in.
    pub wires: Vec<Wire>,
    /// With the place in `funcs` where each was declared.
    pub raw: Vec<(usize, Raw)>,
    pub families: Vec<Family>,
    pub structs: Vec<Struct>,
    pub enums: Vec<Enum>,
    pub ranges: Vec<Range>,
    pub machines: Vec<Machine>,
    pub consts: Vec<(String, Option<TyEx>, Expr, Span)>,
    /// `setting speed: Speed = 0.2rad/s`: a value the program is started with.
    pub settings: Vec<(String, Option<TyEx>, Expr, Span)>,
    /// Every unit: its name, what it measures, and how much of the base unit it is.
    pub unit_table: Vec<(String, Dim, f64)>,
    pub tests: Vec<Func>,
    /// `frame Base`: a name for a set of axes.
    pub frames: Vec<(String, Span)>,
    /// The units written tight behind a `/` or `*`, as the `s` of `8m/s`: the
    /// expression they belong to, the name and where it is.
    pub tight: Vec<(Span, String, Span)>,
    /// Every unit there is, the program's own included.
    pub units: std::collections::HashSet<String>,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Let { name: String, mutable: bool, ty: Option<TyEx>, value: Expr, span: Span },
    Assign { place: Expr, op: Option<&'static str>, value: Expr, span: Span },
    While { cond: Expr, body: Block, span: Span },
    For { name: String, mutable: bool, parallel: bool, iter: Iter, body: Block, span: Span },
    Every { period: Expr, body: Block, span: Span },
    /// Several `every` loops that take turns: each period with its body.
    Together { arms: Vec<(Expr, Block)>, span: Span },
    Assert { cond: Expr, span: Span },
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub enum Iter {
    Range(Expr, Expr, bool),
    Items(Expr),
    /// `for key, value in map`: the name of the value, and the map.
    Pairs(String, Expr),
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: EK,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Part {
    Text(String),
    Code(Expr),
}

#[derive(Clone, Debug)]
pub enum EK {
    Int(i128),
    Float(f64),
    Qty(f64, Dim),
    Bool(bool),
    Str(Vec<Part>),
    Ident(String),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<(bool, Expr)>),
    Un(&'static str, Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    List(Vec<Expr>),
    /// `["left": 1, "right": 2]`, and `[:]` for the empty one.
    Map(Vec<(Expr, Expr)>),
    Repeat(Box<Expr>, Box<Expr>),
    New(TyEx, Vec<(String, Expr, Span)>),
    If(Box<Expr>, Block, Option<Block>),
    IfLet(String, Box<Expr>, Block, Option<Block>),
    Match(Box<Expr>, Vec<(Pat, Block)>),
    Block(Block),
    Within(Box<Expr>, Block, Block),
    Arena(Block),
    /// The round of an `every ... steady`.
    Steady(Block),
    Try(Box<Expr>),
    Else(Box<Expr>, Block),
    To(Box<Expr>, Dim, f64),
    Return(Option<Box<Expr>>),
    Fail(Box<Expr>),
    /// `fn(x) { x * 2 }`: the parameters, each with its type if it is written,
    /// the type of the result if it is written, and the body.
    Lambda(Vec<(String, Option<TyEx>, Span)>, Option<TyEx>, Block),
    Break,
    Continue,
}

#[derive(Clone, Debug)]
pub struct Pat {
    pub kind: PK,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum PK {
    Wild,
    Bind(String),
    Int(i128),
    Range(i128, i128),
    Bool(bool),
    Str(String),
    Variant(Option<String>, String, Vec<Pat>),
    Or(Vec<Pat>),
}
