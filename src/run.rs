//! Runs the checked program inside `dyno`, without the C compiler: the same
//! trees gen.rs writes C from, and at every step what the C does there, with
//! the same texts. `dyno test` uses it, so that a test run is not a build.
//!
//! What can't be done exactly here is never guessed: `able` says no before
//! anything runs, and the program is built instead. A new kind of node, type
//! or built-in function is added in `able` first, where the compiler asks for
//! it, and then in `eval` or `prim`.

use crate::ast::{Mode, Role};
use crate::check::{Checker, Const};
use crate::diag::{Sources, Span};
use crate::hir::*;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

mod faults;
mod io;
mod text;
mod world;

/// How large the stack of the thread is that the program runs on. Zero when
/// there is no such thread, and then nothing runs here.
pub static STACK: AtomicUsize = AtomicUsize::new(0);

/// Of that stack, what is left over for a message and for turning motors off.
const ROOM: usize = 16 << 20;

/// The built-in functions that `prim` knows.
const PRIMS: &[&str] = &[
    "print", "steady", "panic", "now", "setting", "setting_given", "program_ends", "program_crashes", "sleep", "push", "pop", "clear", "reserve", "swap", "len", "sum", "dot", "byte", "slice", "clamp", "check", "in_range", "abs", "min", "max", "turn_scale", "atan2", "sqrt",
    "floor", "ceil", "round", "sin", "cos", "tan", "asin", "acos", "atan", "exp", "ln", "map_put", "map_get", "map_has", "map_remove", "map_clear", "map_keys",
];

/// Those of them that the C library works out, and not to the last digit the
/// same in every C library. `dyno` for Windows, and the one for any Linux, is
/// not linked to the C library that a built program gets.
const FROM_LIBM: &[&str] = &["sin", "cos", "tan", "asin", "acos", "atan", "atan2", "exp", "ln"];
const OTHER_LIBM: bool = cfg!(any(windows, target_env = "musl"));

#[derive(Clone, Debug)]
pub enum V {
    Unit,
    I(i128),
    F(f64),
    B(bool),
    S(Rc<Vec<u8>>),
    /// A list or an array.
    L(Rc<Items>),
    /// A struct: its fields in the order they are declared.
    R(Rc<Items>),
    /// A variant of an enum and what it holds.
    E(u32, Option<Rc<Items>>),
    M(Rc<Pairs>),
    /// A function as a value, and its own copies of what it uses from around it.
    Fn(usize, Option<Rc<Items>>),
    /// The variable of a `for mut` loop is the item in the list itself.
    At(Rc<Path>),
    /// What is open: a socket, or what a test has in its place.
    H(Rc<io::Handle>),
}

/// What a list, a struct or a variant holds. A value can hold its own kind a
/// million deep, as a chain does, and letting go of those one inside the
/// other would use up the stack. So it is done in a loop.
#[derive(Clone, Debug, Default)]
pub struct Items(Vec<V>);

impl Drop for Items {
    fn drop(&mut self) {
        let_go(std::mem::take(&mut self.0));
    }
}

fn let_go(mut rest: Vec<V>) {
    while let Some(v) = rest.pop() {
        match v {
            V::L(x) | V::R(x) | V::E(_, Some(x)) | V::Fn(_, Some(x)) => {
                if let Ok(mut only) = Rc::try_unwrap(x) {
                    rest.append(&mut only.0);
                }
            }
            V::M(x) => {
                if let Ok(mut only) = Rc::try_unwrap(x) {
                    rest.extend(only.row.drain(..).flatten().map(|p| p.1));
                }
            }
            _ => {}
        }
    }
}

/// A key of a map, as something that can be looked up.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    I(i128),
    S(Rc<Vec<u8>>),
    B(bool),
    E(u32),
}

impl Key {
    fn of(v: &V) -> Key {
        match v {
            V::I(n) => Key::I(*n),
            V::S(s) => Key::S(s.clone()),
            V::B(b) => Key::B(*b),
            V::E(tag, None) => Key::E(*tag),
            v => unreachable!("a key that is {v:?}"),
        }
    }
}

/// The pairs of a map, in the order in which their keys came in. As in the
/// built program, a pair that is taken out leaves a gap in the row until the
/// row is full and written anew. A loop over the map takes a round for a gap
/// too, and a round is when a program with motors looks at its rules.
#[derive(Clone, Debug, Default)]
pub struct Pairs {
    row: Vec<Option<(V, V)>>,
    at: HashMap<Key, usize>,
    /// How many pairs the row of the built program has room for.
    cap: usize,
}

impl Drop for Pairs {
    fn drop(&mut self) {
        let deep: Vec<V> = self.row.drain(..).flatten().map(|p| p.1).filter(|v| matches!(v, V::L(_) | V::R(_) | V::E(_, Some(_)) | V::M(_) | V::Fn(_, Some(_)))).collect();
        if !deep.is_empty() {
            let_go(deep);
        }
    }
}

impl Pairs {
    fn len(&self) -> usize {
        self.at.len()
    }

    /// `dy_map_room`: the row is written anew, without its gaps.
    fn room(&mut self, least: usize) {
        let mut cap = 1;
        while cap < least || cap < self.at.len() * 2 {
            cap *= 2;
        }
        if self.row.len() != self.at.len() {
            self.row.retain(|p| p.is_some());
            for (i, p) in self.row.iter().enumerate() {
                if let Some((k, _)) = p {
                    self.at.insert(Key::of(k), i);
                }
            }
        }
        self.cap = cap;
    }

    fn find(&self, k: &V) -> Option<usize> {
        self.at.get(&Key::of(k)).copied()
    }

    fn value(&self, at: usize) -> &V {
        &self.row[at].as_ref().unwrap().1
    }

    /// A new key goes to the end of the row, a known one keeps its place.
    fn put(&mut self, k: V, v: V) {
        let key = Key::of(&k);
        if let Some(&i) = self.at.get(&key) {
            self.row[i].as_mut().unwrap().1 = v;
            return;
        }
        if self.row.len() == self.cap {
            let n = self.at.len();
            self.room(if n < 4 { 4 } else { n + 1 });
        }
        self.at.insert(key, self.row.len());
        self.row.push(Some((k, v)));
    }

    fn take(&mut self, k: &V) -> Option<V> {
        let i = self.at.remove(&Key::of(k))?;
        self.row[i].take().map(|p| p.1)
    }

    /// `dy_map_reset`: no pairs, and the room it had.
    fn reset(&mut self) {
        self.row.clear();
        self.at.clear();
    }

    fn pairs(&self) -> impl Iterator<Item = &(V, V)> {
        self.row.iter().flatten()
    }
}

impl std::ops::Deref for Items {
    type Target = Vec<V>;
    fn deref(&self) -> &Vec<V> {
        &self.0
    }
}

impl std::ops::DerefMut for Items {
    fn deref_mut(&mut self) -> &mut Vec<V> {
        &mut self.0
    }
}

fn held(v: Vec<V>) -> Rc<Items> {
    Rc::new(Items(v))
}

fn some(v: V) -> V {
    V::E(0, Some(held(vec![v])))
}

const NONE: V = V::E(1, None);

/// Why a block is left early.
pub enum Flow {
    Return(V),
    Break,
    Continue,
    /// The time of a `within` is up: which one, counted from the outside.
    Late(usize),
    /// A panic. The message is out and the motors are off.
    Stop,
}

type R<T = V> = Result<T, Flow>;

pub struct Frame {
    f: usize,
    vars: Vec<V>,
    /// When each `within` around this place ends.
    ends: Vec<f64>,
}

/// A place in a variable: a field of it, an item of a list in it.
#[derive(Clone, Debug)]
pub struct Path {
    var: usize,
    steps: Vec<Step>,
}

#[derive(Clone, Debug)]
enum Step {
    Field(usize),
    Item(i128, Span),
    /// The value of a key of a map. The type of the key is for the message when it is not there.
    Key(V, Rc<Ty>, Span),
}

pub struct Run<'a> {
    fns: &'a [FnInst],
    ck: &'a mut Checker,
    src: &'a Sources,
    testing: bool,
    /// The program has motors, so loops look at their rules.
    has_motors: bool,
    /// Functions that can call themselves: before which statement they look
    /// at the stack, and the place and the message for a full one.
    deep: Vec<Option<(usize, String, String)>>,
    /// How often a loop looks at the rules, by its body. From gen.rs.
    looks: HashMap<usize, u64>,
    out: std::io::BufWriter<std::io::Stdout>,
    /// A person is watching, so every line goes out at once.
    watched: bool,
    fields: HashMap<Ty, Rc<Vec<(String, Ty)>>>,
    variants: HashMap<Ty, Rc<Vec<(String, Vec<Ty>)>>>,
    /// Which field a node names, and the order of the fields of a `New`.
    field_at: HashMap<usize, usize>,
    order: HashMap<usize, Rc<Vec<usize>>>,
    /// The program has maps, and which types hold one.
    maps: bool,
    with_map: HashMap<Ty, bool>,
    world: world::World,
    /// What each setting is now.
    settings: Vec<V>,
    /// The clock of a test, which only moves when the program looks at it or sleeps.
    now: f64,
    looked: f64,
    due: bool,
    start: std::time::Instant,
    /// Where the stack of this thread is nearly used up.
    stack_low: usize,
    /// The files of a test.
    io: io::Outside,
}

/// Can a value of this type be kept here?
fn kept(t: &Ty) -> bool {
    match t {
        Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_) | Ty::Bool | Ty::Str | Ty::Unit | Ty::Never | Ty::Range(_) => true,
        Ty::List(x) | Ty::Array(x, _) => kept(x),
        Ty::Named(_, args) => args.iter().all(kept),
        Ty::Map(k, v) => kept(k) && kept(v),
        Ty::Fn(takes, gives) => takes.iter().all(kept) && kept(gives),
    }
}

/// Is this node run here? One that is not makes the program build instead.
fn known(e: &TE) -> bool {
    match &e.kind {
        E::Prim(p, _) => PRIMS.contains(p) || io::PRIMS.contains(p),
        E::Unit | E::Int(_) | E::Float(_) | E::Bool(_) | E::Str(_) | E::Interp(_) | E::Var(_) | E::Field(..) | E::Index(..) | E::Move(_) | E::Copy(_) | E::Neg(_) | E::Not(_) => true,
        E::Bin(..) | E::Call(..) | E::New(_) | E::Variant(..) | E::List(_) | E::Repeat(..) | E::If(..) | E::Match(..) | E::Block(_) | E::Within(..) | E::Arena(_) => true,
        E::Try(_) | E::Else(..) | E::Cast(_) | E::Retag(_) | E::Return(_) | E::Break | E::Continue => true,
        E::Map(_) | E::Closure(..) | E::CallValue(..) => true,
    }
}

/// Says why a program can't be run here, if it can't.
pub fn able(ck: &Checker, tests: bool) -> Result<(), String> {
    if STACK.load(Ordering::Relaxed) == 0 {
        return Err("there is no room for a large stack".into());
    }
    for f in &ck.insts {
        let name = f.name.split('\'').next().unwrap_or("");
        match f.role {
            Role::Plain | Role::Export if f.ext => return Err(format!("`{name}` is an `extern fn`, which is C code")),
            Role::Sensor(_) if f.ext && f.ret == Ty::Unit => return Err(format!("the sensor `{name}` gives nothing back, so it is C code that does something")),
            Role::Motor(..) | Role::Sensor(_) if f.ext && !tests => return Err(format!("`{name}` is C code")),
            _ => {}
        }
        if let Some(v) = f.vars.iter().find(|v| !kept(&v.ty)) {
            return Err(format!("a `{}` is not run here yet", v.ty));
        }
        let mut why = None;
        visit(&f.body, &mut |e| {
            if why.is_some() {
                return false;
            }
            if let E::Prim("recorded", _) = e.kind {
                why = Some("a test plays a recording".to_string());
            } else if let (E::Prim("serial_open", _), false) = (&e.kind, tests || f.test) {
                why = Some("`serial_open` needs the serial ports of the system, and only a built program reaches them".to_string());
            } else if let (E::Prim(p, _), true) = (&e.kind, OTHER_LIBM && matches!(e.kind, E::Prim(p, _) if FROM_LIBM.contains(&p))) {
                why = Some(format!("`{p}` comes from the C library, and this `dyno` has another one than a built program"));
            } else if let (E::Prim(p, _), false) = (&e.kind, known(e)) {
                why = Some(format!("`{p}` is not run here yet"));
            } else if !known(e) {
                why = Some("it has something that is not run here yet".to_string());
            } else if !kept(&e.ty) {
                why = Some(format!("a `{}` is not run here yet", e.ty));
            }
            true
        });
        if let Some(why) = why {
            return Err(why);
        }
    }
    Ok(())
}

/// Runs every test, and gives the exit code.
pub fn tests(ck: &mut Checker, src: &Sources, faults: bool) -> i32 {
    let looks = looks(ck, src);
    let fns = std::mem::take(&mut ck.insts);
    let mut run = Run::new(&fns, ck, src, true, looks);
    let code = run.all_tests();
    if faults {
        run.fault_tests();
    }
    ck.insts = fns;
    code
}

/// Runs `main` with the settings it is given as `name=value`, and gives the
/// exit code.
pub fn main(ck: &mut Checker, src: &Sources, given: &[String]) -> i32 {
    use crate::settings::{read, unknown, why, Read};
    let mut took = vec![];
    for a in given.iter().filter(|_| !ck.settings.is_empty()) {
        let (name, value) = a.split_once('=').unwrap_or((a, ""));
        let Some(k) = ck.settings.iter().position(|s| s.name == name).filter(|_| a.contains('=')) else {
            eprint!("{}", unknown(ck, src, name));
            return 2;
        };
        if value.contains(['\n', '\r']) {
            eprintln!("`{name}` got a value of more than one line");
            return 2;
        }
        match read(ck, k, value) {
            Ok(Read::I(n)) => took.push((k, V::I(n))),
            Ok(Read::F(x)) => took.push((k, V::F(x))),
            Ok(Read::B(b)) => took.push((k, V::B(b))),
            Ok(Read::S(s)) => took.push((k, V::S(Rc::new(s.into_bytes())))),
            Err(w) => {
                eprintln!("{a}: {}", why(ck, src, k, &w));
                return 2;
            }
        }
    }
    let fns = std::mem::take(&mut ck.insts);
    let mut run = Run::new(&fns, ck, src, false, HashMap::new());
    for (k, v) in took {
        run.settings[k] = v;
    }
    let code = run.whole();
    ck.insts = fns;
    code
}

/// Every setting as it is written in the program.
fn settings(ck: &Checker) -> Vec<V> {
    ck.settings
        .iter()
        .map(|s| match (&s.value.kind, &s.value.ty) {
            (E::Int(n), Ty::F64 | Ty::F32 | Ty::Qty(_)) => V::F(*n as f64),
            (E::Int(n), _) => V::I(*n),
            (E::Float(f), _) => V::F(*f),
            (E::Bool(b), _) => V::B(*b),
            (E::Str(s), _) => V::S(Rc::new(s.as_bytes().to_vec())),
            _ => V::Unit,
        })
        .collect()
}

/// In a program with motors a loop looks at their rules now and then. How
/// often is decided where the C is written, so it is asked there.
fn looks(ck: &mut Checker, src: &Sources) -> HashMap<usize, u64> {
    if !ck.insts.iter().any(|f| matches!(f.role, Role::Motor(..))) {
        return HashMap::new();
    }
    crate::gen::generate(ck, src, true, false, None, crate::gen::For::C, crate::gen::Tape::No).looks
}

fn key<T>(e: &T) -> usize {
    e as *const T as usize
}

/// Is this a place in a variable?
fn rooted(e: &TE) -> bool {
    match &e.kind {
        E::Var(_) => true,
        E::Field(b, _) | E::Index(b, _) | E::Retag(b) => rooted(b),
        _ => false,
    }
}

impl<'a> Run<'a> {
    fn new(fns: &'a [FnInst], ck: &'a mut Checker, src: &'a Sources, testing: bool, looks: HashMap<usize, u64>) -> Self {
        let has_motors = fns.iter().any(|f| matches!(f.role, Role::Motor(..)));
        let world = world::World::new(fns, ck, testing);
        let settings = settings(ck);
        let mut deep = vec![];
        let reach: Vec<HashSet<usize>> = (0..fns.len()).map(|i| ck.reach(i)).collect();
        for (i, f) in fns.iter().enumerate() {
            // a list helper only gets back to itself through a function of the program, which looks
            deep.push((!f.ext && !f.name.ends_with("'list") && reach[i].contains(&i)).then(|| {
                // before the first statement that can lead back to it, as in the C
                let back = |e: &TE| match &e.kind {
                    E::Call(to, _) => *to == i || reach[*to].contains(&i),
                    E::CallValue(f, _) => ck.targets(&f.ty).iter().any(|(to, _)| *to == i || reach[*to].contains(&i)),
                    _ => false,
                };
                let mut first = None;
                let parts = f.body.stmts.iter().map(|s| HB { stmts: vec![s.clone()], tail: None }).chain(f.body.tail.iter().map(|t| HB { stmts: vec![], tail: Some(t.clone()) }));
                for (k, part) in parts.enumerate() {
                    let mut found = None;
                    visit(&part, &mut |e| {
                        if found.is_none() && back(e) {
                            found = Some(e.span);
                        }
                        found.is_none()
                    });
                    if let Some(span) = found {
                        first = Some((k, src.loc(span)));
                        break;
                    }
                }
                let title = match f.anon {
                    true => format!("fn({})", f.params[f.held..].iter().map(|p| f.vars[p.0].name.as_str()).collect::<Vec<_>>().join(", ")),
                    false => f.name.split('\'').next().unwrap().to_string(),
                };
                let (k, at) = first.unwrap_or((0, title.clone()));
                (k, at, format!("`{title}` called itself too deeply, the stack is full"))
            }));
        }
        let here = 0u8;
        let size = STACK.load(Ordering::Relaxed);
        let stack_low = (&here as *const u8 as usize).saturating_sub(size.saturating_sub(ROOM.min(size / 4)));
        let mut run = Run {
            fns,
            ck,
            src,
            testing,
            has_motors,
            deep,
            looks,
            out: std::io::BufWriter::with_capacity(1 << 16, std::io::stdout()),
            watched: std::io::IsTerminal::is_terminal(&std::io::stdout()),
            fields: HashMap::new(),
            variants: HashMap::new(),
            field_at: HashMap::new(),
            order: HashMap::new(),
            maps: false,
            with_map: HashMap::new(),
            world,
            settings,
            now: 0.0,
            looked: 0.0,
            due: false,
            start: std::time::Instant::now(),
            stack_low,
            io: io::Outside::default(),
        };
        // what a function value holds is a variable of its function
        run.maps = fns.iter().any(|f| f.vars.iter().any(|v| run.has_map(&v.ty)));
        run.with_map.clear();
        run.net_setup();
        run
    }

    /// Is there a map somewhere in a value of this type?
    fn has_map(&mut self, t: &Ty) -> bool {
        if let Some(b) = self.with_map.get(t) {
            return *b;
        }
        let b = self.holds_map(t, &mut HashSet::new());
        self.with_map.insert(t.clone(), b);
        b
    }

    fn holds_map(&mut self, t: &Ty, seen: &mut HashSet<Ty>) -> bool {
        match t {
            Ty::Map(..) => true,
            Ty::List(x) | Ty::Array(x, _) => self.holds_map(x, seen),
            Ty::Named(..) => {
                if !seen.insert(t.clone()) {
                    return false;
                }
                let (f, v) = (self.fields(t), self.variants(t));
                f.iter().any(|f| self.holds_map(&f.1, seen)) || v.iter().any(|v| v.1.iter().any(|x| self.holds_map(x, seen)))
            }
            // what it holds is not in its type
            Ty::Fn(..) => self.maps,
            _ => false,
        }
    }

    /// `.copy()`. Values are shared here until one of them changes, so a copy
    /// is the value itself. But the copy of a map is a row without gaps, in
    /// the built program, and so is every map inside what is copied.
    fn copied(&mut self, t: &Ty, v: &V) -> R {
        if !self.maps || !matches!(v, V::L(_) | V::R(_) | V::E(_, Some(_)) | V::M(_) | V::Fn(_, Some(_))) || !self.has_map(t) {
            return Ok(v.clone());
        }
        if !self.room() {
            return Err(self.panic_at(&format!("a `{t}`"), b"this value is nested too deeply, the stack is full"));
        }
        let all = |g: &mut Self, ts: &mut dyn Iterator<Item = &Ty>, vs: &[V]| -> R<Rc<Items>> {
            let mut out = Vec::with_capacity(vs.len());
            for (t, v) in ts.zip(vs) {
                out.push(g.copied(t, v)?);
            }
            Ok(held(out))
        };
        Ok(match (t, v) {
            (Ty::Map(_, x), V::M(m)) => {
                let (n, deep) = (m.len(), self.has_map(x));
                let cap = if n == 0 { 0 } else { n.next_power_of_two() };
                if !deep && m.row.len() == n && m.cap == cap {
                    return Ok(v.clone());
                }
                let mut to = Pairs { row: Vec::with_capacity(n), at: HashMap::with_capacity(n), cap };
                for (k, v) in m.pairs() {
                    let v = self.copied(x, v)?;
                    to.at.insert(Key::of(k), to.row.len());
                    to.row.push(Some((k.clone(), v)));
                }
                V::M(Rc::new(to))
            }
            (Ty::List(x) | Ty::Array(x, _), V::L(items)) => V::L(all(self, &mut std::iter::repeat(&**x), items)?),
            (Ty::Named(..), V::R(f)) => {
                let fields = self.fields(t);
                V::R(all(self, &mut fields.iter().map(|f| &f.1), f)?)
            }
            (Ty::Named(..), V::E(tag, Some(parts))) => {
                let vs = self.variants(t);
                V::E(*tag, Some(all(self, &mut vs[*tag as usize].1.iter(), parts)?))
            }
            (Ty::Fn(..), V::Fn(i, Some(has))) => {
                let f = &self.fns[*i];
                V::Fn(*i, Some(all(self, &mut f.params[..f.held].iter().map(|p| &f.vars[p.0].ty), has)?))
            }
            _ => v.clone(),
        })
    }

    fn fields(&mut self, t: &Ty) -> Rc<Vec<(String, Ty)>> {
        if let Some(f) = self.fields.get(t) {
            return f.clone();
        }
        let f = Rc::new(self.ck.fields(t).unwrap_or_default());
        self.fields.insert(t.clone(), f.clone());
        f
    }

    fn variants(&mut self, t: &Ty) -> Rc<Vec<(String, Vec<Ty>)>> {
        if let Some(f) = self.variants.get(t) {
            return f.clone();
        }
        let f = Rc::new(self.ck.variants(t).unwrap_or_default());
        self.variants.insert(t.clone(), f.clone());
        f
    }

    /// Which field of its struct the node `e` names.
    fn field(&mut self, e: &TE, t: &Ty, name: &str) -> usize {
        if let Some(i) = self.field_at.get(&key(e)) {
            return *i;
        }
        let i = self.fields(t).iter().position(|f| f.0 == name).unwrap();
        self.field_at.insert(key(e), i);
        i
    }

    fn base(&self, t: &Ty) -> Ty {
        match t {
            Ty::Range(n) => self.ck.ranges[&**n].base.clone(),
            t => t.clone(),
        }
    }

    // ---- what the runtime does ----

    fn flush(&mut self) {
        let _ = self.out.flush();
    }

    fn line(&mut self, s: &[u8]) {
        if self.trying() {
            return;
        }
        let _ = self.out.write_all(s);
        let _ = self.out.write_all(b"\n");
        if self.has_motors || self.watched {
            self.flush();
        }
    }

    /// `dy_panic`: the message, the motors off, and the end of the test or the program.
    fn panic_at(&mut self, loc: &str, msg: &[u8]) -> Flow {
        if self.kept_panic(loc, msg) {
            let _ = self.shut_down(true);
            return Flow::Stop;
        }
        self.flush();
        let mut line = if self.testing { b"  ".to_vec() } else { b"panic at ".to_vec() };
        line.extend(loc.bytes());
        line.extend(b": ");
        line.extend(msg);
        line.push(b'\n');
        let _ = std::io::stderr().write_all(&line);
        let _ = self.shut_down(true);
        Flow::Stop
    }

    fn panic(&mut self, span: Span, msg: &str) -> Flow {
        let loc = self.src.loc(span);
        self.panic_at(&loc, msg.as_bytes())
    }

    /// `dy_now`
    fn clock(&mut self) -> f64 {
        if !self.testing {
            // The clock of a built program counts from when the machine started, so it
            // is a large number, and adding a period to it loses nothing. Next to zero
            // two rounds that are due together would come out a hair apart.
            return 4096.0 + self.start.elapsed().as_secs_f64();
        }
        // a rate is worked out at one moment: looking at the clock in it moves nothing
        if self.world.moving {
            return self.now;
        }
        if self.has_motors && (self.now < self.looked || self.now >= self.looked + 0.005) {
            self.looked = self.now;
            self.due = true;
        }
        self.now += 1e-6;
        self.now
    }

    fn wait(&mut self, d: f64) {
        if !(d > 0.0) {
            return;
        }
        if self.testing {
            self.now += d;
            return;
        }
        self.flush();
        std::thread::sleep(std::time::Duration::from_secs_f64(d.min(1e9)));
    }

    /// `dy_sleep`: the rules of the motors hold while the program waits, too.
    fn nap(&mut self, d: f64) -> R<()> {
        self.begin();
        if self.has_motors && self.world.any_on() {
            let end = self.clock() + d;
            loop {
                let left = end - self.clock();
                if !(left > 0.0) {
                    return Ok(());
                }
                self.wait(left.min(0.005));
                self.over()?;
                self.check()?;
            }
        }
        self.wait(d);
        Ok(())
    }

    /// Leaves the block if a time limit around it has passed.
    fn checkpoint(&mut self, fr: &Frame) -> R<()> {
        for i in 0..fr.ends.len() {
            if self.clock() >= fr.ends[i] {
                return Err(Flow::Late(i));
            }
        }
        Ok(())
    }

    fn sleep(&mut self, fr: &Frame, mut d: f64) -> R<()> {
        for i in 0..fr.ends.len() {
            let left = fr.ends[i] - self.clock();
            d = if left < d { left } else { d };
        }
        self.nap(d)?;
        self.checkpoint(fr)
    }

    /// `DY_LOOK`
    fn look(&mut self) -> R<()> {
        self.over()?;
        if self.due {
            self.check()?;
        }
        Ok(())
    }

    fn room(&self) -> bool {
        let here = 0u8;
        (&here as *const u8 as usize) >= self.stack_low
    }

    // ---- functions ----

    /// Runs a function with these values, and gives its variables back with
    /// the result: the caller takes what a `mut` value has become.
    fn invoke(&mut self, i: usize, args: Vec<V>) -> R<(V, Frame)> {
        let f = &self.fns[i];
        let mut fr = Frame { f: i, vars: vec![V::Unit; f.vars.len()], ends: vec![] };
        for ((v, _), a) in f.params.iter().zip(args) {
            fr.vars[*v] = a;
        }
        let deep = self.deep[i].as_ref().map(|d| d.0);
        if deep.is_some() && self.has_motors {
            self.look()?; // calling itself is a loop, too
        }
        let r = match self.body(&mut fr, &f.body, deep) {
            Ok(v) => v,
            Err(Flow::Return(v)) => v,
            Err(Flow::Stop) => return Err(Flow::Stop),
            Err(_) => unreachable!("a loop or a time limit that is not there"),
        };
        Ok((r, fr))
    }

    /// The stack is full: the function says so, and nothing crashes.
    fn too_deep(&mut self, i: usize) -> R<()> {
        if self.room() {
            return Ok(());
        }
        let (_, loc, msg) = self.deep[i].clone().unwrap();
        Err(self.panic_at(&loc, msg.as_bytes()))
    }

    fn body(&mut self, fr: &mut Frame, b: &'a HB, deep: Option<usize>) -> R {
        for (k, s) in b.stmts.iter().enumerate() {
            if deep == Some(k) {
                self.too_deep(fr.f)?;
            }
            self.stmt(fr, s)?;
        }
        match &b.tail {
            Some(t) => {
                if deep.is_some_and(|k| k >= b.stmts.len()) {
                    self.too_deep(fr.f)?;
                }
                self.eval(fr, t)
            }
            None => Ok(V::Unit),
        }
    }

    fn block(&mut self, fr: &mut Frame, b: &'a HB) -> R {
        let r = self.body(fr, b, None);
        if self.io.handles {
            self.let_go(fr, b);
        }
        r
    }

    fn call(&mut self, fr: &mut Frame, i: usize, args: &'a [(Mode, TE)]) -> R {
        let mut vals = Vec::with_capacity(args.len());
        let mut back = vec![];
        for (k, (m, a)) in args.iter().enumerate() {
            if *m == Mode::Mut && rooted(a) {
                back.push((k, self.place(fr, a)?));
                vals.push(V::Unit);
            } else {
                vals.push(self.eval(fr, a)?);
            }
        }
        // What can change is taken out of its place and put back after the
        // call. Nothing else can see that place in the meantime.
        for (k, p) in &back {
            vals[*k] = std::mem::replace(self.slot(fr, p)?, V::Unit);
        }
        if self.fns[i].ext {
            return self.outside(i, vals);
        }
        let (r, mut done) = self.invoke(i, vals)?;
        for (k, p) in &back {
            let v = std::mem::replace(&mut done.vars[self.fns[i].params[*k].0], V::Unit);
            *self.slot(fr, p)? = v;
        }
        Ok(r)
    }

    // ---- places ----

    fn path(&mut self, fr: &mut Frame, e: &'a TE) -> R<Path> {
        match &e.kind {
            E::Var(v) => Ok(match &fr.vars[*v] {
                V::At(p) => (**p).clone(),
                _ => Path { var: *v, steps: vec![] },
            }),
            E::Field(b, n) => {
                let mut p = self.path(fr, b)?;
                p.steps.push(Step::Field(self.field(e, &b.ty, n)));
                Ok(p)
            }
            E::Index(b, i) => {
                let mut p = self.path(fr, b)?;
                // the list or the map has to be there before its index is worked out
                if p.steps.iter().any(|s| !matches!(s, Step::Field(_))) {
                    self.spot(fr, &p)?;
                }
                if let Ty::Map(k, _) = &b.ty {
                    let key = self.eval(fr, i)?;
                    p.steps.push(Step::Key(key, k.clone(), i.span));
                } else {
                    let at = self.int(fr, i)?;
                    p.steps.push(Step::Item(at, i.span));
                }
                Ok(p)
            }
            E::Retag(x) => self.path(fr, x),
            _ => unreachable!("not a place"),
        }
    }

    /// A place that is there: a wrong index or a missing key on the way to it
    /// stops the program now, before anything after it is worked out.
    fn place(&mut self, fr: &mut Frame, e: &'a TE) -> R<Path> {
        let p = self.path(fr, e)?;
        if !p.steps.is_empty() {
            self.spot(fr, &p)?;
        }
        Ok(p)
    }

    fn bad_index(&mut self, i: i128, n: usize, span: Span) -> Flow {
        self.panic(span, &format!("index {i} is outside a list of {n}"))
    }

    /// `dy_map_missing`: the key as it is printed, and of a long one the start.
    fn no_key(&mut self, t: &Ty, k: &V, span: Span) -> Flow {
        let mut key = vec![];
        if self.show(&mut key, t, k, true).is_err() {
            return Flow::Stop;
        }
        let mut n = key.len();
        if n > 80 {
            n = 80;
            while n > 0 && key[n] & 0xC0 == 0x80 {
                n -= 1; // not in the middle of a character
            }
        }
        let mut msg = b"this map has no key ".to_vec();
        msg.extend(&key[..n]);
        if n < key.len() {
            msg.extend(b"...");
        }
        let loc = self.src.loc(span);
        self.panic_at(&loc, &msg)
    }

    fn slot<'f>(&mut self, fr: &'f mut Frame, p: &Path) -> R<&'f mut V> {
        let mut at = &mut fr.vars[p.var];
        for s in &p.steps {
            at = match (s, at) {
                (Step::Field(i), V::R(f)) => &mut Rc::make_mut(f)[*i],
                (Step::Item(i, span), V::L(items)) => {
                    if *i < 0 || *i >= items.len() as i128 {
                        return Err(self.bad_index(*i, items.len(), *span));
                    }
                    &mut Rc::make_mut(items)[*i as usize]
                }
                (Step::Key(k, t, span), V::M(m)) => match m.find(k) {
                    Some(i) => &mut Rc::make_mut(m).row[i].as_mut().unwrap().1,
                    None => return Err(self.no_key(t, k, *span)),
                },
                (_, at) => unreachable!("a place in {at:?}"),
            };
        }
        Ok(at)
    }

    fn get(&mut self, fr: &Frame, p: &Path) -> R {
        Ok(self.spot(fr, p)?.clone())
    }

    /// What is at a place, if the place is there.
    fn spot<'f>(&mut self, fr: &'f Frame, p: &Path) -> R<&'f V> {
        let mut at = &fr.vars[p.var];
        for s in &p.steps {
            at = match (s, at) {
                (Step::Field(i), V::R(f)) => &f[*i],
                (Step::Item(i, span), V::L(items)) => {
                    if *i < 0 || *i >= items.len() as i128 {
                        return Err(self.bad_index(*i, items.len(), *span));
                    }
                    &items[*i as usize]
                }
                (Step::Key(k, t, span), V::M(m)) => match m.find(k) {
                    Some(i) => m.value(i),
                    None => return Err(self.no_key(t, k, *span)),
                },
                (_, at) => unreachable!("a place in {at:?}"),
            };
        }
        Ok(at)
    }

    /// A variable or a field of one, without a copy, when nothing has to run for it.
    fn peek<'f>(&mut self, fr: &'f Frame, e: &TE) -> Option<&'f V> {
        match &e.kind {
            E::Var(v) => match &fr.vars[*v] {
                V::At(_) => None,
                x => Some(x),
            },
            E::Field(b, n) => match self.peek(fr, b)? {
                V::R(f) => Some(&f[self.field(e, &b.ty, n)]),
                x => unreachable!("a field of {x:?}"),
            },
            E::Retag(x) => self.peek(fr, x),
            _ => None,
        }
    }

    fn item(&mut self, items: &[V], at: i128, span: Span) -> R {
        if at < 0 || at >= items.len() as i128 {
            return Err(self.bad_index(at, items.len(), span));
        }
        Ok(items[at as usize].clone())
    }

    /// A map to read from.
    fn map_of(&mut self, fr: &mut Frame, e: &'a TE) -> R<Rc<Pairs>> {
        let v = match self.peek(fr, e) {
            Some(v) => v.clone(),
            None => self.eval(fr, e)?,
        };
        match v {
            V::M(m) => Ok(m),
            v => unreachable!("a map that is {v:?}"),
        }
    }

    fn index(&mut self, fr: &mut Frame, b: &'a TE, i: &'a TE) -> R {
        if let Ty::Map(k, _) = &b.ty {
            let m = self.map_of(fr, b)?;
            let key = self.eval(fr, i)?;
            return match m.find(&key) {
                Some(at) => Ok(m.value(at).clone()),
                None => Err(self.no_key(k, &key, i.span)),
            };
        }
        if self.peek(fr, b).is_none() {
            let base = if rooted(b) {
                let p = self.path(fr, b)?;
                self.get(fr, &p)?
            } else {
                self.eval(fr, b)?
            };
            let at = self.int(fr, i)?;
            let V::L(items) = base else { unreachable!() };
            return self.item(&items, at, i.span);
        }
        let at = self.int(fr, i)?;
        match self.peek(fr, b) {
            Some(V::L(items)) if at >= 0 && at < items.len() as i128 => Ok(items[at as usize].clone()),
            Some(V::L(items)) => {
                let n = items.len();
                Err(self.bad_index(at, n, i.span))
            }
            _ => unreachable!(),
        }
    }

    // ---- statements ----

    /// One round of a loop is over: does the loop go on?
    fn round(r: R) -> R<bool> {
        match r {
            Ok(_) | Err(Flow::Continue) => Ok(true),
            Err(Flow::Break) => Ok(false),
            Err(f) => Err(f),
        }
    }

    /// Is it time to look at the rules in this round of a loop?
    fn due(&self, body: &HB, round: i128) -> bool {
        self.has_motors
            && match self.looks.get(&key(body)) {
                None | Some(0) => false,
                Some(1) => true,
                Some(step) => round % *step as i128 == 0,
            }
    }

    fn stmt(&mut self, fr: &mut Frame, s: &'a HS) -> R<()> {
        match s {
            HS::ForPairs(kv, vv, e, body) => {
                // nothing can change the map while the loop goes through it
                let m = self.map_of(fr, e)?;
                for (i, pair) in m.row.iter().enumerate() {
                    if self.due(body, i as i128) {
                        self.look()?;
                    }
                    let Some((k, v)) = pair else { continue };
                    self.checkpoint(fr)?;
                    fr.vars[*kv] = k.clone();
                    fr.vars[*vv] = v.clone();
                    let r = self.block(fr, body);
                    if !Self::round(r)? {
                        break;
                    }
                }
            }
            HS::Let(v, e) => {
                let x = self.eval(fr, e)?;
                fr.vars[*v] = x;
            }
            HS::Assign(p, None, e) => {
                let x = self.eval(fr, e)?;
                if let E::Var(v) = p.kind {
                    if !matches!(fr.vars[v], V::At(_)) {
                        fr.vars[v] = x;
                        return Ok(());
                    }
                }
                let p = self.path(fr, p)?;
                *self.slot(fr, &p)? = x;
            }
            HS::Assign(p, Some(op), e) => {
                let x = self.eval(fr, e)?;
                let to = self.path(fr, p)?;
                let old = self.slot(fr, &to)?;
                if let (V::S(s), V::S(more)) = (&mut *old, &x) {
                    Rc::make_mut(s).extend(more.iter());
                    return Ok(());
                }
                let old = old.clone();
                let new = self.math(op, &p.ty, old, x, p.span)?;
                *self.slot(fr, &to)? = new;
            }
            HS::While(c, b) => loop {
                if self.has_motors {
                    self.look()?;
                }
                self.checkpoint(fr)?;
                if !matches!(c.kind, E::Bool(true)) && !matches!(self.eval(fr, c)?, V::B(true)) {
                    break;
                }
                let r = self.block(fr, b);
                if !Self::round(r)? {
                    break;
                }
            },
            HS::ForRange(v, a, b, closed, body) => {
                let lo = self.int(fr, a)?;
                let mut hi = self.int(fr, b)?;
                if *closed {
                    let Ty::Int(k) = self.base(&a.ty) else { unreachable!() };
                    if hi == k.max() {
                        return Err(self.panic(b.span, "a loop can't end at the largest number of its type"));
                    }
                    hi += 1;
                }
                let mut n = lo;
                while n < hi {
                    if self.due(body, n - lo) {
                        self.look()?;
                    }
                    self.checkpoint(fr)?;
                    fr.vars[*v] = V::I(n);
                    let r = self.block(fr, body);
                    if !Self::round(r)? {
                        break;
                    }
                    n += 1;
                }
            }
            HS::ForItems(v, e, body, _) => {
                // a loop on all cores takes its items in turn here
                if self.fns[fr.f].vars[*v].mutable && rooted(e) {
                    // the variable is the item itself: what is written to it is in the list at once
                    let list = self.path(fr, e)?;
                    let n = match self.get(fr, &list)? {
                        V::L(items) => items.len(),
                        _ => unreachable!(),
                    };
                    for i in 0..n {
                        if self.due(body, i as i128) {
                            self.look()?;
                        }
                        self.checkpoint(fr)?;
                        let mut at = list.clone();
                        at.steps.push(Step::Item(i as i128, e.span));
                        fr.vars[*v] = V::At(Rc::new(at));
                        let r = self.block(fr, body);
                        if !Self::round(r)? {
                            break;
                        }
                    }
                    return Ok(());
                }
                let V::L(items) = self.eval(fr, e)? else { unreachable!() };
                for (i, x) in items.iter().enumerate() {
                    if self.due(body, i as i128) {
                        self.look()?;
                    }
                    self.checkpoint(fr)?;
                    fr.vars[*v] = x.clone();
                    let r = self.block(fr, body);
                    if !Self::round(r)? {
                        break;
                    }
                }
            }
            HS::Every(p, b) => {
                let per = self.float(fr, p)?;
                if !(per > 0.0) {
                    return Err(self.panic(p.span, "the period has to be longer than zero"));
                }
                let mut next = self.clock();
                let mut first = true;
                loop {
                    if !first {
                        let now = self.clock();
                        next += per;
                        if next < now {
                            next = now;
                        }
                        self.sleep(fr, next - now)?;
                    }
                    first = false;
                    if self.has_motors {
                        self.look()?;
                    }
                    self.checkpoint(fr)?;
                    let r = self.block(fr, b);
                    if !Self::round(r)? {
                        break;
                    }
                }
            }
            HS::Assert(c) => {
                let text = &self.src.files[c.span.file as usize].1[c.span.lo as usize..c.span.hi as usize];
                match &c.kind {
                    E::Bin(op, a, b) if !matches!(*op, "&&" | "||") => {
                        let (x, y) = (self.eval(fr, a)?, self.eval(fr, b)?);
                        if !self.compare(op, &a.ty, &x, &y)? && !self.counted() {
                            let mut msg = format!("assert {text}\n    left:  ").into_bytes();
                            self.show(&mut msg, &a.ty, &x, true)?;
                            msg.extend(b"\n    right: ");
                            self.show(&mut msg, &b.ty, &y, true)?;
                            let loc = self.src.loc(c.span);
                            return Err(self.panic_at(&loc, &msg));
                        }
                    }
                    _ => {
                        if !matches!(self.eval(fr, c)?, V::B(true)) && !self.counted() {
                            return Err(self.panic(c.span, &format!("assert {text}")));
                        }
                    }
                }
            }
            HS::Expr(e) => {
                self.eval(fr, e)?;
            }
        }
        Ok(())
    }

    // ---- numbers ----

    fn math(&mut self, op: &str, t: &Ty, a: V, b: V, span: Span) -> R {
        let base;
        let t = match t {
            Ty::Range(n) => {
                base = self.ck.ranges[&**n].base.clone();
                &base
            }
            t => t,
        };
        Ok(match (t, a, b) {
            (Ty::F32, V::F(a), V::F(b)) => {
                let (a, b) = (a as f32, b as f32);
                V::F(match op {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" => a / b,
                    "%" => a % b,
                    _ => unreachable!("`{op}` on floats"),
                } as f64)
            }
            (_, V::F(a), V::F(b)) => V::F(match op {
                "+" => a + b,
                "-" => a - b,
                "*" => a * b,
                "/" => a / b,
                "%" => a % b,
                "to" => crate::units::to(a, b),
                _ => unreachable!("`{op}` on floats"),
            }),
            (Ty::Int(k), V::I(a), V::I(b)) => {
                let (min, max, bits, signed) = (k.min(), k.max(), k.bits as u32, k.signed);
                // the bits of a number, as its type has them
                let wrap = |r: i128| {
                    let r = r & ((1i128 << bits) - 1);
                    if signed && r >> (bits - 1) != 0 {
                        r - (1i128 << bits)
                    } else {
                        r
                    }
                };
                let r = match op {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => match a.checked_mul(b) {
                        Some(r) => r,
                        None => max + 1,
                    },
                    "/" | "%" if b == 0 => return Err(self.panic(span, "division by zero")),
                    "/" => a / b,
                    "%" => return Ok(V::I(a % b)),
                    "<<" | ">>" if b < 0 || b >= bits as i128 => return Err(self.panic(span, "a shift is larger than the number")),
                    "<<" => return Ok(V::I(wrap(a << b))),
                    ">>" => return Ok(V::I(a >> b)),
                    "&" => return Ok(V::I(a & b)),
                    "|" => return Ok(V::I(a | b)),
                    "^" => return Ok(V::I(wrap(a ^ b))),
                    _ => unreachable!("`{op}` on whole numbers"),
                };
                if r < min || r > max {
                    return Err(self.panic(span, &format!("the result of `{op}` is too large for its type")));
                }
                V::I(r)
            }
            (_, V::B(a), V::B(b)) => V::B(match op {
                "&" => a & b,
                "|" => a | b,
                "^" => a ^ b,
                _ => unreachable!("`{op}` on bools"),
            }),
            (t, a, b) => unreachable!("`{op}` on `{t}`: {a:?} and {b:?}"),
        })
    }

    /// `==`, field by field. A value that is nested very deeply fills the stack.
    /// `t` is the type of the two values that the program compares.
    fn equal(&mut self, t: &Ty, a: &V, b: &V) -> R<bool> {
        let all = |g: &mut Self, a: &[V], b: &[V]| -> R<bool> {
            if !g.room() {
                return Err(g.panic_at(&format!("a `{t}`"), b"this value is nested too deeply, the stack is full"));
            }
            for (a, b) in a.iter().zip(b) {
                if !g.equal(t, a, b)? {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        Ok(match (a, b) {
            (V::Unit, V::Unit) => true,
            (V::I(a), V::I(b)) => a == b,
            (V::F(a), V::F(b)) => a == b,
            (V::B(a), V::B(b)) => a == b,
            (V::S(a), V::S(b)) => a == b,
            (V::L(a), V::L(b)) | (V::R(a), V::R(b)) => a.len() == b.len() && all(self, a, b)?,
            (V::E(i, a), V::E(j, b)) => {
                i == j
                    && match (a, b) {
                        (Some(a), Some(b)) => all(self, a, b)?,
                        _ => true,
                    }
            }
            // the same pairs, in whatever order they came
            (V::M(a), V::M(b)) => {
                if a.len() != b.len() {
                    return Ok(false);
                }
                if !self.room() {
                    return Err(self.panic_at(&format!("a `{t}`"), b"this value is nested too deeply, the stack is full"));
                }
                for (k, x) in a.pairs() {
                    let same = match b.find(k) {
                        Some(j) => self.equal(t, x, b.value(j))?,
                        None => false,
                    };
                    if !same {
                        return Ok(false);
                    }
                }
                true
            }
            (a, b) => unreachable!("`==` between {a:?} and {b:?}"),
        })
    }

    fn compare(&mut self, op: &str, t: &Ty, a: &V, b: &V) -> R<bool> {
        use std::cmp::Ordering::*;
        let order = match (a, b) {
            _ if matches!(op, "==" | "!=") => return Ok(self.equal(t, a, b)? == (op == "==")),
            (V::I(a), V::I(b)) => Some(a.cmp(b)),
            (V::F(a), V::F(b)) => a.partial_cmp(b),
            (V::B(a), V::B(b)) => Some(a.cmp(b)),
            (V::S(a), V::S(b)) => Some(a.as_slice().cmp(b.as_slice())),
            (V::E(a, _), V::E(b, _)) => Some(a.cmp(b)),
            _ => unreachable!("`{op}` between {a:?} and {b:?}"),
        };
        Ok(match (op, order) {
            (_, None) => false,
            ("<", Some(o)) => o == Less,
            (">", Some(o)) => o == Greater,
            ("<=", Some(o)) => o != Greater,
            (">=", Some(o)) => o != Less,
            _ => unreachable!("`{op}`"),
        })
    }

    fn int(&mut self, fr: &mut Frame, e: &'a TE) -> R<i128> {
        match self.eval(fr, e)? {
            V::I(n) => Ok(n),
            v => unreachable!("a whole number that is {v:?}"),
        }
    }

    fn float(&mut self, fr: &mut Frame, e: &'a TE) -> R<f64> {
        match self.eval(fr, e)? {
            V::F(f) => Ok(f),
            v => unreachable!("a number that is {v:?}"),
        }
    }

    // ---- expressions ----

    fn eval(&mut self, fr: &mut Frame, e: &'a TE) -> R {
        Ok(match &e.kind {
            E::Map(pairs) => {
                let mut m = Pairs::default();
                if !pairs.is_empty() {
                    m.room(pairs.len());
                }
                for (k, v) in pairs {
                    let (k, v) = (self.eval(fr, k)?, self.eval(fr, v)?);
                    m.put(k, v);
                }
                V::M(Rc::new(m))
            }
            E::Closure(i, has) => {
                let mut vals = Vec::with_capacity(has.len());
                for h in has {
                    vals.push(self.eval(fr, h)?);
                }
                V::Fn(*i, (!vals.is_empty()).then(|| held(vals)))
            }
            E::CallValue(f, args) => {
                // the value is read first: working out what it is called with can't swap it for another
                let V::Fn(i, has) = self.eval(fr, f)? else { unreachable!() };
                let mut vals = Vec::with_capacity(self.fns[i].params.len());
                if let Some(has) = &has {
                    vals.extend(has.iter().cloned());
                }
                for a in args {
                    vals.push(self.eval(fr, a)?);
                }
                if self.fns[i].ext {
                    return self.outside(i, vals);
                }
                self.invoke(i, vals)?.0
            }
            E::Unit => V::Unit,
            E::Int(n) => match e.ty {
                Ty::F64 | Ty::F32 | Ty::Qty(_) => V::F(*n as f64),
                _ => V::I(*n),
            },
            E::Float(f) => V::F(if e.ty == Ty::F32 { *f as f32 as f64 } else { *f }),
            E::Bool(b) => V::B(*b),
            E::Str(s) => V::S(Rc::new(s.as_bytes().to_vec())),
            E::Interp(parts) => {
                let mut t = vec![];
                for p in parts {
                    match p {
                        HPart::Text(s) => t.extend(s.bytes()),
                        HPart::Value(v) => {
                            let x = self.eval(fr, v)?;
                            self.show(&mut t, &v.ty, &x, false)?;
                        }
                    }
                }
                V::S(Rc::new(t))
            }
            E::Var(v) => match &fr.vars[*v] {
                V::At(p) => {
                    let p = p.clone();
                    self.get(fr, &p)?
                }
                x => x.clone(),
            },
            E::Field(b, n) => {
                if let Some(x) = self.peek(fr, e) {
                    return Ok(x.clone());
                }
                if rooted(e) {
                    let p = self.path(fr, e)?;
                    return self.get(fr, &p);
                }
                match self.eval(fr, b)? {
                    V::R(f) => f[self.field(e, &b.ty, n)].clone(),
                    x => unreachable!("a field of {x:?}"),
                }
            }
            E::Index(b, i) => self.index(fr, b, i)?,
            E::Move(v) => match &fr.vars[*v] {
                V::At(p) => {
                    let p = p.clone();
                    std::mem::replace(self.slot(fr, &p)?, V::Unit)
                }
                _ => std::mem::replace(&mut fr.vars[*v], V::Unit),
            },
            E::Copy(x) => {
                let v = self.eval(fr, x)?;
                self.copied(&x.ty, &v)?
            }
            E::Retag(x) => self.eval(fr, x)?,
            E::Neg(x) => match self.eval(fr, x)? {
                V::I(n) => self.math("-", &e.ty, V::I(0), V::I(n), e.span)?,
                V::F(f) => V::F(-f),
                v => unreachable!("minus {v:?}"),
            },
            E::Not(x) => match self.eval(fr, x)? {
                V::B(b) => V::B(!b),
                v => unreachable!("not {v:?}"),
            },
            E::Bin(op @ ("&&" | "||"), a, b) => match self.eval(fr, a)? {
                V::B(x) if x == (*op == "&&") => self.eval(fr, b)?,
                x => x,
            },
            E::Bin(op, a, b) => {
                let (x, y) = (self.eval(fr, a)?, self.eval(fr, b)?);
                if matches!(*op, "==" | "!=" | "<" | ">" | "<=" | ">=") {
                    return Ok(V::B(self.compare(op, &a.ty, &x, &y)?));
                }
                if let (V::S(x), V::S(y)) = (&x, &y) {
                    let mut t = Vec::with_capacity(x.len() + y.len());
                    t.extend(x.iter());
                    t.extend(y.iter());
                    return Ok(V::S(Rc::new(t)));
                }
                self.math(op, &e.ty, x, y, e.span)?
            }
            E::Call(i, args) => self.call(fr, *i, args)?,
            E::Prim(p, args) => self.prim(fr, p, args, e)?,
            E::New(fields) => {
                let order = match self.order.get(&key(e)) {
                    Some(o) => o.clone(),
                    None => {
                        let all = self.fields(&e.ty);
                        let o = Rc::new(fields.iter().map(|(n, _)| all.iter().position(|f| f.0 == *n).unwrap()).collect::<Vec<_>>());
                        self.order.insert(key(e), o.clone());
                        o
                    }
                };
                let mut vals = vec![V::Unit; fields.len()];
                for ((_, x), at) in fields.iter().zip(order.iter()) {
                    vals[*at] = self.eval(fr, x)?;
                }
                V::R(held(vals))
            }
            E::Variant(i, args) => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval(fr, a)?);
                }
                V::E(*i as u32, (!vals.is_empty()).then(|| held(vals)))
            }
            E::List(items) => {
                let mut vals = Vec::with_capacity(items.len());
                for a in items {
                    vals.push(self.eval(fr, a)?);
                }
                V::L(held(vals))
            }
            E::Repeat(x, n) => {
                let (x, count) = (self.eval(fr, x)?, self.eval(fr, n)?);
                let count = match (&e.ty, count) {
                    (Ty::Array(_, k), _) => *k as i128,
                    (_, V::I(count)) => count,
                    _ => unreachable!(),
                };
                if count < 0 {
                    return Err(self.panic(n.span, "a list can't have less than zero items"));
                }
                let mut items = vec![];
                // more than this is no list that a test fills
                if count > 1 << 30 || items.try_reserve_exact(count as usize).is_err() {
                    return Err(self.panic_at("memory", b"out of memory"));
                }
                match &e.ty {
                    // each item is a copy of its own
                    Ty::List(t) if self.has_map(t) => {
                        for _ in 0..count {
                            items.push(self.copied(t, &x)?);
                        }
                    }
                    _ => items.resize(count as usize, x),
                }
                V::L(held(items))
            }
            E::If(c, a, b) => match self.eval(fr, c)? {
                V::B(true) => self.block(fr, a)?,
                _ => self.block(fr, b)?,
            },
            // nothing is freed one by one here, so an arena is a block
            E::Block(b) | E::Arena(b) => self.block(fr, b)?,
            E::Match(x, _, arms) => {
                let v = self.eval(fr, x)?;
                for (i, (p, b)) in arms.iter().enumerate() {
                    if i + 1 == arms.len() || self.fits(p, &v, &x.ty) {
                        self.bind(fr, p, &v);
                        let r = self.block(fr, b);
                        if self.io.handles {
                            self.unbind(fr, p);
                        }
                        return r;
                    }
                }
                unreachable!("a match without arms")
            }
            E::Within(d, a, b) => {
                let limit = self.float(fr, d)?;
                if limit.is_nan() {
                    return Err(self.panic(d.span, "the time limit is not a number"));
                }
                let end = self.clock() + limit;
                let me = fr.ends.len();
                fr.ends.push(end);
                let r = self.block(fr, a);
                fr.ends.truncate(me);
                match r {
                    // the block may have spent its time where nothing looks at the clock
                    Ok(v) if self.clock() < end => v,
                    Ok(_) => self.block(fr, b)?,
                    Err(Flow::Late(i)) if i == me => self.block(fr, b)?,
                    Err(f) => return Err(f),
                }
            }
            E::Try(x) => match self.eval(fr, x)? {
                V::E(0, v) => v.map_or(V::Unit, |v| v[0].clone()),
                V::E(_, v) => return Err(Flow::Return(V::E(1, if x.ty.as_result().is_some() { v } else { None }))),
                v => unreachable!("`?` on {v:?}"),
            },
            E::Else(x, b) => match self.eval(fr, x)? {
                V::E(0, v) => v.map_or(V::Unit, |v| v[0].clone()),
                _ => self.block(fr, b)?,
            },
            E::Cast(x) => {
                let v = self.eval(fr, x)?;
                match (v, &x.ty, &e.ty) {
                    (V::I(n), _, Ty::Int(k)) if n < k.min() || n > k.max() => return Err(self.panic(e.span, "this number doesn't fit in the new type")),
                    (V::F(f), _, Ty::Int(k)) => {
                        let (lo, hi) = (k.min() as f64, if k.bits == 64 { k.max() as f64 - 1.0 } else { k.max() as f64 });
                        if !((f >= lo || f > lo - 1.0) && f < hi + 1.0) {
                            return Err(self.panic(e.span, "this number doesn't fit in the new type"));
                        }
                        V::I(if k.signed { f as i64 as i128 } else { f as u64 as i128 })
                    }
                    (V::B(b), _, Ty::Int(_)) => V::I(b as i128),
                    (V::I(n), Ty::Int(k), Ty::F32) => V::F(if k.signed { n as i64 as f32 } else { n as u64 as f32 } as f64),
                    (V::I(n), Ty::Int(k), _) if !matches!(e.ty, Ty::Int(_)) => V::F(if k.signed { n as i64 as f64 } else { n as u64 as f64 }),
                    (V::F(f), _, Ty::F32) => V::F(f as f32 as f64),
                    (v, _, _) => v,
                }
            }
            E::Return(x) => {
                let v = self.eval(fr, x)?;
                return Err(Flow::Return(v));
            }
            E::Break => return Err(Flow::Break),
            E::Continue => return Err(Flow::Continue),
        })
    }

    fn fits(&mut self, p: &HP, v: &V, t: &Ty) -> bool {
        match (p, v) {
            (HP::Wild | HP::Bind(_), _) => true,
            (HP::Int(a, b), V::I(n)) => {
                let Ty::Int(k) = self.base(t) else { unreachable!() };
                // a pattern may lie outside the type, so stay inside it
                *n >= (*a).max(k.min()) && *n <= (*b).min(k.max())
            }
            (HP::Bool(b), V::B(x)) => b == x,
            (HP::Str(s), V::S(x)) => s.as_bytes() == x.as_slice(),
            (HP::Or(all), _) => all.iter().any(|p| self.fits(p, v, t)),
            (HP::Variant(i, subs), V::E(tag, parts)) => {
                if *i as u32 != *tag {
                    return false;
                }
                let Some(parts) = parts else { return true };
                let tys = self.variants(t)[*i].1.clone();
                subs.iter().zip(parts.iter()).zip(&tys).all(|((p, v), t)| self.fits(p, v, t))
            }
            (_, v) => unreachable!("a pattern for {v:?}"),
        }
    }

    fn bind(&mut self, fr: &mut Frame, p: &HP, v: &V) {
        match (p, v) {
            (HP::Bind(x), _) => fr.vars[*x] = v.clone(),
            (HP::Variant(_, subs), V::E(_, Some(parts))) => subs.iter().zip(parts.iter()).for_each(|(p, v)| self.bind(fr, p, v)),
            _ => {}
        }
    }

    /// The list that a built-in function changes.
    fn list<'f>(&mut self, fr: &'f mut Frame, p: &Path) -> R<&'f mut Vec<V>> {
        match self.slot(fr, p)? {
            V::L(items) => Ok(&mut Rc::make_mut(items).0),
            v => unreachable!("a list that is {v:?}"),
        }
    }

    fn prim(&mut self, fr: &mut Frame, p: &str, args: &'a [TE], e: &'a TE) -> R {
        Ok(match p {
            "print" => {
                let v = self.eval(fr, &args[0])?;
                if let V::S(s) = &v {
                    self.line(s);
                } else {
                    let mut t = vec![];
                    self.show(&mut t, &args[0].ty, &v, false)?;
                    self.line(&t);
                }
                V::Unit
            }
            // a round that keeps its time: the checker has looked at it, here it is a block
            "steady" => self.eval(fr, &args[0])?,
            "panic" => {
                let V::S(s) = self.eval(fr, &args[0])? else { unreachable!() };
                let loc = self.src.loc(e.span);
                return Err(self.panic_at(&loc, &s));
            }
            "now" => V::F(self.clock()),
            "setting" => {
                let E::Int(k) = args[0].kind else { unreachable!() };
                self.settings[k as usize].clone()
            }
            "setting_given" => {
                let E::Int(k) = args[0].kind else { unreachable!() };
                self.settings[k as usize] = self.eval(fr, &args[1])?;
                V::Unit
            }
            "program_ends" | "program_crashes" => {
                if self.has_motors {
                    self.shut_down(p == "program_crashes")?;
                }
                V::Unit
            }
            "sleep" => {
                let d = self.float(fr, &args[0])?;
                if d.is_nan() {
                    return Err(self.panic(e.span, "the time to sleep is not a number"));
                }
                self.sleep(fr, d)?;
                V::Unit
            }
            "push" => {
                let to = self.place(fr, &args[0])?;
                let v = self.eval(fr, &args[1])?;
                self.list(fr, &to)?.push(v);
                V::Unit
            }
            "pop" => {
                let to = self.place(fr, &args[0])?;
                match self.list(fr, &to)?.pop() {
                    Some(v) => some(v),
                    None => NONE,
                }
            }
            "clear" => {
                let to = self.place(fr, &args[0])?;
                self.list(fr, &to)?.clear();
                V::Unit
            }
            "reserve" => {
                let to = self.place(fr, &args[0])?;
                let n = self.int(fr, &args[1])?;
                if n < 0 || n > 1 << 47 {
                    return Err(self.panic(e.span, "can't make room for this many items"));
                }
                self.list(fr, &to)?;
                V::Unit
            }
            "swap" => {
                let to = self.place(fr, &args[0])?;
                let (i, j) = (self.int(fr, &args[1])?, self.int(fr, &args[2])?);
                let n = self.list(fr, &to)?.len();
                for at in [i, j] {
                    if at < 0 || at >= n as i128 {
                        return Err(self.bad_index(at, n, e.span));
                    }
                }
                self.list(fr, &to)?.swap(i as usize, j as usize);
                V::Unit
            }
            "len" => match self.peek(fr, &args[0]) {
                Some(V::L(items)) => V::I(items.len() as i128),
                Some(V::S(s)) => V::I(s.len() as i128),
                Some(V::M(m)) => V::I(m.len() as i128),
                _ => match self.eval(fr, &args[0])? {
                    V::L(items) => V::I(items.len() as i128),
                    V::S(s) => V::I(s.len() as i128),
                    V::M(m) => V::I(m.len() as i128),
                    v => unreachable!("the length of {v:?}"),
                },
            },
            // the value first, as in every assignment, then the map and the key
            "map_put" => {
                let v = self.eval(fr, &args[2])?;
                let to = self.place(fr, &args[0])?;
                let k = self.eval(fr, &args[1])?;
                let V::M(m) = self.slot(fr, &to)? else { unreachable!() };
                Rc::make_mut(m).put(k, v);
                V::Unit
            }
            "map_has" => {
                let m = self.map_of(fr, &args[0])?;
                let k = self.eval(fr, &args[1])?;
                V::B(m.find(&k).is_some())
            }
            // a copy of the value, or nothing
            "map_get" => {
                let Ty::Map(_, x) = &args[0].ty else { unreachable!() };
                let m = self.map_of(fr, &args[0])?;
                let k = self.eval(fr, &args[1])?;
                match m.find(&k) {
                    Some(at) => some(self.copied(x, m.value(at))?),
                    None => NONE,
                }
            }
            // the value goes to the caller
            "map_remove" => {
                let to = self.place(fr, &args[0])?;
                let k = self.eval(fr, &args[1])?;
                let V::M(m) = self.slot(fr, &to)? else { unreachable!() };
                match m.find(&k) {
                    Some(_) => some(Rc::make_mut(m).take(&k).unwrap()),
                    None => NONE,
                }
            }
            "map_clear" => {
                let to = self.place(fr, &args[0])?;
                let V::M(m) = self.slot(fr, &to)? else { unreachable!() };
                match Rc::get_mut(m) {
                    Some(m) => m.reset(),
                    None => *m = Rc::new(Pairs { row: vec![], at: HashMap::new(), cap: m.cap }),
                }
                V::Unit
            }
            "map_keys" => {
                let m = self.map_of(fr, &args[0])?;
                V::L(held(m.pairs().map(|p| p.0.clone()).collect()))
            }
            "sum" | "dot" => {
                let V::L(a) = self.eval(fr, &args[0])? else { unreachable!() };
                let b = match args.get(1) {
                    Some(x) => match self.eval(fr, x)? {
                        V::L(b) => Some(b),
                        _ => unreachable!(),
                    },
                    None => None,
                };
                if b.as_ref().is_some_and(|b| b.len() != a.len()) {
                    return Err(self.panic(e.span, "`dot` needs two lists of the same length"));
                }
                let t = self.base(&e.ty);
                if let Ty::Int(_) = t {
                    let mut r = V::I(0);
                    for (i, x) in a.iter().enumerate() {
                        let x = match &b {
                            Some(b) => self.math("*", &t, x.clone(), b[i].clone(), e.span)?,
                            None => x.clone(),
                        };
                        r = self.math("+", &t, r, x, e.span)?;
                    }
                    return Ok(r);
                }
                // in eight lanes, as the C code adds them
                let single = t == Ty::F32;
                let cut = |x: f64| if single { x as f32 as f64 } else { x };
                let item = |i: usize| {
                    let at = |l: &Rc<Items>| if let V::F(x) = l[i] { x } else { 0.0 };
                    match &b {
                        Some(b) => cut(at(&a) * at(b)),
                        None => at(&a),
                    }
                };
                let (mut s, mut r, mut i, n) = ([0.0f64; 8], 0.0f64, 0, a.len());
                while i + 8 <= n {
                    (0..8).for_each(|k| s[k] = cut(s[k] + item(i + k)));
                    i += 8;
                }
                while i < n {
                    r = cut(r + item(i));
                    i += 1;
                }
                (0..8).for_each(|k| r = cut(r + s[k]));
                V::F(r)
            }
            "byte" => {
                let V::S(s) = self.eval(fr, &args[0])? else { unreachable!() };
                let i = self.int(fr, &args[1])?;
                if i < 0 || i >= s.len() as i128 {
                    return Err(self.bad_index(i, s.len(), e.span));
                }
                V::I(s[i as usize] as i128)
            }
            "slice" => {
                let V::S(s) = self.eval(fr, &args[0])? else { unreachable!() };
                let (a, b) = (self.int(fr, &args[1])?, self.int(fr, &args[2])?);
                if !(a >= 0 && a <= b && b <= s.len() as i128) {
                    return Err(self.panic(e.span, "this slice goes outside the text"));
                }
                V::S(Rc::new(s[a as usize..b as usize].to_vec()))
            }
            "clamp" | "check" | "in_range" => {
                let t = if p == "check" { e.ty.as_option().unwrap().clone() } else { e.ty.clone() };
                let Ty::Range(n) = &t else { unreachable!() };
                let r = self.ck.ranges[&**n].clone();
                let v = self.eval(fr, &args[0])?;
                let single = r.base == Ty::F32;
                let bound = |c: Const| match c {
                    Const::I(n) => V::I(n),
                    Const::F(f) => V::F(if single { f as f32 as f64 } else { f }),
                    Const::B(b) => V::B(b),
                };
                let (lo, hi) = (bound(r.lo), bound(r.hi));
                let inside = self.compare(">=", &r.base, &v, &lo)? && self.compare("<=", &r.base, &v, &hi)?;
                match p {
                    "check" if inside => some(v),
                    "check" => NONE,
                    "in_range" if inside => v,
                    "in_range" => return Err(self.panic(e.span, "a value left its range")),
                    _ if matches!(v, V::F(f) if f.is_nan()) => return Err(self.panic(e.span, "this is not a number, so it can't be limited")),
                    _ if self.compare("<", &r.base, &v, &lo)? => lo,
                    _ if self.compare(">", &r.base, &v, &hi)? => hi,
                    _ => v,
                }
            }
            "abs" => match self.eval(fr, &args[0])? {
                V::I(n) if n < 0 => self.math("-", &e.ty, V::I(0), V::I(n), e.span)?,
                V::F(f) => V::F(f.abs()),
                v => v,
            },
            "min" | "max" => {
                let (a, b) = (self.eval(fr, &args[0])?, self.eval(fr, &args[1])?);
                // `b < a ? b : a`, and `b > a ? b : a`
                if self.compare(if p == "min" { "<" } else { ">" }, &e.ty, &b, &a)? {
                    b
                } else {
                    a
                }
            }
            "turn_scale" => {
                let mut v = [0.0; 4];
                for (k, a) in args.iter().enumerate() {
                    v[k] = self.float(fr, a)?;
                }
                let n = v[0] * v[0] + v[1] * v[1] + v[2] * v[2] + v[3] * v[3];
                if !(n > 0.98 * 0.98 && n < 1.02 * 1.02) {
                    return Err(self.panic(e.span, "these four numbers are no turn: together they have to be 1 long"));
                }
                V::F(2.0 / n)
            }
            "atan2" => {
                let (y, x) = (self.float(fr, &args[0])?, self.float(fr, &args[1])?);
                V::F(y.atan2(x))
            }
            // the rest is in the C library under its own name
            "sqrt" | "floor" | "ceil" | "round" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "exp" | "ln" => {
                let x = self.float(fr, &args[0])?;
                V::F(match p {
                    "sqrt" => x.sqrt(),
                    "floor" => x.floor(),
                    "ceil" => x.ceil(),
                    "round" => x.round(),
                    "sin" => x.sin(),
                    "cos" => x.cos(),
                    "tan" => x.tan(),
                    "asin" => x.asin(),
                    "acos" => x.acos(),
                    "atan" => x.atan(),
                    "exp" => x.exp(),
                    _ => x.ln(),
                })
            }
            _ if io::PRIMS.contains(&p) => self.io_prim(fr, p, args, e)?,
            _ => unreachable!("`{p}` is not run here, and `able` should have said so"),
        })
    }
}
