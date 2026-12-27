//! Turns the checked program into C.

use crate::ast::{Mode, Role, Stmt, EK};
use crate::check::{is_place, Checker, Const};
use crate::diag::{Sources, Span};
use crate::hir::*;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

mod io;
mod ros2;
mod settings;
mod sim;
pub use ros2::Node;

#[derive(Clone)]
struct Drop {
    c: String,
    ty: Ty,
    /// Set for variables that are given away on some path.
    flag: Option<String>,
    /// Something else to do here instead of freeing a value.
    code: Option<String>,
}

/// An item of a list that keeps its fields in columns. It has no address.
#[derive(Clone)]
struct Cell {
    list: Ty,
    p: String,
    cap: String,
    i: String,
}

#[derive(Clone, PartialEq)]
enum Kind {
    Plain,
    Loop,
    Within { end: String, label: String },
}

struct Scope {
    kind: Kind,
    drops: Vec<Drop>,
}

pub struct Gen<'a> {
    ck: &'a mut Checker,
    src: &'a Sources,
    names: HashMap<Ty, String>,
    order: Vec<Ty>,
    helpers: Vec<(&'static str, Ty)>,
    asked: HashSet<(&'static str, Ty)>,
    /// The pairs of each map type. They come after every other type, since a
    /// pair holds its key and its value whole.
    pairs: String,
    /// Set when a helper looks at the stack, as a function that calls itself does.
    deep_values: bool,
    out: String,
    fnames: Vec<String>,
    vars: Vec<Var>,
    ret: Ty,
    scopes: Vec<Scope>,
    n: usize,
    /// Loop variables that stand for an item in columns.
    cells: HashMap<usize, Cell>,
    /// Bodies of parallel loops, which become functions of their own.
    extra: String,
    loops: usize,
    release: bool,
    /// Variables that a call changes, so their address is needed.
    lent: HashSet<usize>,
    /// For a function that can call itself: its body, the statement in front
    /// of which it looks at the stack, and the line that does.
    deep: Option<(*const HB, usize, String)>,
    /// What is known about whole numbers that never change after they are set.
    known: HashMap<usize, (i128, i128)>,
    /// Places where a list is read or written inside a loop that was shown,
    /// before its first round, to stay inside that list.
    sure: HashSet<(u32, u32, u32)>,
    /// The fields a function uses of a parameter, if it doesn't use all.
    touched: HashMap<(usize, usize), Option<HashSet<String>>>,
    /// Programs that drive motors look at the rules in every round of a loop.
    motors: bool,
    /// How many steps a function takes at most, if that is known.
    costs: Vec<Option<u64>>,
    /// How often each loop looks at the rules of the motors, by its body:
    /// never, every round, or every so many rounds.
    looks: HashMap<usize, u64>,
    /// A test program has no robot: motors only remember what they got, and
    /// sensors read what the test gave them.
    tests: bool,
    tape: Tape,
    tape_head: Vec<String>,
    /// For each recording that a test names: the sensors it has readings of, and how many.
    recs: Vec<Vec<(String, usize)>>,
    /// What a recording has differently from the program.
    wrong: Vec<String>,
    /// A test gave a reading a rate, so the tests have a world that moves on with their clock.
    world: bool,
    /// A group is one function in C, which is told the case as a number. A
    /// ROS 2 node and a simulator have each one of a group by its own name.
    by_case: bool,
    ros: bool,
}

/// `v`, `v + k`, `k + v` or `v - k`: it goes up by one when `v` does.
fn steps_with(e: &TE, v: usize, fixed: &dyn Fn(usize) -> bool) -> bool {
    if e.ty != Ty::Int(INT) {
        return false;
    }
    match &e.kind {
        E::Var(x) => *x == v,
        E::Bin("+", a, b) => steps_with(a, v, fixed) && still(b, v, fixed) || still(a, v, fixed) && steps_with(b, v, fixed),
        E::Bin("-", a, b) => steps_with(a, v, fixed) && still(b, v, fixed),
        _ => false,
    }
}

/// Whole numbers and variables that the loop over `v` leaves alone.
fn still(e: &TE, v: usize, fixed: &dyn Fn(usize) -> bool) -> bool {
    if e.ty != Ty::Int(INT) {
        return false;
    }
    match &e.kind {
        E::Int(_) => true,
        E::Var(x) => *x != v && fixed(*x),
        E::Bin("+" | "-" | "*", a, b) => still(a, v, fixed) && still(b, v, fixed),
        _ => false,
    }
}

macro_rules! ln {
    ($g:expr, $($t:tt)*) => { writeln!($g.out, $($t)*).unwrap() };
}

fn c_text(s: &str) -> String {
    let mut o = String::from("\"");
    for b in s.bytes() {
        match b {
            b'"' => o += "\\\"",
            b'\\' => o += "\\\\",
            b'\n' => o += "\\n",
            b'?' => o += "\\?",
            32..=126 => o.push(b as char),
            _ => write!(o, "\\{b:03o}").unwrap(),
        }
    }
    o + "\""
}

fn float(f: f64, single: bool) -> String {
    // a sum of fixed numbers can be more than a float holds
    if f.is_nan() {
        return "NAN".into();
    }
    if f.is_infinite() || (single && (f as f32).is_infinite()) {
        return if f < 0.0 { "(-INFINITY)" } else { "INFINITY" }.into();
    }
    let s = if single { format!("{:?}f", f as f32) } else { format!("{f:?}") };
    if f.is_sign_negative() { format!("({s})") } else { s }
}

fn int(n: i128, k: IK) -> String {
    if k == INT {
        return if n == i64::MIN as i128 {
            "INT64_MIN".into()
        } else if n < 0 {
            format!("({n}LL)")
        } else {
            format!("{n}LL")
        };
    }
    if k.bits == 64 {
        return format!("{n}ULL");
    }
    format!("(({}){n}LL)", c_int(k))
}

fn c_int(k: IK) -> String {
    format!("{}int{}_t", if k.signed { "" } else { "u" }, k.bits)
}

/// Reading this twice, or a little later, gives the same value as long as
/// nothing else runs in between.
fn pure(e: &TE) -> bool {
    match &e.kind {
        E::Unit | E::Int(_) | E::Float(_) | E::Bool(_) | E::Str(_) | E::Var(_) => true,
        E::Field(a, _) | E::Neg(a) | E::Not(a) | E::Cast(a) | E::Retag(a) => pure(a),
        E::Index(a, b) => pure(a) && pure(b),
        E::Bin(_, a, b) => e.ty != Ty::Str && pure(a) && pure(b),
        E::Prim(p, v) => !matches!(*p, "print" | "panic" | "now" | "sleep" | "push" | "pop" | "clear" | "swap" | "reserve" | "slice" | "check") && !io::PRIMS.contains(p) && !(p.starts_with("map_") && *p != "map_has") && v.iter().all(pure),
        _ => false,
    }
}

/// A duration that is written out, and is a number.
fn written(e: &TE) -> bool {
    match &e.kind {
        E::Float(v) => !v.is_nan(),
        E::Retag(x) => written(x),
        _ => false,
    }
}

fn constant(e: &TE) -> bool {
    match &e.kind {
        E::Unit | E::Int(_) | E::Float(_) | E::Bool(_) | E::Str(_) => true,
        E::Retag(x) => constant(x),
        _ => false,
    }
}

/// How many changes of a motor are kept for `sent(name, 200ms)`.
pub const PAST: usize = 128;
/// How many readings one test can give to one sensor.
const GIVEN: usize = 64;

/// How many of them a sensor with `fresh` keeps the last reading for.
const KEPT: usize = 64;

/// Is row `i` of a sensor's table the one for these values? `t` is the table of
/// a test, `s` the one with the last readings.
fn same_key(table: &str, name: &str, args: &[String]) -> String {
    if args.is_empty() {
        return "true".into();
    }
    let parts: Vec<String> = args.iter().enumerate().map(|(k, a)| format!("{table}_{name}.key[i][{k}] == (double)({a})")).collect();
    parts.join(" && ")
}

fn c_name(i: usize, f: &FnInst) -> String {
    format!("f{i}_{}", if f.test { "test".into() } else { f.name.replace('.', "_").replace('\'', "__") })
}

/// Gives the settings that go above the runtime, and the program itself.
/// What a library is for: C code that calls it, the firmware of a
/// microcontroller, a ROS 2 node, or Python with a simulator behind it.
#[derive(Clone, Copy, PartialEq)]
pub enum For {
    C,
    Mcu,
    Ros2,
    Sim,
}

/// A program that writes its run down, or one that gets a run back.
#[derive(Clone, Copy, PartialEq)]
pub enum Tape {
    No,
    Record,
    Replay,
}

pub struct Made {
    /// What the program has from C, as a recording of it says at its top.
    pub tape: Vec<String>,
    /// Recordings that tests name and that are of another program.
    pub wrong: Vec<String>,
    pub settings: String,
    pub body: String,
    pub header: String,
    pub python: String,
    pub node: Option<Result<Node, Vec<String>>>,
    /// For running the program without C: what `open_loop` decided for each loop.
    pub looks: HashMap<usize, u64>,
}

pub fn generate(ck: &mut Checker, src: &Sources, tests: bool, release: bool, lib: Option<&str>, use_: For, tape: Tape) -> Made {
    let mcu = use_ == For::Mcu;
    let mut g = Gen {
        ck,
        src,
        ros: use_ == For::Ros2,
        by_case: !matches!(use_, For::Ros2 | For::Sim),
        names: HashMap::new(),
        order: vec![],
        helpers: vec![],
        asked: HashSet::new(),
        pairs: String::new(),
        deep_values: false,
        out: String::new(),
        fnames: vec![],
        vars: vec![],
        ret: Ty::Unit,
        scopes: vec![],
        n: 0,
        cells: HashMap::new(),
        extra: String::new(),
        loops: 0,
        release,
        lent: HashSet::new(),
        deep: None,
        known: HashMap::new(),
        sure: HashSet::new(),
        touched: HashMap::new(),
        motors: false,
        costs: vec![],
        looks: HashMap::new(),
        tests,
        tape,
        tape_head: vec![],
        recs: vec![],
        wrong: vec![],
        world: false,
    };
    let insts = std::mem::take(&mut g.ck.insts);
    g.motors = insts.iter().any(|f| matches!(f.role, Role::Motor(..)));
    g.world = tests && insts.iter().any(|f| f.name.contains("'rate'"));
    let at_crash: Vec<String> = insts.iter().filter(|f| matches!(f.role, Role::Motor(_, _, true))).map(|f| f.name.clone()).collect();
    // the name of each sensor, and what has to be forgotten between two tests
    let sensors: Vec<(String, &str)> = insts
        .iter()
        .filter(|f| f.ret != Ty::Unit)
        .filter_map(|f| match f.role {
            Role::Sensor(true) if f.params.is_empty() => Some((f.name.clone(), ".any = false")),
            Role::Sensor(true) => Some((f.name.clone(), ".n = 0")),
            Role::Sensor(false) => Some((f.name.clone(), "")),
            _ => None,
        })
        .collect();
    let insts_names: Vec<String> = insts.iter().map(|f| if f.test { String::new() } else { f.name.clone() }).collect();
    g.fnames = insts.iter().enumerate().map(|(i, f)| c_name(i, f)).collect();
    g.find_touched(&insts);
    g.costs = vec![None; insts.len()];
    for _ in 0..if g.motors { 5 } else { 0 } {
        // a function needs the cost of the ones it calls, so go over them again
        for (i, f) in insts.iter().enumerate().filter(|(_, f)| !f.ext) {
            g.known.clear();
            g.vars = f.vars.clone();
            g.costs[i] = g.work(&f.body);
        }
    }
    let mut protos = String::new();
    let mut code = String::new();
    let mut deep = false;
    // the sensors that a test can give a recording to: the ones that are asked without values
    let bare: Vec<&FnInst> = insts.iter().filter(|f| tests && matches!(f.role, Role::Sensor(_)) && f.params.is_empty() && f.ret != Ty::Unit).collect();
    let tapes = std::mem::take(&mut g.ck.tapes);
    for (k, r) in tapes.iter().enumerate().filter(|_| tests) {
        protos.push_str(&g.recorded(k, r, &bare));
    }
    g.ck.tapes = tapes;
    let bare: Vec<String> = bare.iter().map(|f| f.name.clone()).collect();
    if g.world {
        protos.push_str("static void dy_world(void);\nstatic double dy_world_at;\n");
    }
    for (i, f) in insts.iter().enumerate() {
        let sig = g.signature(i, f);
        if f.ext {
            let (proto, body) = g.outside(i, f);
            writeln!(protos, "{proto}\n{sig};").unwrap();
            writeln!(code, "{sig} {{\n{body}\n}}\n").unwrap();
            continue;
        }
        writeln!(protos, "{sig};").unwrap();
        // a list helper only gets back to itself through a function of the program, which looks
        if g.ck.reach(i).contains(&i) && !f.name.ends_with("'list") {
            // One that never stops calling itself ends with a message, not with a crash.
            // It looks at the stack before the first statement that can lead back to
            // it, so a call that returns before that costs nothing.
            let back = |e: &TE| match &e.kind {
                E::Call(to, _) => *to == i || g.ck.reach(*to).contains(&i),
                // a call through a value may come back here if one of the functions it can reach does
                E::CallValue(f, _) => g.ck.targets(&f.ty).iter().any(|(to, _)| *to == i || g.ck.reach(*to).contains(&i)),
                _ => false,
            };
            let mut first = None;
            for (k, part) in f.body.stmts.iter().map(|s| HB { stmts: vec![s.clone()], tail: None }).chain(f.body.tail.iter().map(|t| HB { stmts: vec![], tail: Some(t.clone()) })).enumerate() {
                let mut found = None;
                visit(&part, &mut |e| {
                    if found.is_none() && back(e) {
                        found = Some(e.span);
                    }
                    found.is_none()
                });
                if let Some(span) = found {
                    first = Some((k, g.loc(span)));
                    break;
                }
            }
            // An optimiser turns `f(n + 1) + 1` into a loop, which never fills the
            // stack and so never ends. These calls stay calls.
            writeln!(protos, "DY_CALLS_STAY {sig};").unwrap();
            let title = g.ck_title(&insts, i);
            let (k, at) = first.unwrap_or((0, c_text(&title)));
            g.deep = Some((&f.body, k, format!("DY_DEEP({at}, {});", c_text(&format!("`{title}` called itself too deeply, the stack is full")))));
            deep = true;
            if g.motors {
                ln!(g, "DY_LOOK();"); // calling itself is a loop, too
            }
        }
        g.func(f);
        if let Some((_, _, line)) = g.deep.take() {
            g.out.insert_str(0, &format!("{line}\n")); // its place was not found, so it looks first
        }
        writeln!(code, "{}{sig} {{\n{}}}\n", std::mem::take(&mut g.extra), std::mem::take(&mut g.out)).unwrap();
    }
    let mut end = String::new();
    let (kept, set_defines, set_code, set_header) = g.settings(lib, tests);
    protos.insert_str(0, &kept);
    end.push_str(&set_code);
    // a program reads its settings before anything else, and a recording keeps them
    let args = "int argc, char **argv";
    let take = if set_code.is_empty() || lib.is_some() { "" } else { "dy_settings(argc, argv);\n    " };
    let said = if take.is_empty() || tape != Tape::Record { "" } else { "dy_settings_rec(argc, argv);\n    " };
    if g.world {
        // Moves every reading that has a rate on to the time of the test, in steps
        // of a millisecond at most. All of them take a step from the same moment.
        let (mut next, mut set) = (String::new(), String::new());
        for n in &bare {
            let rates: Vec<(i128, &String)> = insts
                .iter()
                .zip(&g.fnames)
                .filter_map(|(f, c)| {
                    let (file, lo) = f.name.strip_prefix(&format!("{n}'rate'"))?.split_once('_')?;
                    Some(((file.parse::<i128>().ok()? << 32) | lo.parse::<i128>().ok()?, c))
                })
                .collect();
            if rates.is_empty() {
                continue;
            }
            let cases: String = rates.iter().map(|(k, c)| format!("case {k}LL: n_{n} = {c}(w_{n}.v, dt); break;\n")).collect();
            write!(next, "__typeof__(w_{n}.v) n_{n} = w_{n}.v;\nif (w_{n}.on) switch (w_{n}.rate) {{\n{cases}}}\n").unwrap();
            writeln!(set, "w_{n}.v = n_{n};").unwrap();
        }
        write!(end, "static void dy_world(void) {{\nif (dy_world_busy) return;\ndy_world_busy = true;\ndouble until = dy_virtual_now;\ndouble most = until - dy_world_at > 20 ? (until - dy_world_at) / 20000 : 0.001;\nwhile (dy_world_at < until) {{\ndouble dt = until - dy_world_at;\nif (dt > most) dt = most;\n{next}{set}dy_world_at += dt;\n}}\ndy_world_busy = false;\n}}\n").unwrap();
    }
    if tests {
        let t: Vec<String> = insts
            .iter()
            .enumerate()
            .filter(|(_, f)| f.test)
            .map(|(i, f)| format!("    {{{}, f{i}_test}},\n", c_text(&f.name)))
            .collect();
        write!(end, "static const dy_test tests[] = {{\n{}    {{0}}\n}};\nint main({args}) {{ return dy_run_tests(tests, {}); }}\n", t.concat(), t.len()).unwrap();
    } else if use_ == For::Sim {
        end.push_str(&g.sim(&insts, lib.unwrap_or_default()));
    } else if lib.is_some() {
        for (i, f) in insts.iter().enumerate().filter(|(_, f)| f.role == Role::Export) {
            let (line, body) = g.export(i, f, "");
            let name = format!("{}_{}", c_word(lib.unwrap()), f.name);
            write!(end, "{line} DY_SYMBOL({name});\n{line} {{\ndy_enter({});\n{body}}}\n", c_text(&name)).unwrap();
        }
        // on a microcontroller the firmware starts the program, and in a ROS 2 node the node
        if let Some((i, f)) = insts.iter().enumerate().find(|(_, f)| use_ != For::C && f.name == "main" && !f.test) {
            let name = format!("{}_main", c_word(lib.unwrap()));
            write!(end, "void e_main(void) DY_SYMBOL({name});\nvoid e_main(void) {{\ndy_enter({});\n", c_text(&name)).unwrap();
            if let Some((_, e)) = f.ret.as_result() {
                let show = g.show(e, "&b", "r.u.v1.a0", false);
                let say = if mcu { "dy_say(\"error: \");\ndy_put(b.p, b.len);\ndy_say(\"\\n\");" } else { "fflush(stdout);\nfprintf(stderr, \"error: %.*s\\n\", (int)b.len, b.p);" };
                write!(end, "{} r = f{i}_main();\nif (r.tag == 1) {{\ndy_str b = {{0}};\n{show}\ndy_shut_down(true);\n{say}\ndy_stop();\n}}\n", g.cty(&f.ret)).unwrap();
            } else {
                writeln!(end, "f{i}_main();").unwrap();
            }
            end.push_str("dy_shut_down(false);\n}\n");
        }
    } else if let Some((i, f)) = insts.iter().enumerate().find(|(_, f)| f.name == "main" && !f.test) {
        let tape_on = if tape == Tape::No { "" } else { "dy_tape_begin();\n    " };
        if let Some((_, e)) = f.ret.as_result() {
            let show = g.show(e, "&b", "r.u.v1.a0", false);
            write!(
                end,
                "int main({args}) {{\n    {take}{tape_on}{said}dy_begin();\n    {} r = f{i}_main();\n    if (r.tag == 1) {{\n        dy_str b = {{0}};\n        {show}\n        dy_shut_down(true);\n        fflush(stdout);\n        fprintf(stderr, \"error: %.*s\\n\", (int)b.len, b.p);\n        return 1;\n    }}\n    return dy_finish();\n}}\n",
                g.cty(&f.ret)
            )
            .unwrap();
        } else {
            write!(end, "int main({args}) {{\n    {take}{tape_on}{said}dy_begin();\n    f{i}_main();\n    return dy_finish();\n}}\n").unwrap();
        }
    }
    let values = g.values(&insts);
    let helpers = g.helpers();
    let types = g.types();
    g.ck.insts = insts;
    // what the runtime does with all motors at once
    let motors: Vec<&str> = insts_names.iter().filter_map(|n| n.strip_suffix("'run")).collect();
    let of = |n: &str, part: &str| g.fnames[insts_names.iter().position(|x| *x == format!("{n}'{part}")).unwrap()].clone();
    if !motors.is_empty() {
        code.push_str("static void dy_motors_off(bool crash) {\n");
        writeln!(code, "for (int late = 0; late < 2; late++) {{").unwrap(); // one that is stuck right now has to wait
        for n in &motors {
            let only = if at_crash.contains(&format!("{n}'run")) { " && crash" } else { "" };
            writeln!(code, "if (m_{n}.used && !m_{n}.done && m_{n}.busy <= late{only}) {{\nm_{n}.busy = m_{n}.done = true;\ndy_due = false;\n{}();\n}}", of(n, "off")).unwrap();
        }
        code.push_str("if (!late) dy_wait_for_driver(0.05);\n}\n}\n");
        // a pause is no end: every motor gets its `off` value, and the program goes on later
        code.push_str("static void dy_motors_pause(void) {\nfor (int late = 0; late < 2; late++) {\n");
        for n in &motors {
            writeln!(code, "if (m_{n}.used && !m_{n}.done && m_{n}.busy == late) {{\ndy_due = false;\n{}();\n}}", of(n, "off")).unwrap();
        }
        code.push_str("if (!late) dy_wait_for_driver(0.05);\n}\n}\nstatic bool dy_motors_busy(void) {\nreturn false");
        for n in &motors {
            write!(code, " || m_{n}.busy").unwrap();
        }
        code.push_str(";\n}\nstatic bool dy_motors_on(void) {\nreturn false");
        for n in &motors {
            write!(code, " || m_{n}.on").unwrap();
        }
        code.push_str(";\n}\nstatic void dy_motors_check(void) {\n");
        for n in &motors {
            writeln!(code, "if (m_{n}.on) {}(m_{n}.last);", of(n, "watch")).unwrap();
        }
        code.push_str("}\nstatic void dy_motors_reset(void) {\n");
        for n in &motors {
            writeln!(code, "m_{n}.used = m_{n}.done = m_{n}.on = m_{n}.busy = m_{n}.any = false;").unwrap();
            if g.ck.past.contains(*n) {
                writeln!(code, "h_{n}.n = 0;").unwrap();
            }
            if tests {
                writeln!(code, "l_{n}.n = 0;").unwrap();
            }
        }
        code.push_str("}\n");
    }
    let mut settings = set_defines;
    if tests {
        // the rules that no test has seen stop their motor
        let mut lines = String::new();
        // a rule of a group is one rule: it was tried when it stopped one of them
        let group = |n: &str| g.ck.families.iter().find(|x| x.members.iter().any(|m| m.0 == n));
        for n in &motors {
            if group(n).is_some_and(|x| x.members[0].0 != *n) {
                continue;
            }
            let tried: Vec<String> = match group(n) {
                Some(x) => x.members.iter().map(|m| format!("r_{}", m.0)).collect(),
                None => vec![format!("r_{n}")],
            };
            for k in 0.. {
                let Some(f) = g.ck.funcs.get(&format!("{n}'when{k}")) else { break };
                let Some(Stmt::Expr(e)) = f.body.stmts.last() else { continue };
                if matches!(e.kind, EK::Bool(true)) {
                    continue; // `when true` never stops anything
                }
                let text = &src.files[e.span.file as usize].1[e.span.lo as usize..e.span.hi as usize];
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                let file = std::path::Path::new(&src.files[e.span.file as usize].0).file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
                let at = format!("{file}:{}", src.line_col(e.span).0);
                let tried: Vec<String> = tried.iter().map(|r| format!("{r}[{k}]")).collect();
                writeln!(lines, "if (!({})) dy_rule_untried(&any, {}, {});", tried.join(" || "), c_text(&at), c_text(&format!("when {text}"))).unwrap();
            }
        }
        if !lines.is_empty() {
            settings.push_str("#define DY_RULES\n");
            write!(code, "static void dy_rules_report(void) {{\nbool any = false;\n{lines}}}\n").unwrap();
        }
    }
    if g.loops > 0 {
        // against a simulator the turns come one after the other, so a run is the same twice
        settings.push_str(if use_ == For::Sim { "#define DY_IN_TURN\n" } else { "#define DY_PARALLEL\n" });
    }
    if deep || g.deep_values {
        settings.push_str("#define DY_RECURSES\n");
    }
    if !motors.is_empty() {
        settings.push_str("#define DY_MOTORS\n");
    }
    if tape == Tape::Record {
        let from = std::path::Path::new(&src.files[0].0).file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
        let head: String = g.tape_head.iter().map(|l| format!("{l}\n")).collect();
        writeln!(settings, "#define DY_RECORD\n#define DY_TAPE_HEAD {}", c_text(&format!("dyno recording 1\nprogram {from}\n{head}"))).unwrap();
    }
    if tape == Tape::Replay {
        settings.push_str("#define DY_REPLAY\n");
    }
    if io::uses_files(g.ck, tests) {
        settings.push_str("#define DY_IO\n");
    }
    if io::uses_net(g.ck, tests) {
        settings.push_str("#define DY_IO\n#define DY_NET\n");
    }
    if io::uses_serial(g.ck, tests, false) {
        settings.push_str("#define DY_SERIAL\n");
    }
    if io::uses_serial(g.ck, tests, true) {
        settings.push_str("#define DY_SERIAL_REAL\n");
    }
    if !tests && g.ck.insts.iter().any(|f| f.ext && f.role == Role::Sensor(true)) {
        // the C function of such a sensor can say how old its reading is
        settings.push_str("#define DY_TAKEN\n");
    }
    if tests && !sensors.is_empty() {
        // every test starts without readings
        settings.push_str("#define DY_GIVEN\n");
        code.push_str("static void dy_given_reset(void) {\n");
        for n in &bare {
            writeln!(code, "r_{n}.t = 0;").unwrap();
            if g.world {
                writeln!(code, "w_{n}.on = false;").unwrap();
            }
        }
        if g.world {
            code.push_str("dy_world_at = 0;\ndy_world_busy = false;\n");
        }
        for (n, kept) in &sensors {
            writeln!(code, "t_{n}.n = 0;").unwrap();
            if !kept.is_empty() {
                writeln!(code, "s_{n}{kept};\ns_{n}.held = false;").unwrap();
            }
        }
        // a test that gave `none` and failed is told when the sensor went on with its last reading
        code.push_str("}\nstatic void dy_given_notes(void) {\n");
        for (n, kept) in &sensors {
            let good = g.fnames.iter().find(|f| f.split_once('_').map_or(false, |x| x.1 == format!("{n}__fresh")));
            if let (false, Some(good)) = (kept.is_empty(), good) {
                writeln!(code, "if (s_{n}.held) dy_held({}, {good}());", c_text(n)).unwrap();
            }
        }
        code.push_str("}\n");
    }
    let (mut header, mut python, mut node) = (String::new(), String::new(), None);
    if let Some(name) = lib {
        settings.push_str("#define DY_LIB\n");
        if use_ == For::Ros2 {
            settings.push_str("#define DY_ROS\n");
        }
        if !mcu {
            writeln!(settings, "#define DY_API(name) {}_dyno_##name", c_word(name)).unwrap();
        }
        header = g.header(name, !motors.is_empty(), use_);
        if let Some(at) = header.rfind("\n#ifdef __cplusplus") {
            header.insert_str(at, &set_header);
        }
        python = g.python(name, !motors.is_empty(), use_ == For::Sim);
        if use_ == For::Sim {
            settings.push_str(sim::SETTINGS);
        }
        if use_ == For::Ros2 {
            node = Some(g.ros2(name));
        }
    }
    Made { tape: std::mem::take(&mut g.tape_head), wrong: std::mem::take(&mut g.wrong), settings, body: format!("{types}\n{}\n{protos}\n{}\n{}{}{code}{end}", helpers.0, values.0, helpers.1, values.1), header, python, node, looks: std::mem::take(&mut g.looks) }
}

/// The name of a library as the first part of the names of its functions.
pub fn c_word(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if s.starts_with(|c: char| c.is_ascii_digit()) { format!("_{s}") } else { s }
}

/// Words that Python keeps for itself.
const PY_WORDS: &[&str] = &[
    "and", "as", "async", "await", "class", "def", "del", "elif", "except", "finally", "from", "global", "import", "is",
    "lambda", "nonlocal", "not", "or", "pass", "raise", "try", "with", "yield", "None", "True", "False", "out",
];

/// Words that a C or C++ compiler won't take as the name of a value.
const C_WORDS: &[&str] = &[
    "alignas", "alignof", "and", "and_eq", "asm", "auto", "bitand", "bitor", "case", "catch", "char", "char8_t", "char16_t", "char32_t", "class",
    "co_await", "co_return", "co_yield", "compl", "concept", "consteval", "constexpr", "constinit", "const_cast", "decltype", "default", "delete",
    "do", "double", "dynamic_cast", "explicit", "extern", "float", "friend", "goto", "inline", "int", "long", "mutable", "namespace", "new",
    "noexcept", "not", "not_eq", "nullptr", "operator", "or", "or_eq", "private", "protected", "public", "register", "reinterpret_cast", "requires",
    "restrict", "short", "signed", "sizeof", "static", "static_assert", "static_cast", "switch", "template", "this", "thread_local", "throw", "try",
    "typedef", "typeid", "typename", "typeof", "union", "unsigned", "using", "virtual", "void", "volatile", "wchar_t", "xor", "xor_eq", "out",
];

/// A point or a vector: three numbers to C.
fn three(t: &Ty) -> bool {
    matches!(t, Ty::Named(n, _) if matches!(&**n, "vector" | "point"))
}

/// The way from one frame to another: seven numbers to C, where it is and how
/// it is turned.
fn seven(t: &Ty) -> bool {
    matches!(t, Ty::Named(n, _) if &**n == "pose")
}

/// The numbers of a way as the program keeps them: the turn row by row, then the shift.
const WAY: [&str; 12] = ["xx", "xy", "xz", "yx", "yy", "yz", "zx", "zy", "zz", "x", "y", "z"];

impl Gen<'_> {
    // ---- types ----

    fn cty(&mut self, t: &Ty) -> String {
        match t {
            Ty::Int(k) => return c_int(*k),
            Ty::F64 | Ty::Qty(_) => return "double".into(),
            Ty::F32 => return "float".into(),
            Ty::Bool => return "bool".into(),
            Ty::Str => return "dy_str".into(),
            Ty::Fn(..) => return "dy_fn".into(),
            Ty::Unit | Ty::Never => return "dy_unit".into(),
            Ty::Range(n) => {
                let b = self.ck.ranges[&**n].base.clone();
                return self.cty(&b);
            }
            _ => {}
        }
        if let Some(n) = self.names.get(t) {
            return n.clone();
        }
        if self.ck.plain_enum(t) {
            return "int32_t".into();
        }
        let n = match t {
            Ty::Named(n, _) => format!("T{}_{n}", self.order.len()),
            Ty::List(_) => format!("L{}", self.order.len()),
            Ty::Map(..) => format!("M{}", self.order.len()),
            _ => format!("A{}", self.order.len()),
        };
        self.names.insert(t.clone(), n.clone());
        self.order.push(t.clone());
        n
    }

    fn types(&mut self) -> String {
        let mut done = HashSet::new();
        let mut defs = String::new();
        let mut i = 0;
        while i < self.order.len() {
            let t = self.order[i].clone();
            self.define(&t, &mut done, &mut defs);
            i += 1;
        }
        let mut out = String::new();
        for t in &self.order {
            let n = &self.names[t];
            writeln!(out, "typedef struct {n} {n};").unwrap();
            if let Ty::Map(..) = t {
                writeln!(out, "typedef struct {n}_e {n}_e;").unwrap();
            }
        }
        out + &defs + &self.pairs
    }

    fn define(&mut self, t: &Ty, done: &mut HashSet<Ty>, defs: &mut String) {
        if !matches!(t, Ty::Named(..) | Ty::List(_) | Ty::Array(..) | Ty::Map(..)) || self.ck.plain_enum(t) || !done.insert(t.clone()) {
            return;
        }
        let n = self.cty(t);
        let body = match t {
            Ty::Map(k, v) => {
                let (k, v) = (self.cty(k), self.cty(v));
                writeln!(self.pairs, "struct {n}_e {{ uint32_t h; {k} k; {v} v; }};").unwrap();
                "dy_map m;".into()
            }
            Ty::List(x) if self.ck.columns(x) => {
                for (f, x, at) in self.layout(t).0 {
                    let c = self.cty(&x);
                    writeln!(defs, "#define {n}_{f}(p, cap) (({c} *)((p) + (cap) * (int64_t)({at})))").unwrap();
                }
                "char *p; int64_t len, cap;".into()
            }
            Ty::List(x) => format!("{} *p; int64_t len, cap;", self.cty(x)),
            Ty::Array(x, k) => {
                self.define(x, done, defs);
                format!("{} a[{k}];", self.cty(x))
            }
            _ => {
                let fields = self.ck.fields(t).unwrap_or_default();
                let variants = self.ck.variants(t).unwrap_or_default();
                let mut s = String::new();
                for (f, x) in &fields {
                    self.define(x, done, defs);
                    write!(s, "{} f_{f}; ", self.cty(x)).unwrap();
                }
                if !variants.is_empty() {
                    s += "int32_t tag; union { ";
                    for (i, (_, xs)) in variants.iter().enumerate().filter(|v| !v.1 .1.is_empty()) {
                        s += "struct { ";
                        for (j, x) in xs.iter().enumerate() {
                            self.define(x, done, defs);
                            write!(s, "{} a{j}; ", self.cty(x)).unwrap();
                        }
                        write!(s, "}} v{i}; ").unwrap();
                    }
                    s += "} u;";
                }
                s
            }
        };
        writeln!(defs, "struct {n} {{ {body} }};").unwrap();
    }

    fn drops(&mut self, t: &Ty) -> bool {
        self.ck.needs_drop(t)
    }

    // ---- lists in columns ----

    fn in_columns(&self, t: &Ty) -> bool {
        matches!(t, Ty::List(x) if self.ck.columns(x))
    }

    fn align(&mut self, t: &Ty) -> u64 {
        match t {
            Ty::Int(k) => k.bits as u64 / 8,
            Ty::F32 => 4,
            Ty::Bool | Ty::Unit | Ty::Never => 1,
            Ty::Array(x, _) => self.align(x),
            Ty::Range(n) => {
                let b = self.ck.ranges[&**n].base.clone();
                self.align(&b)
            }
            Ty::Named(..) => {
                let vs = self.ck.variants(t).unwrap_or_default();
                let tag = if vs.is_empty() { 1 } else { 4 };
                let mut parts: Vec<Ty> = vs.into_iter().flat_map(|v| v.1).collect();
                parts.extend(self.ck.fields(t).unwrap_or_default().into_iter().map(|f| f.1));
                parts.iter().map(|x| self.align(x)).fold(tag, u64::max)
            }
            _ => 8,
        }
    }

    /// Where each column starts, in bytes per item of capacity, and the size of
    /// a whole row. Wide fields come first, so every column is aligned.
    fn layout(&mut self, list: &Ty) -> (Vec<(String, Ty, String)>, String) {
        let Ty::List(x) = list else { unreachable!() };
        let mut fs = self.ck.fields(x).unwrap_or_default();
        fs.sort_by_key(|f| std::cmp::Reverse(self.align(&f.1)));
        let mut at = String::from("0");
        let mut out = vec![];
        for (f, t) in fs {
            let c = self.cty(&t);
            out.push((f, t, at.clone()));
            write!(at, " + sizeof({c})").unwrap();
        }
        (out, format!("(int64_t)({at})"))
    }

    /// The size of one item in a list.
    fn item_size(&mut self, list: &Ty) -> String {
        match list {
            Ty::List(x) if !self.ck.columns(x) => format!("sizeof({})", self.cty(x)),
            _ => self.layout(list).1,
        }
    }

    /// Reads item `i` of the list `c`.
    fn item(&mut self, list: &Ty, c: &str, i: &str) -> String {
        if !self.in_columns(list) {
            return format!("{c}.p[{i}]");
        }
        format!("{}({c}.p, {c}.cap, {i})", self.ask("get", list))
    }

    fn set_item(&mut self, list: &Ty, c: &str, i: &str, v: &str) -> String {
        if !self.in_columns(list) {
            return format!("{c}.p[{i}] = {v};");
        }
        format!("{}({c}.p, {c}.cap, {i}, {v});", self.ask("set", list))
    }

    fn grow(&mut self, list: &Ty, q: &str, n: &str) -> String {
        if self.in_columns(list) {
            return format!("{}({q}->p, {q}->cap, {n})", self.ask("grow", list));
        }
        format!("dy_grow({q}->p, {q}->cap, {n}, sizeof(*{q}->p))")
    }

    fn cell(&mut self, e: &TE) -> Option<Cell> {
        match &e.kind {
            E::Var(v) => self.cells.get(v).cloned(),
            E::Index(l, i) if self.in_columns(&l.ty) => {
                let c = self.val(l);
                let i2 = self.val(i);
                let loc = self.loc(i.span);
                Some(Cell { list: l.ty.clone(), p: format!("{c}.p"), cap: format!("{c}.cap"), i: format!("dy_ix({i2}, {c}.len, {loc})") })
            }
            _ => None,
        }
    }

    fn cell_field(&mut self, c: &Cell, f: &str) -> String {
        format!("{}_{f}({}, {})[{}]", self.cty(&c.list), c.p, c.cap, c.i)
    }

    /// Copies an item, or the given fields of it, into a variable.
    fn gather(&mut self, c: &Cell, only: Option<&HashSet<String>>) -> String {
        let Ty::List(x) = &c.list else { unreachable!() };
        let t = self.blank(x);
        for (f, _, _) in self.layout(&c.list).0 {
            if only.map_or(true, |o| o.contains(&f)) {
                let from = self.cell_field(c, &f);
                ln!(self, "{t}.f_{f} = {from};");
            }
        }
        t
    }

    fn scatter(&mut self, c: &Cell, v: &str, only: Option<&HashSet<String>>) {
        for (f, _, _) in self.layout(&c.list).0 {
            if only.map_or(true, |o| o.contains(&f)) {
                let to = self.cell_field(c, &f);
                ln!(self, "{to} = {v}.f_{f};");
            }
        }
    }

    /// The smallest and largest value a whole number can have here.
    fn limits(&self, e: &TE) -> Option<(i128, i128)> {
        let k = match &e.ty {
            Ty::Int(k) => *k,
            Ty::Range(n) => match (self.ck.ranges[&**n].lo, self.ck.ranges[&**n].hi) {
                (Const::I(a), Const::I(b)) => return Some((a, b)),
                _ => return None,
            },
            _ => return None,
        };
        let whole = Some((k.min(), k.max()));
        let r = match &e.kind {
            E::Int(n) => (*n, *n),
            E::Var(v) => return self.known.get(v).copied().or(whole),
            E::Retag(x) => return self.limits(x),
            E::Prim("len", _) => (0, k.max()),
            E::Bin(op, a, b) => {
                let ((a, b), (c, d)) = (self.limits(a)?, self.limits(b)?);
                match *op {
                    "+" => (a + c, b + d),
                    "-" => (a - d, b - c),
                    "*" => {
                        let v = [a.checked_mul(c)?, a.checked_mul(d)?, b.checked_mul(c)?, b.checked_mul(d)?];
                        (*v.iter().min().unwrap(), *v.iter().max().unwrap())
                    }
                    "/" if c > 0 && a >= 0 => (a / d, b / c),
                    "%" if c > 0 && a >= 0 => (0, b.min(d - 1)),
                    _ => return whole,
                }
            }
            _ => return whole,
        };
        // a result that doesn't fit could wrap around to anything
        if r.0 >= k.min() && r.1 <= k.max() { Some(r) } else { whole }
    }

    /// Can this sum never leave its type?
    fn fits(&self, op: &str, t: &Ty, a: &TE, b: &TE) -> bool {
        let (Ty::Int(k), Some((a, b)), Some((c, d))) = (t, self.limits(a), self.limits(b)) else { return false };
        let (lo, hi) = match op {
            "+" => (a + c, b + d),
            "-" => (a - d, b - c),
            _ => return false,
        };
        lo >= k.min() && hi <= k.max()
    }

    fn fixed(&mut self, mut c: Cell) -> Cell {
        c.i = self.temp(&Ty::Int(INT), &c.i);
        c
    }

    /// Finds out which fields a function needs of the items it is given, so
    /// that a call doesn't have to visit the other columns.
    fn find_touched(&mut self, insts: &[FnInst]) {
        for (i, f) in insts.iter().enumerate() {
            for (k, (v, m)) in f.params.iter().enumerate() {
                if self.ck.columns(&f.vars[*v].ty) && *m != Mode::Own {
                    self.touched.insert((i, k), Some(HashSet::new()));
                }
            }
        }
        loop {
            let mut changed = false;
            for (i, k) in self.touched.keys().cloned().collect::<Vec<_>>() {
                let p = insts[i].params[k].0;
                let mut now = Some(HashSet::new());
                let mut passed: Vec<*const TE> = vec![];
                visit(&insts[i].body, &mut |e| {
                    match &e.kind {
                        E::Field(b, f) if matches!(b.kind, E::Var(v) if v == p) => {
                            if let Some(s) = &mut now {
                                s.insert(f.clone());
                            }
                            return false;
                        }
                        E::Call(j, args) => {
                            for (n, (_, a)) in args.iter().enumerate() {
                                if matches!(a.kind, E::Var(v) if v == p) {
                                    passed.push(a);
                                    match (self.touched.get(&(*j, n)), &mut now) {
                                        (Some(Some(more)), Some(s)) => s.extend(more.iter().cloned()),
                                        _ => now = None,
                                    }
                                }
                            }
                        }
                        E::Var(v) | E::Move(v) if *v == p && !passed.contains(&(e as *const TE)) => now = None,
                        _ => {}
                    }
                    true
                });
                if self.touched[&(i, k)] != now {
                    self.touched.insert((i, k), now);
                    changed = true;
                }
            }
            if !changed {
                return;
            }
        }
    }

    /// The name of a function as a message says it.
    fn ck_title(&self, insts: &[FnInst], i: usize) -> String {
        let f = &insts[i];
        if f.anon {
            let v: Vec<&str> = f.params[f.held..].iter().map(|p| f.vars[p.0].name.as_str()).collect();
            return format!("fn({})", v.join(", "));
        }
        f.name.split('\'').next().unwrap().to_string()
    }

    // ---- functions as values ----

    /// A function value is a `dy_fn`: a C function that takes what the value
    /// holds as a pointer in front of its own values, that pointer, and a table
    /// that says how to copy and free what it points at. Here each function that
    /// is used as a value gets that C function, which only passes things on, and
    /// one that holds something its struct and its table.
    fn values(&mut self, insts: &[FnInst]) -> (String, String) {
        let mut made = std::collections::BTreeSet::new();
        for f in insts {
            visit(&f.body, &mut |e| {
                if let E::Closure(i, _) = e.kind {
                    made.insert(i);
                }
                true
            });
        }
        let (mut protos, mut code) = (String::new(), String::new());
        for i in made {
            let f = &insts[i];
            let ret = self.cty(&f.ret);
            let (mut takes, mut gives) = (vec!["void *env_".to_string()], vec![]);
            for (k, (v, _)) in f.params.iter().enumerate() {
                let var = &f.vars[*v];
                if k < f.held {
                    gives.push(if var.ptr { format!("&e_->c{k}") } else { format!("e_->c{k}") });
                } else {
                    let t = self.cty(&var.ty);
                    takes.push(if var.ptr { format!("const {t} *a{k}") } else { format!("{t} a{k}") });
                    gives.push(format!("a{k}"));
                }
            }
            let sig = format!("static {ret} fv{i}({})", takes.join(", "));
            let env = if f.held > 0 { format!("    struct fe{i} *e_ = (struct fe{i} *)env_;\n") } else { "    (void)env_;\n".to_string() };
            writeln!(protos, "{sig};").unwrap();
            writeln!(code, "{sig} {{\n{env}    return {}({});\n}}\n", self.fnames[i], gives.join(", ")).unwrap();
            if f.held == 0 {
                continue;
            }
            let (mut fields, mut copy, mut drop) = (String::new(), String::new(), String::new());
            let (mut owns, mut deep) = (false, false);
            for k in 0..f.held {
                let t = f.vars[f.params[k].0].ty.clone();
                write!(fields, "{} c{k}; ", self.cty(&t)).unwrap();
                if self.drops(&t) {
                    owns = true;
                    deep |= self.ck.holds_fn(&t);
                    writeln!(copy, "    to->c{k} = {};", self.copy_call(&t, &format!("from->c{k}"))).unwrap();
                    writeln!(drop, "    {}", self.drop_call(&t, &format!("e->c{k}"))).unwrap();
                } else {
                    writeln!(copy, "    to->c{k} = from->c{k};").unwrap();
                }
            }
            writeln!(protos, "struct fe{i} {{ {fields}}};").unwrap();
            if !owns {
                // plain values: the bytes are the copy, and there is nothing to free but the room
                writeln!(protos, "static const dy_fn_table ft{i} = {{sizeof(struct fe{i}), NULL, NULL}};").unwrap();
                continue;
            }
            // a function that holds a function that holds a function: as deep as a function that calls itself
            let look = if deep {
                self.deep_values = true;
                format!("    DY_DEEP({}, \"this value is nested too deeply, the stack is full\");\n", c_text(&format!("a `{}`", self.ck_title(insts, i))))
            } else {
                String::new()
            };
            writeln!(protos, "static void fc{i}(void *to_, const void *from_);\nstatic void fd{i}(void *env_);").unwrap();
            writeln!(protos, "static const dy_fn_table ft{i} = {{sizeof(struct fe{i}), fc{i}, fd{i}}};").unwrap();
            writeln!(code, "static void fc{i}(void *to_, const void *from_) {{\n{look}    struct fe{i} *to = (struct fe{i} *)to_;\n    const struct fe{i} *from = (const struct fe{i} *)from_;\n{copy}}}\n").unwrap();
            writeln!(code, "static void fd{i}(void *env_) {{\n{look}    struct fe{i} *e = (struct fe{i} *)env_;\n{drop}}}\n").unwrap();
        }
        (protos, code)
    }

    /// The values of a call through a function value. It only looks at them:
    /// what is not a plain value goes as its address.
    fn lend(&mut self, args: &[TE]) -> Vec<String> {
        let mut v = vec![];
        for (k, a) in args.iter().enumerate() {
            let by_ref = !self.ck.by_value(&a.ty);
            if let (true, Some(c)) = (by_ref, self.cell(a)) {
                // the item has no address: pass a copy
                let c = self.fixed(c);
                let t = self.gather(&c, None);
                v.push(format!("&{t}"));
                continue;
            }
            let c = self.val(a);
            let quiet = args[k + 1..].iter().all(pure);
            if by_ref && pure(a) && quiet {
                v.push(format!("&{c}"));
            } else if by_ref {
                let (n, t) = (self.name(), self.cty(&a.ty));
                ln!(self, "{t} *{n} = ({t} *)&{c};");
                v.push(n);
            } else if constant(a) || self.drops(&a.ty) || quiet {
                v.push(c);
            } else {
                v.push(self.temp(&a.ty, &c));
            }
        }
        v
    }

    // ---- helpers for whole values ----

    fn ask(&mut self, what: &'static str, t: &Ty) -> String {
        let n = self.cty(t);
        if self.asked.insert((what, t.clone())) {
            self.helpers.push((what, t.clone()));
        }
        format!("{what}_{n}")
    }

    fn drop_call(&mut self, t: &Ty, c: &str) -> String {
        if let Some(d) = self.handle_drop(t, c) {
            return d;
        }
        match t {
            Ty::Str => format!("dy_str_drop(&{c});"),
            Ty::Fn(..) => format!("dy_fn_drop(&{c});"),
            _ => format!("{}(&{c});", self.ask("drop", t)),
        }
    }

    fn copy_call(&mut self, t: &Ty, c: &str) -> String {
        if !self.drops(t) {
            return c.into();
        }
        match t {
            Ty::Str => format!("dy_str_copy(&{c})"),
            Ty::Fn(..) => format!("dy_fn_copy(&{c})"),
            _ => format!("{}(&{c})", self.ask("copy", t)),
        }
    }

    fn eq_call(&mut self, t: &Ty, a: &str, b: &str) -> String {
        if *t == Ty::Str {
            return format!("dy_str_eq({a}, {b})");
        }
        if self.ck.is_scalar(t) {
            return format!("({a} == {b})");
        }
        format!("{}(&{a}, &{b})", self.ask("eq", t))
    }

    fn show(&mut self, t: &Ty, b: &str, c: &str, nested: bool) -> String {
        if let Some(s) = self.handle_show(t, b) {
            return s;
        }
        match t {
            Ty::Int(k) if k.signed => format!("dy_show_i({b}, {c});"),
            Ty::Int(_) => format!("dy_show_u({b}, {c});"),
            Ty::F64 => format!("dy_show_float({b}, {c}, false);"),
            Ty::F32 => format!("dy_show_float({b}, {c}, true);"),
            Ty::Qty(d) => format!("dy_show_qty({b}, {c}, {});", c_text(&d.name())),
            Ty::Bool => format!("dy_show_bool({b}, {c});"),
            Ty::Str if nested => format!("dy_show_quoted({b}, {c});"),
            Ty::Str => format!("dy_str_put({b}, {c}.p, {c}.len);"),
            Ty::Unit | Ty::Never => format!("dy_str_put({b}, \"()\", 2);"),
            Ty::Fn(..) => {
                // there is nothing of a function to show but what it takes and gives
                let s = t.to_string();
                format!("dy_str_put({b}, {}, {});", c_text(&s), s.len())
            }
            Ty::Range(n) => {
                let x = self.ck.ranges[&**n].base.clone();
                self.show(&x, b, c, nested)
            }
            _ if self.ck.plain_enum(t) => {
                let v: Vec<String> = self.ck.variants(t).unwrap_or_default().iter().map(|v| c_text(&v.0)).collect();
                format!("{{ static const char *const n_[] = {{{}}}; dy_str_put({b}, n_[{c}], (int64_t)strlen(n_[{c}])); }}", v.join(", "))
            }
            _ => format!("{}({b}, &{c});", self.ask("show", t)),
        }
    }

    fn helpers(&mut self) -> (String, String) {
        let (mut protos, mut code) = (String::new(), String::new());
        let mut i = 0;
        while i < self.helpers.len() {
            let (what, t) = self.helpers[i].clone();
            i += 1;
            let n = self.cty(&t);
            let (sig, mut body) = match what {
                "drop" => (format!("static void drop_{n}({n} *v)"), self.drop_body(&t)),
                "copy" => (format!("static {n} copy_{n}(const {n} *v)"), self.copy_body(&t, &n)),
                "eq" => (format!("static bool eq_{n}(const {n} *a, const {n} *b)"), self.eq_body(&t)),
                "show" => (format!("static void show_{n}(dy_str *b, const {n} *v)"), self.show_body(&t)),
                _ if matches!(t, Ty::Map(..)) => self.map_helper(what, &t, &n),
                _ => self.column_helper(what, &t, &n),
            };
            // a chain of a million links goes as deep as a function that calls
            // itself, so these look at the stack too
            if matches!(what, "drop" | "copy" | "eq" | "show") && self.holds_itself(&t) {
                self.deep_values = true;
                body.insert_str(0, &format!("    DY_DEEP({}, \"this value is nested too deeply, the stack is full\");\n", c_text(&format!("a `{t}`"))));
            }
            writeln!(protos, "{sig};").unwrap();
            writeln!(code, "{sig} {{\n{body}}}\n").unwrap();
        }
        (protos, code)
    }

    /// Whether a value of this type can have one of the same type inside it.
    fn holds_itself(&mut self, t: &Ty) -> bool {
        // a function value can hold anything, one of these too
        if self.ck.holds_fn(t) {
            return true;
        }
        let (mut seen, mut todo) = (HashSet::new(), self.inside(t));
        while let Some(x) = todo.pop() {
            if x == *t {
                return true;
            }
            if seen.insert(x.clone()) {
                todo.extend(self.inside(&x));
            }
        }
        false
    }

    fn inside(&mut self, t: &Ty) -> Vec<Ty> {
        match t {
            Ty::List(x) | Ty::Array(x, _) => vec![(**x).clone()],
            Ty::Map(k, v) => vec![(**k).clone(), (**v).clone()],
            Ty::Str | Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Bool | Ty::Qty(_) | Ty::Unit | Ty::Never | Ty::Fn(..) => vec![],
            _ => self.paths(t).into_iter().flat_map(|(_, ps)| ps.into_iter().map(|p| p.1)).collect(),
        }
    }

    fn column_helper(&mut self, what: &str, t: &Ty, n: &str) -> (String, String) {
        let Ty::List(x) = t else { unreachable!() };
        let c = self.cty(x);
        let (fs, row) = self.layout(t);
        let mut s = String::new();
        match what {
            "get" => {
                writeln!(s, "    {c} r;").unwrap();
                for (f, _, _) in fs {
                    writeln!(s, "    r.f_{f} = {n}_{f}(p, cap)[i];").unwrap();
                }
                (format!("static inline {c} get_{n}(char *p, int64_t cap, int64_t i)"), s + "    return r;\n")
            }
            "set" => {
                for (f, _, _) in fs {
                    writeln!(s, "    {n}_{f}(p, cap)[i] = v.f_{f};").unwrap();
                }
                (format!("static inline void set_{n}(char *p, int64_t cap, int64_t i, {c} v)"), s)
            }
            _ => {
                writeln!(s, "    char *q = dy_alloc(n, {row});\n    if (cap) {{").unwrap();
                for (f, _, _) in fs {
                    writeln!(s, "        memcpy({n}_{f}(q, n), {n}_{f}(p, cap), (size_t)cap * sizeof(*{n}_{f}(p, cap)));").unwrap();
                }
                (format!("static __attribute__((noinline)) dy_room grow_{n}(char *p, int64_t cap, int64_t n)"), s + "    }\n    dy_free(p);\n    return (dy_room){q, n};\n")
            }
        }
    }

    /// Fields of a struct, or payloads per variant, as C paths.
    fn paths(&mut self, t: &Ty) -> Vec<(Option<usize>, Vec<(String, Ty)>)> {
        let vs = self.ck.variants(t).unwrap_or_default();
        if vs.is_empty() {
            let f = self.ck.fields(t).unwrap_or_default();
            return vec![(None, f.into_iter().map(|(n, t)| (format!("f_{n}"), t)).collect())];
        }
        let path = |i: usize, xs: Vec<Ty>| xs.into_iter().enumerate().map(|(j, t)| (format!("u.v{i}.a{j}"), t)).collect();
        vs.into_iter().enumerate().map(|(i, v)| (Some(i), path(i, v.1))).collect()
    }

    /// What a key of this map hashes to.
    fn hash(&mut self, k: &Ty, c: &str) -> String {
        match self.ck.base(k) {
            Ty::Str => format!("dy_hash_str({c})"),
            _ => format!("dy_hash_int((uint64_t){c})"),
        }
    }

    /// The functions of one map type that look at its keys.
    fn map_helper(&mut self, what: &str, t: &Ty, n: &str) -> (String, String) {
        let Ty::Map(k, v) = t else { unreachable!() };
        let (k, v) = ((**k).clone(), (**v).clone());
        let (kc, vc) = (self.cty(&k), self.cty(&v));
        let (seek, hash) = (self.ask("seek", t), self.hash(&k, "k"));
        match what {
            // where the pair of a key is in the row, or -1
            "seek" => {
                let same = self.eq_call(&k, "p[i - 1].k", "k");
                let s = format!("    if (!m->m.cap) return -1;\n    const {n}_e *p = (const {n}_e *)m->m.p;\n    uint64_t mask = (uint64_t)m->m.cap * 2 - 1;\n    for (uint64_t s = h & mask;; s = (s + 1) & mask) {{\n        uint32_t i = m->m.ix[s];\n        if (!i) return -1;\n        if (p[i - 1].h == h && {same}) return (int64_t)i - 1;\n    }}\n");
                (format!("static int64_t seek_{n}(const {n} *m, {kc} k, uint32_t h)"), s)
            }
            "find" => (format!("static inline int64_t find_{n}(const {n} *m, {kc} k)"), format!("    return {seek}(m, k, {hash});\n")),
            // the value of a key that has to be there
            "at" => {
                let show = self.show(&k, "&b", "k", true);
                let s = format!("    int64_t i = {seek}(m, k, {hash});\n    if (i < 0) {{ dy_str b = {{0}}; {show} dy_map_missing(loc, b); }}\n    return &(({n}_e *)m->m.p)[i].v;\n");
                (format!("static {vc} *at_{n}(const {n} *m, {kc} k, const char *loc)"), s)
            }
            // a new key goes to the end of the row, a known one keeps its place
            "put" => {
                let mut s = format!("    uint32_t h = {hash};\n    int64_t i = {seek}(m, k, h);\n    {n}_e *p = ({n}_e *)m->m.p;\n    if (i >= 0) {{\n");
                if self.drops(&k) {
                    writeln!(s, "        if (own) {}", self.drop_call(&k, "k")).unwrap();
                }
                if self.drops(&v) {
                    writeln!(s, "        {}", self.drop_call(&v, "p[i].v")).unwrap();
                }
                let key = if self.drops(&k) { format!("own ? k : {}", self.copy_call(&k, "k")) } else { "k".to_string() };
                write!(s, "        p[i].v = v;\n        return;\n    }}\n    if (m->m.used == m->m.cap) {{\n        dy_map_room(&m->m, sizeof({n}_e), m->m.len < 4 ? 4 : m->m.len + 1);\n        p = ({n}_e *)m->m.p;\n    }}\n    i = m->m.used++;\n    m->m.len++;\n    p[i].h = h;\n    p[i].k = {key};\n    p[i].v = v;\n    dy_map_link(&m->m, h, i);\n    (void)own;\n").unwrap();
                (format!("static void put_{n}({n} *m, {kc} k, bool own, {vc} v)"), s)
            }
            // takes a pair out and hands its value over
            "take" => {
                let mut s = format!("    int64_t i = {seek}(m, k, {hash});\n    if (i < 0) return false;\n    {n}_e *e = &(({n}_e *)m->m.p)[i];\n");
                if self.drops(&k) {
                    writeln!(s, "    {}", self.drop_call(&k, "e->k")).unwrap();
                }
                s += "    *out = e->v;\n    e->h = 0;\n    m->m.len--;\n    return true;\n";
                (format!("static bool take_{n}({n} *m, {kc} k, {vc} *out)"), s)
            }
            "clear" => {
                let mut s = self.drop_pairs(&k, &v, n, "m");
                s += "    dy_map_reset(&m->m);\n";
                (format!("static void clear_{n}({n} *m)"), s)
            }
            // the keys in the order they came in
            "keys" => {
                let list = Ty::List(std::rc::Rc::new(k.clone()));
                let (l, c) = (self.cty(&list), self.copy_call(&k, "p[i].k"));
                let s = format!("    {l} r = {{dy_alloc(m->m.len, sizeof({kc})), 0, m->m.len}};\n    const {n}_e *p = (const {n}_e *)m->m.p;\n    for (int64_t i = 0; i < m->m.used; i++) if (p[i].h) r.p[r.len++] = {c};\n    return r;\n");
                (format!("static {l} keys_{n}(const {n} *m)"), s)
            }
            _ => unreachable!("a map has no `{what}`"),
        }
    }

    /// Drops what the pairs of a map own.
    fn drop_pairs(&mut self, k: &Ty, v: &Ty, n: &str, m: &str) -> String {
        if !self.drops(k) && !self.drops(v) {
            return String::new();
        }
        let mut line = String::new();
        for (x, f) in [(k, "k"), (v, "v")] {
            if self.drops(x) {
                line += &self.drop_call(x, &format!("p[i].{f}"));
                line.push(' ');
            }
        }
        format!("    {n}_e *p = ({n}_e *){m}->m.p;\n    for (int64_t i = 0; i < {m}->m.used; i++) if (p[i].h) {{ {line}}}\n")
    }

    fn drop_body(&mut self, t: &Ty) -> String {
        // a handle closes what it stands for, in an arena too
        let skip = if self.ck.holds_handle(t) { "" } else { "    if (dy_arenas) return;\n" };
        match t {
            Ty::Map(k, v) => {
                let n = self.cty(t);
                skip.to_string() + &self.drop_pairs(k, v, &n, "v") + "    dy_free(v->m.ix);\n"
            }
            Ty::List(x) => {
                let mut s = String::from(skip);
                if self.drops(x) && self.in_columns(t) {
                    let (get, d) = (self.item(t, "(*v)", "i"), self.drop_call(x, "x"));
                    let c = self.cty(x);
                    writeln!(s, "    for (int64_t i = 0; i < v->len; i++) {{ {c} x = {get}; {d} }}").unwrap();
                } else if self.drops(x) {
                    let d = self.drop_call(x, "v->p[i]");
                    writeln!(s, "    for (int64_t i = 0; i < v->len; i++) {d}").unwrap();
                }
                s + "    dy_free(v->p);\n"
            }
            Ty::Array(x, n) => {
                let d = self.drop_call(x, "v->a[i]");
                format!("{skip}    for (int64_t i = 0; i < {n}; i++) {d}\n")
            }
            _ => {
                let mut s = String::from(skip);
                for (v, ps) in self.paths(t) {
                    let mut line = String::new();
                    for (p, x) in ps {
                        if self.drops(&x) {
                            line += &self.drop_call(&x, &format!("v->{p}"));
                            line.push(' ');
                        }
                    }
                    if !line.is_empty() {
                        match v {
                            Some(i) => writeln!(s, "    if (v->tag == {i}) {{ {line}}}").unwrap(),
                            None => writeln!(s, "    {line}").unwrap(),
                        }
                    }
                }
                s
            }
        }
    }

    fn copy_body(&mut self, t: &Ty, n: &str) -> String {
        match t {
            Ty::Map(k, v) => {
                let (a, b) = (self.copy_call(k, "p[i].k"), self.copy_call(v, "p[i].v"));
                format!("    {n} r = {{{{0}}}};\n    if (!v->m.len) return r;\n    dy_map_room(&r.m, sizeof({n}_e), v->m.len);\n    const {n}_e *p = (const {n}_e *)v->m.p;\n    {n}_e *q = ({n}_e *)r.m.p;\n    for (int64_t i = 0; i < v->m.used; i++) {{\n        if (!p[i].h) continue;\n        int64_t j = r.m.used++;\n        q[j].h = p[i].h;\n        q[j].k = {a};\n        q[j].v = {b};\n        dy_map_link(&r.m, q[j].h, j);\n    }}\n    r.m.len = r.m.used;\n    return r;\n")
            }
            Ty::List(x) if self.in_columns(t) => {
                let (get, c, e) = (self.item(t, "(*v)", "i"), self.copy_call(x, "x"), self.cty(x));
                let (set, row) = (self.set_item(t, "r", "i", &c), self.item_size(t));
                format!("    {n} r = {{dy_alloc(v->len, {row}), v->len, v->len}};\n    for (int64_t i = 0; i < v->len; i++) {{ {e} x = {get}; {set} }}\n    return r;\n")
            }
            Ty::List(x) => {
                let c = self.copy_call(x, "v->p[i]");
                let e = self.cty(x);
                format!("    {n} r = {{dy_alloc(v->len, sizeof({e})), v->len, v->len}};\n    for (int64_t i = 0; i < v->len; i++) r.p[i] = {c};\n    return r;\n")
            }
            Ty::Array(x, k) => {
                let c = self.copy_call(x, "v->a[i]");
                format!("    {n} r;\n    for (int64_t i = 0; i < {k}; i++) r.a[i] = {c};\n    return r;\n")
            }
            _ => {
                let mut s = format!("    {n} r = *v;\n");
                for (v, ps) in self.paths(t) {
                    let mut line = String::new();
                    for (p, x) in ps {
                        if self.drops(&x) {
                            let c = self.copy_call(&x, &format!("v->{p}"));
                            write!(line, "r.{p} = {c}; ").unwrap();
                        }
                    }
                    if !line.is_empty() {
                        match v {
                            Some(i) => writeln!(s, "    if (v->tag == {i}) {{ {line}}}").unwrap(),
                            None => writeln!(s, "    {line}").unwrap(),
                        }
                    }
                }
                s + "    return r;\n"
            }
        }
    }

    fn eq_body(&mut self, t: &Ty) -> String {
        match t {
            // the same pairs, in whatever order they came
            Ty::Map(_, v) => {
                let (n, seek) = (self.cty(t), self.ask("seek", t));
                let c = self.eq_call(v, "p[i].v", "q[j].v");
                format!("    if (a->m.len != b->m.len) return false;\n    const {n}_e *p = (const {n}_e *)a->m.p, *q = (const {n}_e *)b->m.p;\n    for (int64_t i = 0; i < a->m.used; i++) {{\n        if (!p[i].h) continue;\n        int64_t j = {seek}(b, p[i].k, p[i].h);\n        if (j < 0 || !{c}) return false;\n    }}\n    return true;\n")
            }
            Ty::List(x) if self.in_columns(t) => {
                let (g, h) = (self.item(t, "(*a)", "i"), self.item(t, "(*b)", "i"));
                let (c, e) = (self.eq_call(x, "x", "y"), self.cty(x));
                format!("    if (a->len != b->len) return false;\n    for (int64_t i = 0; i < a->len; i++) {{ {e} x = {g}, y = {h}; if (!{c}) return false; }}\n    return true;\n")
            }
            Ty::List(x) => {
                let c = self.eq_call(x, "a->p[i]", "b->p[i]");
                format!("    if (a->len != b->len) return false;\n    for (int64_t i = 0; i < a->len; i++) if (!{c}) return false;\n    return true;\n")
            }
            Ty::Array(x, n) => {
                let c = self.eq_call(x, "a->a[i]", "b->a[i]");
                format!("    for (int64_t i = 0; i < {n}; i++) if (!{c}) return false;\n    return true;\n")
            }
            _ => {
                let mut s = String::new();
                for (v, ps) in self.paths(t) {
                    let mut c = vec!["true".to_string()];
                    for (p, x) in ps {
                        c.push(self.eq_call(&x, &format!("a->{p}"), &format!("b->{p}")));
                    }
                    let c = c.join(" && ");
                    match v {
                        Some(i) => {
                            if i == 0 {
                                s += "    if (a->tag != b->tag) return false;\n";
                            }
                            writeln!(s, "    if (a->tag == {i}) return {c};").unwrap();
                        }
                        None => writeln!(s, "    return {c};").unwrap(),
                    }
                }
                s + "    return true;\n"
            }
        }
    }

    fn show_body(&mut self, t: &Ty) -> String {
        let put = |s: &str| format!("dy_str_put(b, {}, {});", c_text(s), s.len());
        match t {
            Ty::Map(k, v) => {
                let (n, a, c) = (self.cty(t), self.show(k, "b", "p[i].k", true), self.show(v, "b", "p[i].v", true));
                format!(
                    "    {}\n    if (!v->m.len) {}\n    const {n}_e *p = (const {n}_e *)v->m.p;\n    bool first = true;\n    for (int64_t i = 0; i < v->m.used; i++) {{\n        if (!p[i].h) continue;\n        if (!first) {}\n        first = false;\n        {a} {} {c}\n    }}\n    {}\n",
                    put("["),
                    put(":"),
                    put(", "),
                    put(": "),
                    put("]")
                )
            }
            Ty::List(x) if self.in_columns(t) => {
                let (g, c, e) = (self.item(t, "(*v)", "i"), self.show(x, "b", "x", true), self.cty(x));
                format!("    {}\n    for (int64_t i = 0; i < v->len; i++) {{ if (i) {} {e} x = {g}; {c} }}\n    {}\n", put("["), put(", "), put("]"))
            }
            Ty::List(x) => {
                let c = self.show(x, "b", "v->p[i]", true);
                format!("    {}\n    for (int64_t i = 0; i < v->len; i++) {{ if (i) {} {c} }}\n    {}\n", put("["), put(", "), put("]"))
            }
            Ty::Array(x, n) => {
                let c = self.show(x, "b", "v->a[i]", true);
                format!("    {}\n    for (int64_t i = 0; i < {n}; i++) {{ if (i) {} {c} }}\n    {}\n", put("["), put(", "), put("]"))
            }
            // a point, a vector and a way look the way they are written
            Ty::Named(n, a) if matches!(&**n, "vector" | "point" | "pose") => {
                let fields = self.ck.fields(t).unwrap_or_default();
                let (head, from) = match &**n {
                    "vector" => (format!("{}.vec(", a[1]), 0),
                    "point" => (format!("{}.point(", a[0]), 0),
                    _ => (format!("{}.on({}, ", a[0], a[1]), 9),
                };
                let mut s = format!("    {}\n", put(&head));
                for (i, (f, x)) in fields[from..].iter().enumerate() {
                    let c = self.show(x, "b", &format!("v->f_{f}"), true);
                    writeln!(s, "    {} {c}", if i > 0 { put(", ") } else { String::new() }).unwrap();
                }
                if from > 0 {
                    // roll, pitch and yaw again. Looking straight up or down, roll and yaw are one turn
                    s += "    double sine = 0.0 - v->f_zx;\n    if (!(sine < 1)) sine = 1;\n    if (!(sine > -1)) sine = -1;\n    double roll = 0, pitch = asin(sine), yaw = atan2(-v->f_xy, v->f_yy);\n    if (fabs(v->f_zx) < 0.999999) { roll = atan2(v->f_zy, v->f_zz); yaw = atan2(v->f_yx, v->f_xx); }\n";
                    // `+ 0.0` makes a zero with a minus in front a plain zero
                    for angle in ["roll", "pitch", "yaw"] {
                        writeln!(s, "    {} dy_show_qty(b, {angle} + 0.0, \"rad\");", put(", ")).unwrap();
                    }
                }
                writeln!(s, "    {}", put(")")).unwrap();
                s
            }
            Ty::Named(n, _) => {
                let fields = self.ck.fields(t).unwrap_or_default();
                let vs = self.ck.variants(t).unwrap_or_default();
                let mut s = String::new();
                if vs.is_empty() {
                    writeln!(s, "    {}", put(&format!("{n} {{"))).unwrap();
                    for (i, (f, x)) in fields.iter().enumerate() {
                        let c = self.show(x, "b", &format!("v->f_{f}"), true);
                        writeln!(s, "    {} {c}", put(&format!("{} {f}: ", if i > 0 { "," } else { "" }))).unwrap();
                    }
                    writeln!(s, "    (void)v; {}", put(if fields.is_empty() { "}" } else { " }" })).unwrap();
                }
                for (i, (n, xs)) in vs.iter().enumerate() {
                    write!(s, "    if (v->tag == {i}) {{ {}", put(n)).unwrap();
                    for (j, x) in xs.iter().enumerate() {
                        let c = self.show(x, "b", &format!("v->u.v{i}.a{j}"), true);
                        write!(s, " {} {c}", put(if j > 0 { ", " } else { "(" })).unwrap();
                    }
                    writeln!(s, " {} }}", if xs.is_empty() { String::new() } else { put(")") }).unwrap();
                }
                s
            }
            _ => String::new(),
        }
    }

    // ---- functions ----

    fn signature(&mut self, i: usize, f: &FnInst) -> String {
        let mut ps = vec![];
        for (v, m) in &f.params {
            let var = &f.vars[*v];
            let t = self.cty(&var.ty);
            ps.push(match (var.ptr, m) {
                (true, Mode::Mut) => format!("{t} *restrict v{v}_{}", var.name),
                (true, _) => format!("const {t} *v{v}_{}", var.name),
                _ => format!("{t} v{v}_{}", var.name),
            });
        }
        let ps = if ps.is_empty() { "void".into() } else { ps.join(", ") };
        format!("static {} {}({ps})", self.cty(&f.ret), self.fnames[i])
    }

    /// How an exported function looks from C: its declaration, and a body that
    /// calls the real one. The header gets the names from the program, with the
    /// unit of every measurement, and the name of the library in front: a plain
    /// `open` or `raise` would take the place of the one that C already has.
    fn export(&mut self, i: usize, f: &FnInst, lib: &str) -> (String, String) {
        let header = !lib.is_empty();
        let unit = |g: &Gen, t: &Ty| if header { g.unit_note(t) } else { String::new() };
        let mut ps = vec![];
        let mut args = vec![];
        let mut pre = String::new();
        for (k, (v, _)) in f.params.iter().enumerate() {
            let var = &f.vars[*v];
            let word = C_WORDS.contains(&var.name.as_str());
            let name = if header { format!("{}{}", var.name, if word { "_" } else { "" }) } else { format!("a{k}") };
            if three(&var.ty) {
                // a point or a vector comes as three numbers
                ps.push(format!("const double {name}[3]{}", unit(self, &var.ty)));
                writeln!(pre, "{} b{k};\nb{k}.f_x = a{k}[0];\nb{k}.f_y = a{k}[1];\nb{k}.f_z = a{k}[2];", self.cty(&var.ty)).unwrap();
                args.push(format!("&b{k}"));
                continue;
            }
            ps.push(format!("{} {name}{}", self.cty(&var.ty), unit(self, &var.ty)));
            args.push(format!("a{k}"));
        }
        let call = format!("{}({})", self.fnames[i], args.join(", "));
        let back = f.ret.as_option().unwrap_or(&f.ret).clone();
        let (ret, body) = if three(&back) {
            // and goes back as three, which the caller has room for
            ps.push(format!("double out[3]{}", unit(self, &back)));
            let set = |from: &str| format!("out[0] = {from}.f_x;\nout[1] = {from}.f_y;\nout[2] = {from}.f_z;\n");
            if f.ret.as_option().is_some() {
                ("bool".to_string(), format!("{pre}{} r = {call};\nif (r.tag == 0) {{\n{}}}\nreturn r.tag == 0;\n", self.cty(&f.ret), set("r.u.v0.a0")))
            } else {
                ("void".to_string(), format!("{pre}{} r = {call};\n{}", self.cty(&f.ret), set("r")))
            }
        } else if let Some(t) = f.ret.as_option() {
            ps.push(format!("{} *out{}", self.cty(t), unit(self, t)));
            ("bool".to_string(), format!("{pre}{} r = {call};\nif (r.tag == 0) *out = r.u.v0.a0;\nreturn r.tag == 0;\n", self.cty(&f.ret)))
        } else if f.ret == Ty::Unit {
            ("void".to_string(), format!("{pre}{call};\n"))
        } else {
            (format!("{}{}", self.cty(&f.ret), unit(self, &f.ret)), format!("{pre}return {call};\n"))
        };
        let name = if header { format!("{lib}_{}", f.name) } else { format!("e_{}", f.name) };
        (format!("{ret} {name}({})", if ps.is_empty() { "void".into() } else { ps.join(", ") }), body)
    }

    /// The comment above an exported function, and the line it was declared with.
    fn told(&self, name: &str) -> (Vec<String>, String) {
        let func = &self.ck.funcs[name];
        let text = &self.src.files[func.span.file as usize].1;
        let start = text[..func.span.lo as usize].rfind('\n').map_or(0, |p| p + 1);
        let mut notes: Vec<String> =
            text[..start].lines().rev().take_while(|l| l.trim_start().starts_with("//")).map(|l| l.trim_start().trim_start_matches('/').trim().to_string()).collect();
        notes.reverse();
        (notes, text[start..].split('{').next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" "))
    }

    /// A Python module that loads the shared library and gives every exported
    /// function the types it has in C. Without them Python would pass a `double`
    /// as a whole number.
    fn python(&mut self, lib: &str, motors: bool, sim: bool) -> String {
        let insts = std::mem::take(&mut self.ck.insts);
        let word = c_word(lib);
        let from = std::path::Path::new(&self.src.files[0].0).file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
        let mut p = format!("\"\"\"Made by `dyno lib {from} --python`. Change {from}, not this file.\n\nA measurement is a plain number in metres, kilograms, seconds, amperes, kelvin\nand radians. Call these functions from one thread.");
        if motors {
            p.push_str(" While a motor is on, call\nat least every 50 ms: `dyno_look()` if there is nothing else to ask. If no call\ncomes for a tenth of a second, or Python crashes or ends, every motor gets its\n`off` value. A program that stopped calling is ended. After an error that\nnothing catches the motors are off before Python reports it.");
        }
        write!(p, "\n\"\"\"\nimport atexit as _atexit\nimport ctypes as _c\nimport os as _os\nimport sys as _sys\n\n_file = {{\"darwin\": \"lib{lib}.dylib\", \"win32\": \"{lib}.dll\"}}.get(_sys.platform, \"lib{lib}.so\")\n_lib = _c.CDLL(_os.path.join(_os.path.dirname(_os.path.abspath(__file__)), _file))\n\n\ndef _c_function(name, result, *values):\n    f = getattr(_lib, name)\n    f.restype = result\n    f.argtypes = list(values)\n    return f\n").unwrap();
        if sim {
            p = self.sim_python(lib, &insts);
        }
        if insts.iter().any(|f| f.role == Role::Export && f.params.iter().any(|(v, _)| three(&f.vars[*v].ty))) {
            p.push_str("\n\ndef _three(v):\n    \"\"\"A point or a vector: x, y and z.\"\"\"\n    x, y, z = v\n    return (_c.c_double * 3)(x, y, z)\n");
        }
        let safe = |n: &str| if PY_WORDS.contains(&n) || n.starts_with("dyno_") || (sim && sim::WORDS.contains(&n)) { format!("{n}_") } else { n.to_string() };
        for f in insts.iter().filter(|f| f.role == Role::Export && !(sim && f.name == "main")) {
            let ctype = |g: &mut Gen, t: &Ty| format!("_c.c_{}", g.cty(t).trim_end_matches("_t"));
            let (mut names, mut types, mut given) = (vec![], vec![], vec![]);
            for (v, _) in &f.params {
                let var = &f.vars[*v];
                names.push(safe(&var.name));
                if three(&var.ty) {
                    // a point or a vector is three numbers: a tuple, a list
                    types.push("_c.POINTER(_c.c_double)".to_string());
                    given.push(format!("_three({})", safe(&var.name)));
                    continue;
                }
                types.push(ctype(self, &var.ty));
                given.push(safe(&var.name));
            }
            let (notes, sig) = self.told(&f.name);
            let mut doc: Vec<String> = notes.iter().map(|n| n.replace('\\', "/").replace('"', "'")).collect();
            if !doc.is_empty() {
                doc.push(String::new());
            }
            doc.push(sig.replace('\\', "/").replace('"', "'"));
            let name = safe(&f.name);
            // `_f_`, so that a function called `c` or `lib` doesn't take the place of what the module needs itself
            let call = format!("_f_{}({}", f.name, given.join(", "));
            let back = f.ret.as_option().unwrap_or(&f.ret).clone();
            let (result, body) = if three(&back) {
                types.push("_c.POINTER(_c.c_double)".to_string());
                let more = if names.is_empty() { "" } else { ", " };
                if f.ret.as_option().is_some() {
                    doc.push("x, y and z, or None when there is no value.".into());
                    ("_c.c_bool".to_string(), format!("    out = (_c.c_double * 3)()\n    return tuple(out) if {call}{more}out) else None\n"))
                } else {
                    doc.push("x, y and z.".into());
                    ("None".to_string(), format!("    out = (_c.c_double * 3)()\n    {call}{more}out)\n    return tuple(out)\n"))
                }
            } else if let Some(t) = f.ret.as_option() {
                types.push(format!("_c.POINTER({})", ctype(self, t)));
                doc.push("None when there is no value.".into());
                let more = if names.is_empty() { "" } else { ", " };
                ("_c.c_bool".to_string(), format!("    out = {}()\n    return out.value if {call}{more}_c.byref(out)) else None\n", ctype(self, t)))
            } else if f.ret == Ty::Unit {
                ("None".to_string(), format!("    {call})\n"))
            } else {
                (ctype(self, &f.ret), format!("    return {call})\n"))
            };
            let types: String = types.iter().map(|t| format!(", {t}")).collect();
            write!(p, "\n\n_f_{} = _c_function(\"{word}_{}\", {result}{types})\n\n\ndef {name}({}):\n    \"\"\"{}\"\"\"\n{body}", f.name, f.name, names.join(", "), doc.join("\n    ").replace("\n    \n", "\n\n")).unwrap();
        }
        self.ck.insts = insts;
        p.push_str(&self.settings_python(&word));
        let insts = std::mem::take(&mut self.ck.insts);
        if sim {
            p.push_str(&sim::python_end(&c_word(lib), insts.iter().any(|f| f.name == "main" && !f.test)));
            self.ck.insts = insts;
            return p;
        }
        if motors {
            // Python can take longer than a tenth of a second to report an error or to
            // leave, and a program that was ended for that never shows its error
            write!(p, "\n\ndef _failed(*error):\n    _lib.{word}_dyno_failed()\n    _reported(*error)\n\n\n_reported = _sys.excepthook\n_sys.excepthook = _failed\n_atexit.register(_lib.{word}_dyno_failed)\n").unwrap();
        }
        write!(p, "\n\ndef dyno_look():\n    \"\"\"Looks at the rules of the motors.\"\"\"\n    _lib.{word}_dyno_look()\n\n\ndef dyno_stop():\n    \"\"\"The normal end: every motor gets its `off` value, and none runs after it.\"\"\"\n    _lib.{word}_dyno_stop()\n").unwrap();
        self.ck.insts = insts;
        p
    }

    /// A measurement is a plain number in C, so the header says in which unit.
    fn unit_note(&self, t: &Ty) -> String {
        match t {
            Ty::Qty(d) => format!(" /* {} */", d.name()),
            Ty::Range(n) => self.unit_note(&self.ck.ranges[&**n].base),
            Ty::Named(n, a) if &**n == "vector" => format!(" /* x, y, z in {}{} */", a[1], if let Ty::Qty(d) = &a[0] { format!(", in {}", d.name()) } else { String::new() }),
            Ty::Named(n, a) if &**n == "point" => format!(" /* x, y, z in {}, in m */", a[0]),
            Ty::Named(n, a) if &**n == "pose" => format!(" /* where {} is in {}: x, y, z in m, then its turn as x, y, z, w */", a[0], a[1]),
            _ => String::new(),
        }
    }

    /// The header of a library: what C can call, and what it has to bring.
    fn header(&mut self, lib: &str, motors: bool, use_: For) -> String {
        let mcu = use_ == For::Mcu;
        let insts = std::mem::take(&mut self.ck.insts);
        let guard = c_word(lib).to_ascii_uppercase();
        let file = &self.src.files[0];
        let from = std::path::Path::new(&file.0).file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
        let mut h = format!("// Made by `dyno lib {from}`. Change {from}, not this file.\n//\n// Call the library from one thread.");
        if mcu {
            h = format!("// Made by `dyno mcu {from}`. Change {from}, not this file.\n//\n// Build {lib}.c with your firmware. It needs no operating system: only the\n// functions below, and `malloc`, `memcpy` and `math.h` from the C library.");
        } else if motors {
            h.push_str(" While a motor is on, call it at least every\n// 50 ms: `dyno_look()` if there is nothing else to ask. The rules of the motors\n// are looked at with every call. If no call comes for a tenth of a second, or the\n// process crashes or ends, every motor gets its `off` value. A process that\n// stopped calling is ended.");
        }
        write!(h, "\n#ifndef DYNO_{guard}_H\n#define DYNO_{guard}_H\n#include <stdbool.h>\n#include <stdint.h>\n#ifdef __cplusplus\nextern \"C\" {{\n#endif\n").unwrap();
        for (i, f) in insts.iter().enumerate().filter(|(_, f)| f.role == Role::Export) {
            let (notes, sig) = self.told(&f.name);
            h.push('\n');
            for n in notes {
                writeln!(h, "// {n}").unwrap();
            }
            writeln!(h, "// {sig}\n{};", self.export(i, f, &c_word(lib)).0).unwrap();
        }
        if use_ != For::C && insts.iter().any(|f| f.name == "main" && !f.test) {
            write!(h, "\n// Runs `main`. When it comes back, every motor has its `off` value.\nvoid {}_main(void);\n", c_word(lib)).unwrap();
        }
        if mcu {
            h.push_str("\n// Call this from a timer interrupt, every millisecond or so. It says when the\n// rules of the motors are due. If a motor is on and the program doesn't come\n// round to them for a tenth of a second, it gives every motor its `off` value\n// from inside the interrupt and calls `dyno_halt`.\nvoid dyno_tick(void);\n// Says where the stack of the program ends: its lowest address. Then a function\n// that never stops calling itself ends with a message before the stack is full.\nvoid dyno_stack(void *lowest);\n");
        }
        if mcu {
            h.push_str("\n// Looks at the rules of the motors.\nvoid dyno_look(void);\n// The normal end: every motor gets its `off` value, and none runs after it.\nvoid dyno_stop(void);\n// The program failed: the same, and what a motor gets `on crash` too.\nvoid dyno_failed(void);\n");
        } else {
            let w = c_word(lib);
            write!(h, "\n// Looks at the rules of the motors.\nvoid {w}_dyno_look(void);\n// The normal end: every motor gets its `off` value, and none runs after it.\nvoid {w}_dyno_stop(void);\n// The program failed: the same, and what a motor gets `on crash` too.\nvoid {w}_dyno_failed(void);\n").unwrap();
            // each library has its own motors, so with two of them the short names say too little
            write!(h, "\n// The same three by their short names, for a program with one Dyno library.\n// With two, each has its own motors: say which one, as in `{w}_dyno_look()`.\n#ifndef DYNO_SHORT_NAMES\n#define DYNO_SHORT_NAMES\nstatic inline void dyno_look(void) {{ {w}_dyno_look(); }}\nstatic inline void dyno_stop(void) {{ {w}_dyno_stop(); }}\nstatic inline void dyno_failed(void) {{ {w}_dyno_failed(); }}\n#else\n#define dyno_look() with_two_dyno_libraries_say_which_one_as_in_{w}_dyno_look()\n#define dyno_stop() with_two_dyno_libraries_say_which_one_as_in_{w}_dyno_stop()\n#define dyno_failed() with_two_dyno_libraries_say_which_one_as_in_{w}_dyno_failed()\n#endif\n").unwrap();
        }
        if mcu {
            h.push_str("\n// The program calls these four. Write them in your firmware.\n// Seconds since the chip started. It never goes back, and `dyno_tick` asks it too.\ndouble dyno_now(void);\n// Waits that long.\nvoid dyno_sleep(double seconds);\n// Where `print` and messages go, such as a serial port.\nvoid dyno_write(const char *text, int n);\n// The program failed and the motors are off. This must not come back.\nvoid dyno_halt(void);\n");
        }
        if insts.iter().any(|f| f.ext && f.role == Role::Sensor(true)) {
            let name = if mcu { "dyno_taken".to_string() } else { format!("{}_dyno_taken", c_word(lib)) };
            write!(h, "\n// The function of a sensor with `fresh` can call this before it gives its\n// reading: the reading was taken that many seconds ago. `fresh` counts from then.\nvoid {name}(double seconds_ago);\n").unwrap();
        }
        // every motor, sensor and other function that the program takes from C
        let mut theirs = String::new();
        for f in insts.iter().filter(|f| f.ext && matches!(f.role, Role::Plain | Role::Motor(..) | Role::Sensor(_))) {
            let mut name = f.name.split('\'').next().unwrap();
            if f.name != name && !f.name.ends_with("'run") {
                continue;
            }
            let mut ps = vec![];
            // a group is one function, which is told the number of the case
            let group = self.ck.families.iter().find(|g| self.by_case && g.members.iter().any(|m| m.0 == name)).cloned();
            if let Some(g) = &group {
                if g.members[0].0 != name {
                    continue;
                }
                name = &g.name;
                for (by, cases) in g.by.iter().zip(&g.cases) {
                    let word = if C_WORDS.contains(&by.0.as_str()) { "_" } else { "" };
                    let all: Vec<String> = cases.iter().enumerate().map(|(k, c)| format!("{k} {c}")).collect();
                    ps.push(format!("int {}{word} /* {} */", by.0, all.join(", ")));
                }
            }
            for (v, _) in &f.params {
                let var = &f.vars[*v];
                let word = if C_WORDS.contains(&var.name.as_str()) { "_" } else { "" };
                if three(&var.ty) || seven(&var.ty) {
                    ps.push(format!("const double {}{word}[{}]{}", var.name, if seven(&var.ty) { 7 } else { 3 }, self.unit_note(&var.ty)));
                    continue;
                }
                ps.push(format!("{} {}{word}{}", self.cty(&var.ty), var.name, self.unit_note(&var.ty)));
            }
            let back = f.ret.as_option().unwrap_or(&f.ret);
            let ret = if three(back) || seven(back) {
                ps.push(format!("double out[{}]{}", if seven(back) { 7 } else { 3 }, self.unit_note(back)));
                if f.ret.as_option().is_some() { "bool" } else { "void" }.to_string()
            } else if let Some(t) = f.ret.as_option() {
                ps.push(format!("{} *out{}", self.cty(t), self.unit_note(t)));
                "bool".to_string()
            } else if f.ret == Ty::Unit || matches!(f.role, Role::Motor(..)) {
                "void".to_string()
            } else {
                format!("{}{}", self.cty(&f.ret), self.unit_note(&f.ret))
            };
            let name = self.driver_symbol(name, f.role);
            writeln!(theirs, "{ret} {name}({});", if ps.is_empty() { "void".into() } else { ps.join(", ") }).unwrap();
        }
        // C++ has no way to say the name of a function that is one of its words
        let theirs: String = theirs
            .lines()
            .map(|l| {
                let name = l.split('(').next().and_then(|l| l.rsplit(' ').next()).unwrap_or("");
                if C_WORDS.contains(&name) { format!("#ifndef __cplusplus\n{l}\n#endif\n") } else { format!("{l}\n") }
            })
            .collect();
        if !theirs.is_empty() {
            write!(h, "\n// {} calls these. Write them in your {}.\n{theirs}", if mcu { "The program" } else { "The library" }, if mcu { "firmware" } else { "program" }).unwrap();
        }
        h.push_str("\n#ifdef __cplusplus\n}\n#endif\n#endif\n");
        self.ck.insts = insts;
        h
    }

    // The node defines these in C++. A topic name can be a keyword there.
    fn driver_symbol(&self, name: &str, role: Role) -> String {
        if self.ros && matches!(role, Role::Sensor(_) | Role::Motor(..) | Role::Stop) {
            format!("dy_ros_{name}")
        } else {
            name.to_string()
        }
    }

    /// The group that this motor or sensor is one of, and the numbers of its
    /// cases, where C has one function for the whole group.
    fn one_of(&self, name: &str) -> Option<(String, Vec<usize>)> {
        if !self.by_case {
            return None;
        }
        self.ck.families.iter().find_map(|g| g.members.iter().find(|m| m.0 == name).map(|m| (g.name.clone(), m.1.clone())))
    }

    /// The C declaration of an `extern fn`, and a body that calls it. `T?` comes
    /// back as `bool name(..., T *out)`.
    fn outside(&mut self, i: usize, f: &FnInst) -> (String, String) {
        let mut tys = vec![];
        let mut args = vec![];
        for (v, _) in &f.params {
            tys.push(self.cty(&f.vars[*v].ty));
            args.push(format!("v{v}_{}", f.vars[*v].name));
        }
        let name = f.name.split('\'').next().unwrap();
        match f.role {
            Role::Sent => return (String::new(), format!("return m_{name}.any ? m_{name}.last : {};", args[0])),
            Role::Past => {
                // the newest one that is at least that old. Before anything was sent
                // the motor had its `off` value, and what the table has lost is not known.
                let t = self.cty(&f.ret);
                if !self.ck.past.contains(name) {
                    return (String::new(), format!("{t} r;\nr.tag = 0;\nr.u.v0.a0 = m_{name}.any ? m_{name}.last : {};\nreturn r;", args[0]));
                }
                return (String::new(), format!("{t} r;\nr.tag = 0;\ndouble then = dy_now() - {ago};\nint n = h_{name}.n, lo = n > {PAST} ? n - {PAST} : 0;\nfor (int i = n - 1; i >= lo; i--) if (h_{name}.at[i % {PAST}] <= then) {{\nr.u.v0.a0 = h_{name}.v[i % {PAST}];\nreturn r;\n}}\nr.u.v0.a0 = {off};\nif (lo > 0) r.tag = 1;\nreturn r;", ago = args[1], off = args[0]));
            }
            Role::Given => return (String::new(), self.given(name, f, &args)),
            Role::Changing => return (String::new(), self.changing(name, f, &args)),
            Role::Age => return (String::new(), format!("{} r;\nr.tag = !s_{name}.any;\nr.u.v0.a0 = s_{name}.any ? dy_now() - s_{name}.at : 0;\nreturn r;", self.cty(&f.ret))),
            Role::Rest => return (String::new(), format!("m_{name}.on = false;\nreturn 0;")),
            Role::Log => {
                let Ty::List(item) = &f.ret else { unreachable!() };
                let (list, item) = (self.cty(&f.ret), self.cty(item));
                if !self.tests {
                    return (String::new(), format!("{list} r = {{0}};\nreturn r;"));
                }
                return (String::new(), format!("{list} r = {{0}};\nif (l_{name}.n) {{\nr.p = dy_alloc(l_{name}.n, sizeof({item}));\nmemcpy(r.p, l_{name}.p, l_{name}.n * sizeof({item}));\nr.len = r.cap = l_{name}.n;\n}}\nreturn r;"));
            }
            Role::Missed => {
                // which rules of this motor have stopped it in some test
                let rules = self.ck.funcs.keys().filter(|k| k.starts_with(&format!("{name}'when"))).count().max(1);
                let note = if self.tests { format!("r_{name}[{}] = true;\n", args[0]) } else { String::new() };
                return (format!("static bool r_{name}[{rules}];"), format!("{note}return 0;"));
            }
            _ => {}
        }
        let plain = tys.clone();
        let shim = self.shim(name, f);
        if shim.is_some() {
            for (a, (v, _)) in args.iter_mut().zip(&f.params) {
                if f.vars[*v].ptr {
                    *a = format!("*{a}");
                }
            }
        }
        let (ret, body) = if matches!(f.role, Role::Motor(..)) {
            // it says whether the motor got the value
            ("void".into(), format!("x_{name}({});\nreturn true;", args.join(", ")))
        } else if let Some(t) = f.ret.as_option() {
            tys.push(format!("{} *", self.cty(t)));
            args.push("&r.u.v0.a0".into());
            ("bool".into(), format!("{} r;\nr.tag = !x_{name}({});\nreturn r;", self.cty(&f.ret), args.join(", ")))
        } else if f.ret == Ty::Unit {
            ("void".into(), format!("x_{name}({});\nreturn 0;", args.join(", ")))
        } else {
            (self.cty(&f.ret), format!("return x_{name}({});", args.join(", ")))
        };
        let each = tys.clone();
        let tys = if tys.is_empty() { "void".into() } else { tys.join(", ") };
        let mut proto = match (self.tests, f.role) {
            // a test has no motor. What it would have got is kept for `all_sent`
            (true, Role::Motor(..)) => format!("static struct {{ {tys} *p; int64_t n, room; }} l_{name};\nstatic void x_{name}({tys} v) {{\nif (l_{name}.n == l_{name}.room) {{\nl_{name}.room = l_{name}.room ? l_{name}.room * 2 : 16;\nl_{name}.p = realloc(l_{name}.p, l_{name}.room * sizeof v);\nif (!l_{name}.p) abort();\n}}\nl_{name}.p[l_{name}.n++] = v;\n}}"),
            (true, Role::Stop) => format!("static void x_{name}({tys} v);"),
            (true, Role::Sensor(_)) if f.ret != Ty::Unit => self.reading(name, f, &plain),
            _ => match self.one_of(name) {
                // the one function of the group, with the number of each case first
                Some(_) if f.role == Role::Stop => format!("static void x_{name}({tys});"),
                Some((group, which)) => {
                    let ints: Vec<String> = which.iter().map(|_| "int".to_string()).chain(each.iter().cloned()).collect();
                    let named: Vec<String> = each.iter().enumerate().map(|(k, t)| format!("{t} a{k}")).collect();
                    let pass: Vec<String> = which.iter().map(|k| k.to_string()).chain((0..each.len()).map(|k| format!("a{k}"))).collect();
                    let named = if named.is_empty() { "void".to_string() } else { named.join(", ") };
                    format!("extern {ret} y_{group}({}) DY_SYMBOL({group});
static {ret} x_{name}({named}) {{
{}y_{group}({});
}}", ints.join(", "), if ret == "void" { "" } else { "return " }, pass.join(", "))
                }
                None => shim.unwrap_or_else(|| format!("extern {ret} x_{name}({tys}) DY_SYMBOL({});", self.driver_symbol(name, f.role))),
            },
        };
        if self.tape != Tape::No && !self.tests {
            proto = self.taped(name, f, &ret, &each, proto);
        }
        let at = |g: &Gen, part: &str| g.fnames.iter().find(|n| n.split_once('_').map_or(false, |x| x.1 == format!("{name}__{part}"))).cloned().unwrap_or_default();
        let body = match f.role {
            Role::Motor(..) => {
                let value = self.cty(&f.vars[0].ty);
                write!(proto, "\nstatic struct {{ bool used, done, any; volatile bool on, busy; {value} last; }} m_{name};").unwrap();
                if self.ck.past.contains(name) {
                    // what it got and when, for `sent(name, 200ms)`: only a change is kept
                    write!(proto, "\nstatic struct {{ int n; double at[{PAST}]; {value} v[{PAST}]; }} h_{name};\nstatic void hp_{name}({value} v) {{\nint n = h_{name}.n;\nif (n > 0 && h_{name}.v[(n - 1) % {PAST}] == v) return;\nh_{name}.at[n % {PAST}] = dy_now();\nh_{name}.v[n % {PAST}] = v;\nh_{name}.n = n < 2 * {PAST} ? n + 1 : n + 1 - {PAST};\n}}").unwrap();
                }
                let kept = if self.ck.past.contains(name) { format!("hp_{name}({});\n", args[0]) } else { String::new() };
                // Ctrl+C in a library can turn the motors off while this call is on
                // its way to the driver, and the program around it may go on. Then
                // the driver got this value last, so it gets the `off` value again.
                // The same after a pause with Ctrl+Z, which went by while it was on its way.
                let off = at(self, "off");
                let again = format!("if (dy_ended) {{\nDY_PARK();\n{off}();\nreturn 0;\n}}\nif (DY_PAUSES != pauses) {{\n{off}();\nreturn 0;\n}}\n");
                let world = if self.world { "dy_world();\n" } else { "" };
                format!("{world}m_{name}.busy = true;\nDY_FENCE();\nif (dy_ended) {{\nm_{name}.busy = false;\nDY_PARK();\nreturn 0;\n}}\nint pauses = DY_PAUSES;\nm_{name}.used = m_{name}.on = m_{name}.any = true;\nm_{name}.last = {};\n{kept}{}", args[0], body.replacen(";\n", &format!(";\nm_{name}.busy = false;\n{again}"), 1))
            }
            Role::Stop => format!("{}m_{name}.on = false;\nm_{name}.any = true;\nm_{name}.last = {};\n{}m_{name}.busy = true;\n{}", if self.world { "dy_world();\n" } else { "" }, args[0], if self.ck.past.contains(name) { format!("if (!dy_ended) hp_{name}({});\n", args[0]) } else { String::new() }, body.replacen(";\n", &format!(";\nm_{name}.busy = false;\n"), 1)),
            Role::Sensor(true) if plain.is_empty() => {
                let t = self.cty(&f.ret);
                write!(proto, "\nstatic struct {{ bool any, held; double at; {t} last; }} s_{name};").unwrap();
                let limit = at(self, "fresh");
                // A reading that its driver calls older than this moment is that old:
                // an older one than the one that is kept is dropped, and one that is
                // too old when it comes is no reading.
                let aged = format!("if (dy_taken_ago > 0) {{\ndouble at = dy_now() - dy_taken_ago;\nif (!s_{name}.any || at >= s_{name}.at) {{\ns_{name}.any = true;\ns_{name}.at = at;\ns_{name}.last = r;\n}}\nif (dy_fresh(s_{name}.at, {limit}())) return s_{name}.last;\nr.tag = 1;\nreturn r;\n}}\n");
                format!("{t} r;\ndy_taken_ago = 0;\nif (x_{name}({})) {{\nr.tag = 0;\n{aged}s_{name}.any = true;\ns_{name}.at = dy_now();\ns_{name}.last = r;\nreturn r;\n}}\nif (s_{name}.any && dy_fresh(s_{name}.at, {limit}())) {{\ns_{name}.held = true;\nreturn s_{name}.last;\n}}\nr.tag = 1;\nreturn r;", args.join(", "))
            }
            Role::Sensor(true) => {
                // a sensor that is asked with values keeps the last reading of each of
                // them. When there are too many, a missed reading is just missing.
                let t = self.cty(&f.ret);
                let keys = &args[..plain.len()];
                write!(proto, "\nstatic struct {{ int n; bool held; double key[{KEPT}][{}]; double at[{KEPT}]; {t} last[{KEPT}]; }} s_{name};", keys.len()).unwrap();
                let limit = at(self, "fresh");
                let mut b = format!("{t} r;\ndy_taken_ago = 0;\nint i = 0;\nwhile (i < s_{name}.n && !({})) i++;\nif (x_{name}({})) {{\nr.tag = 0;\nbool added = i == s_{name}.n && i < {KEPT};\nif (added) {{\ns_{name}.n++;\n", same_key("s", name, keys), args.join(", "));
                for (k, a) in keys.iter().enumerate() {
                    writeln!(b, "s_{name}.key[i][{k}] = (double)({a});").unwrap();
                }
                write!(b, "}}\nif (dy_taken_ago > 0) {{\nif (i >= {KEPT}) {{\nif (!(dy_taken_ago <= {limit}())) r.tag = 1;\nreturn r;\n}}\ndouble at = dy_now() - dy_taken_ago;\nif (added || at >= s_{name}.at[i]) {{\ns_{name}.at[i] = at;\ns_{name}.last[i] = r;\n}}\nif (dy_fresh(s_{name}.at[i], {limit}())) return s_{name}.last[i];\nr.tag = 1;\nreturn r;\n}}\nif (i < {KEPT}) {{\ns_{name}.at[i] = dy_now();\ns_{name}.last[i] = r;\n}}\nreturn r;\n}}\nif (i < s_{name}.n && dy_fresh(s_{name}.at[i], {limit}())) {{\ns_{name}.held = true;\nreturn s_{name}.last[i];\n}}\nr.tag = 1;\nreturn r;").unwrap();
                b
            }
            _ => body,
        };
        let _ = i;
        (proto, body)
    }

    /// The numbers that a value from C is on a recording: one, or three for a
    /// point. Each is the C expression, its C type, and whether it is whole.
    fn tape_parts(&mut self, t: &Ty, at: &str) -> Vec<(String, String, bool)> {
        if three(t) {
            return ["x", "y", "z"].iter().map(|c| (format!("{at}.f_{c}"), "double".to_string(), false)).collect();
        }
        if seven(t) {
            return WAY.iter().map(|c| (format!("{at}.f_{c}"), "double".to_string(), false)).collect();
        }
        let base = match t {
            Ty::Range(n) => self.ck.ranges[&**n].base.clone(),
            _ => t.clone(),
        };
        vec![(at.to_string(), self.cty(t), matches!(base, Ty::Int(_) | Ty::Bool))]
    }

    /// With `--record` every function from C writes what it was asked and what it
    /// said. In a replay nothing from C is there, and the recording answers.
    fn taped(&mut self, name: &str, f: &FnInst, ret: &str, tys: &[String], real: String) -> String {
        let (kind, word) = match f.role {
            Role::Motor(..) | Role::Stop => ('m', "motor"),
            Role::Sensor(_) => ('s', "sensor"),
            _ => ('x', "extern"),
        };
        let sig: Vec<String> = tys.iter().enumerate().map(|(k, t)| format!("{t} p{k}")).collect();
        let sig = if sig.is_empty() { "void".to_string() } else { sig.join(", ") };
        if f.role == Role::Stop {
            return format!("static void x_{name}({sig});"); // the motor itself has it
        }
        let said: Vec<String> = f.params.iter().map(|(v, _)| f.vars[*v].ty.to_string()).collect();
        let back = if f.ret == Ty::Unit || kind == 'm' { String::new() } else { format!(" -> {}", f.ret) };
        self.tape_head.push(format!("{word} {name}({}){back}", said.join(", ")));
        let mut given = vec![];
        for (k, (v, _)) in f.params.iter().enumerate() {
            let t = f.vars[*v].ty.clone();
            given.extend(self.tape_parts(&t, &format!("p{k}")));
        }
        let maybe = f.ret.as_option().cloned();
        let out = match (&maybe, kind) {
            (_, 'm') => vec![],
            (Some(t), _) => self.tape_parts(t, &format!("(*p{})", tys.len() - 1)),
            (None, _) if f.ret == Ty::Unit => vec![],
            (None, _) => {
                let t = f.ret.clone();
                self.tape_parts(&t, "r")
            }
        };
        let pass: Vec<String> = (0..tys.len()).map(|k| format!("p{k}")).collect();
        let pass = pass.join(", ");
        let write = |parts: &[(String, String, bool)]| -> String { parts.iter().map(|(e, _, whole)| if *whole { format!("dy_rec_int((long long)({e}));\n") } else { format!("dy_rec_num((double)({e}));\n") }).collect() };
        let same = |parts: &[(String, String, bool)]| -> String { parts.iter().map(|(e, _, whole)| if *whole { format!("dy_tape_same_int((long long)({e}));\n") } else { format!("dy_tape_same_num((double)({e}));\n") }).collect() };
        let read = |parts: &[(String, String, bool)]| -> String { parts.iter().map(|(e, c, whole)| if *whole { format!("{e} = ({c})dy_tape_int();\n") } else { format!("{e} = ({c})dy_tape_num();\n") }).collect() };
        let label = c_text(&format!("{kind} {name}"));
        if self.tape == Tape::Record {
            let real = real.replace(&format!("x_{name}("), &format!("q_{name}("));
            let body = if kind == 'm' {
                format!("if (dy_tape_mine) {{\ndy_rec_text({label});\n{}dy_rec_end();\n}}\nq_{name}({pass});", write(&given))
            } else {
                let (call, give) = match (&maybe, f.ret == Ty::Unit) {
                    (Some(_), _) => (format!("bool ok = q_{name}({pass});"), "return ok;"),
                    (None, true) => (format!("q_{name}({pass});"), ""),
                    (None, false) => (format!("{ret} r = q_{name}({pass});"), "return r;"),
                };
                let answer = if maybe.is_some() { format!("dy_rec_int(ok);\nif (ok) {{\n{}}}\n", write(&out)) } else { write(&out) };
                // an `age` line before it says how old the driver called the reading
                let aged = if kind == 's' { "if (dy_taken_ago > 0) {\ndy_rec_text(\"age\");\ndy_rec_num(dy_taken_ago);\ndy_rec_end();\n}\n" } else { "" };
                format!("{call}\nif (dy_tape_mine) {{\n{aged}dy_rec_text({label});\n{}dy_rec_text(\" =\");\n{answer}dy_rec_end();\n}}\n{give}", write(&given))
            };
            return format!("{real}\nstatic {ret} x_{name}({sig}) {{\n{body}\n}}");
        }
        let lost = format!("if (!dy_tape_mine) dy_panic({}, \"a recording has no answer for a call from a parallel loop, where the order isn't the same twice\");\n", c_text(name));
        let body = if kind == 'm' {
            format!("dy_tape_want('m', {});\n{}dy_tape_done();", c_text(name), same(&given))
        } else {
            let (first, give) = match (&maybe, f.ret == Ty::Unit) {
                (Some(_), _) => (format!("bool ok = dy_tape_int() != 0;\nif (ok) {{\n{}}}\n", read(&out)), "return ok;".to_string()),
                (None, true) => (String::new(), String::new()),
                (None, false) => (format!("{ret} r;\n{}", read(&out)), "return r;".to_string()),
            };
            let aged = if kind == 's' { "dy_taken_ago = dy_tape_ago;\ndy_tape_ago = 0;\n" } else { "" };
            format!("dy_tape_want('{kind}', {});\n{aged}{}dy_tape_word();\n{first}dy_tape_done();\n{give}", c_text(name), same(&given))
        };
        format!("static {ret} x_{name}({sig}) {{\n{lost}{body}\n}}")
    }

    /// A point or a vector crosses to C as three numbers: `const double p[3]` on
    /// the way there, `double out[3]` on the way back. This is the C function as
    /// the driver writes it, and one around it that the program calls.
    fn shim(&mut self, name: &str, f: &FnInst) -> Option<String> {
        let back = f.ret.as_option().unwrap_or(&f.ret).clone();
        let wide = |t: &Ty| three(t) || seven(t);
        if !matches!(f.role, Role::Plain | Role::Sensor(_)) || !(wide(&back) || f.params.iter().any(|(v, _)| wide(&f.vars[*v].ty))) {
            return None;
        }
        let (mut theirs, mut ours, mut pass, mut pre) = (vec![], vec![], vec![], String::new());
        for (k, (v, _)) in f.params.iter().enumerate() {
            let t = &f.vars[*v].ty;
            let c = self.cty(t);
            ours.push(format!("{c} a{k}"));
            if three(t) {
                theirs.push("const double *".to_string());
                writeln!(pre, "double p{k}[3] = {{a{k}.f_x, a{k}.f_y, a{k}.f_z}};").unwrap();
                pass.push(format!("p{k}"));
            } else if seven(t) {
                theirs.push("const double *".to_string());
                let all: Vec<String> = WAY.iter().map(|n| format!("a{k}.f_{n}")).collect();
                writeln!(pre, "double m{k}[12] = {{{}}}, p{k}[7];\ndy_way_out(m{k}, p{k});", all.join(", ")).unwrap();
                pass.push(format!("p{k}"));
            } else {
                theirs.push(c);
                pass.push(format!("a{k}"));
            }
        }
        let maybe = f.ret.as_option().is_some();
        let c = self.cty(&back);
        let set = |to: &str| format!("{to}f_x = o[0];\n{to}f_y = o[1];\n{to}f_z = o[2];\n");
        let (cret, xret, body) = if seven(&back) {
            // seven numbers from C, of which four have to be a turn
            theirs.push("double *".into());
            pass.push("o".into());
            let call = format!("y_{name}({})", pass.join(", "));
            let set = |to: &str| WAY.iter().enumerate().map(|(i, n)| format!("{to}f_{n} = m[{i}];\n")).collect::<String>();
            if maybe {
                ours.push(format!("{c} *out"));
                ("bool".to_string(), "bool".to_string(), format!("{pre}double o[7], m[12];\nif (!{call}) return false;\nif (!dy_way_in(o, m)) return false;\n{}return true;", set("out->")))
            } else {
                let no = c_text(&format!("`{name}` gave four numbers that are no turn: together they have to be 1 long"));
                ("void".to_string(), c.clone(), format!("{pre}double o[7], m[12];\n{c} r;\n{call};\nif (!dy_way_in(o, m)) dy_panic(\"the C code\", {no});\n{}return r;", set("r.")))
            }
        } else if three(&back) {
            theirs.push("double *".into());
            pass.push("o".into());
            let call = format!("y_{name}({})", pass.join(", "));
            if maybe {
                ours.push(format!("{c} *out"));
                ("bool".to_string(), "bool".to_string(), format!("{pre}double o[3];\nif (!{call}) return false;\n{}return true;", set("out->")))
            } else {
                ("void".to_string(), c.clone(), format!("{pre}double o[3];\n{c} r;\n{call};\n{}return r;", set("r.")))
            }
        } else if maybe {
            theirs.push(format!("{c} *"));
            ours.push(format!("{c} *out"));
            pass.push("out".into());
            ("bool".to_string(), "bool".to_string(), format!("{pre}return y_{name}({});", pass.join(", ")))
        } else if f.ret == Ty::Unit {
            ("void".to_string(), "void".to_string(), format!("{pre}y_{name}({});", pass.join(", ")))
        } else {
            (c.clone(), c.clone(), format!("{pre}return y_{name}({});", pass.join(", ")))
        };
        let list = |v: Vec<String>| if v.is_empty() { "void".to_string() } else { v.join(", ") };
        Some(format!("extern {cret} y_{name}({}) DY_SYMBOL({});\nstatic {xret} x_{name}({}) {{\n{body}\n}}", list(theirs), self.driver_symbol(name, f.role), list(ours)))
    }

    /// In a test a sensor is a list of readings: what it was asked with, from
    /// when on, and the reading that the test gave for that. This is the sensor's
    /// side of it, which takes the newest one that has begun.
    fn reading(&mut self, name: &str, f: &FnInst, tys: &[String]) -> String {
        let value = self.cty(&f.ret);
        let ps: Vec<String> = tys.iter().enumerate().map(|(k, t)| format!("{t} a{k}")).collect();
        let same = same_key("t", name, &(0..tys.len()).map(|k| format!("a{k}")).collect::<Vec<_>>());
        let dots = if tys.is_empty() { "" } else { "..." };
        let find = format!(
            "int at = -1;\nfor (int i = 0; i < t_{name}.n; i++) if ({same} && t_{name}.from[i] <= dy_virtual_now && (at < 0 || t_{name}.from[i] >= t_{name}.from[at])) at = i;\nif (at < 0) dy_panic({}, \"this test gave it no reading. Write `given {name}({dots}) = ...` first\");",
            c_text(name)
        );
        let mut table = format!("static struct {{ int n; double key[{GIVEN}][{}]; double from[{GIVEN}]; double late[{GIVEN}]; {value} v[{GIVEN}]; }} t_{name};", tys.len().max(1));
        // After `given recorded(...)` the readings of a run are behind `r_`, with
        // the time each came. One that can be missing is given once, as the
        // driver gave it, and the newest one if several have come since.
        let mut taped = String::new();
        if tys.is_empty() {
            let one = self.cty(f.ret.as_option().unwrap_or(&f.ret));
            write!(table, "\nstatic struct {{ const double *t; const double *late; const bool *ok; const {one} *v; int n, next; double from; }} r_{name};").unwrap();
            let mut moving = String::new();
            if self.world {
                write!(table, "\nstatic struct {{ bool on; int64_t rate; {one} v; }} w_{name};").unwrap();
                moving = format!("if (w_{name}.on) {{\ndy_world();\n{}\n}}\n", if f.ret.as_option().is_some() { format!("*out = w_{name}.v;\nreturn true;") } else { format!("return w_{name}.v;") });
            }
            taped = moving + &if f.ret.as_option().is_some() {
                format!("if (r_{name}.t) {{\nint got = -1;\nfor (; r_{name}.next < r_{name}.n && r_{name}.t[r_{name}.next] <= dy_virtual_now - r_{name}.from; r_{name}.next++) if (r_{name}.ok[r_{name}.next]) got = r_{name}.next;\nif (got < 0) return false;\n*out = r_{name}.v[got];\ndy_taken_ago = r_{name}.late[got];\nreturn true;\n}}\n")
            } else {
                format!("if (r_{name}.t) {{\nwhile (r_{name}.next + 1 < r_{name}.n && r_{name}.t[r_{name}.next + 1] <= dy_virtual_now - r_{name}.from) r_{name}.next++;\nreturn r_{name}.v[r_{name}.next];\n}}\n")
            };
        }
        if let Some(t) = f.ret.as_option() {
            let ps = ps.iter().cloned().chain([format!("{} *out", self.cty(t))]).collect::<Vec<_>>().join(", ");
            return format!("{table}\nstatic bool x_{name}({ps}) {{\n{taped}{find}\nif (t_{name}.v[at].tag) return false;\n*out = t_{name}.v[at].u.v0.a0;\ndy_taken_ago = t_{name}.late[at];\nreturn true;\n}}");
        }
        let ps = if ps.is_empty() { "void".into() } else { ps.join(", ") };
        format!("{table}\nstatic {value} x_{name}({ps}) {{\n{taped}{find}\nreturn t_{name}.v[at];\n}}")
    }

    /// The readings of one recording as tables, for the tests that name it.
    fn recorded(&mut self, k: usize, r: &crate::tape::Recording, bare: &[&FnInst]) -> String {
        let number = |w: &str, whole: bool| -> String {
            if whole {
                return format!("{}LL", w.parse::<i64>().unwrap_or(0));
            }
            match w.parse::<f64>() {
                Ok(v) if v.is_nan() => "(0.0/0.0)".into(),
                Ok(v) if v.is_infinite() => format!("({}1.0/0.0)", if v < 0.0 { "-" } else { "" }),
                Ok(v) => format!("{v:?}"),
                Err(_) => "0.0".into(),
            }
        };
        let (mut out, mut has) = (String::new(), vec![]);
        let mut now = vec![];
        for f in bare {
            let name = f.name.as_str();
            now.push(format!("sensor {name}() -> {}", f.ret));
            let Some(all) = r.readings.get(name).filter(|a| !a.is_empty()) else { continue };
            let t = f.ret.as_option().unwrap_or(&f.ret).clone();
            let parts = self.tape_parts(&t, "");
            let one = self.cty(&t);
            let (mut times, mut ages, mut oks, mut values) = (vec![], vec![], vec![], vec![]);
            for (at, ago, reading) in all {
                times.push(format!("{at:?}"));
                ages.push(format!("{ago:?}"));
                oks.push(if reading.is_some() { "1" } else { "0" });
                let numbers: Vec<String> = match reading {
                    Some(words) if words.len() == parts.len() => parts.iter().zip(words).map(|((field, _, whole), w)| format!("{}{}", if field.is_empty() { String::new() } else { format!("{field} = ") }, number(w, *whole))).collect(),
                    _ => vec!["0".into()],
                };
                values.push(if three(&t) || seven(&t) { format!("{{{}}}", numbers.join(", ")) } else { numbers.join(", ") });
            }
            writeln!(out, "static const double rt_{k}_{name}[] = {{{}}};\nstatic const double ra_{k}_{name}[] = {{{}}};\nstatic const bool ro_{k}_{name}[] = {{{}}};\nstatic const {one} rv_{k}_{name}[] = {{{}}};", times.join(", "), ages.join(", "), oks.join(", "), values.join(", ")).unwrap();
            has.push((name.to_string(), all.len()));
        }
        if let Some((then, now)) = crate::tape::clash(&r.head, &now) {
            self.wrong.push(format!("{} was made with another program: there it is `{then}`, and here it is `{now}`", r.path));
        }
        self.recs.push(has);
        out
    }

    /// And this is the test's side: `given name(...) = reading after 2s`.
    fn given(&mut self, name: &str, f: &FnInst, args: &[String]) -> String {
        if !self.tests {
            return "return 0;".into(); // a test in a program that is built to run
        }
        let (keys, rest) = args.split_at(args.len() - 3);
        let (v, _) = f.params[f.params.len() - 3];
        let reading = if f.vars[v].ptr { format!("*{}", rest[0]) } else { rest[0].clone() };
        let mut out = format!("if (t_{name}.n == {GIVEN}) dy_panic({}, \"a test can give one sensor {GIVEN} readings at most\");\nint i = t_{name}.n++;\n", c_text(name));
        if keys.is_empty() {
            writeln!(out, "r_{name}.t = 0;").unwrap();
            if self.world {
                writeln!(out, "w_{name}.on = false;").unwrap();
            }
        }
        for (k, a) in keys.iter().enumerate() {
            writeln!(out, "t_{name}.key[i][{k}] = (double)({a});").unwrap();
        }
        write!(out, "t_{name}.from[i] = dy_virtual_now + ({} > 0 ? {} : 0);\nt_{name}.late[i] = {} > 0 ? {} : 0;\nt_{name}.v[i] = {reading};\nreturn 0;", rest[1], rest[1], rest[2], rest[2]).unwrap();
        out
    }

    /// `given name() = reading changing by rate`: the reading to start from, and
    /// which of the rates moves it from now on.
    fn changing(&mut self, name: &str, f: &FnInst, args: &[String]) -> String {
        if !self.world {
            return "return 0;".into(); // no test gives a rate
        }
        let (v, _) = f.params[0];
        let reading = if f.vars[v].ptr { format!("*{}", args[0]) } else { args[0].clone() };
        let start = if f.vars[v].ty.as_option().is_some() {
            format!("if (({reading}).tag) dy_panic({}, \"a reading that changes needs one to start from, and this is `none`\");\nw_{name}.v = ({reading}).u.v0.a0;", c_text(name))
        } else {
            format!("w_{name}.v = {reading};")
        };
        format!("dy_world();\n{start}\nw_{name}.rate = {};\nw_{name}.on = true;\nr_{name}.t = 0;\nreturn 0;", args[1])
    }

    fn func(&mut self, f: &FnInst) {
        self.vars = f.vars.clone();
        self.ret = f.ret.clone();
        self.n = 0;
        self.cells.clear();
        self.known.clear();
        let mut lent = HashSet::new();
        visit(&f.body, &mut |e| {
            if let E::Call(_, args) = &e.kind {
                lent.extend(args.iter().filter(|a| a.0 == Mode::Mut).filter_map(|a| if let E::Var(v) = a.1.kind { Some(v) } else { None }));
            }
            true
        });
        self.lent = lent;
        self.push(Kind::Plain);
        for (v, m) in &f.params {
            if *m == Mode::Mut && matches!(f.vars[*v].ty, Ty::List(_) | Ty::Str) {
                // a list that can change is kept in a variable of its own, so
                // that writing an item can't look like writing its length
                let (t, n) = (self.cty(&f.vars[*v].ty), format!("v{v}_{}", f.vars[*v].name));
                ln!(self, "{t} {n}_ = *{n};");
                self.at_end(format!("*{n} = {n}_;"));
                self.vars[*v].ptr = false;
                self.vars[*v].name += "_";
            }
            self.own_var(*v);
        }
        if f.ret == Ty::Unit {
            self.block(&f.body, None);
            self.pop();
            ln!(self, "return 0;");
        } else {
            let t = self.cty(&f.ret);
            ln!(self, "{t} r_;");
            self.block(&f.body, Some("r_"));
            self.pop();
            ln!(self, "return r_;");
        }
    }

    fn var(&self, v: usize) -> String {
        let n = format!("v{v}_{}", self.vars[v].name);
        if self.vars[v].ptr { format!("(*{n})") } else { n }
    }

    /// Runs a line whenever the current scope is left.
    fn at_end(&mut self, code: String) {
        self.scopes.last_mut().unwrap().drops.push(Drop { c: String::new(), ty: Ty::Unit, flag: None, code: Some(code) });
    }

    /// Starts freeing a variable at the end of its scope.
    fn own_var(&mut self, v: usize) {
        let var = self.vars[v].clone();
        if var.owned && self.drops(&var.ty) {
            let c = self.var(v);
            let flag = var.moved.then(|| format!("live{v}"));
            if let Some(f) = &flag {
                ln!(self, "bool {f} = true;");
            }
            self.scopes.last_mut().unwrap().drops.push(Drop { c, ty: var.ty, flag, code: None });
        }
    }

    fn push(&mut self, kind: Kind) {
        self.scopes.push(Scope { kind, drops: vec![] });
    }

    fn pop(&mut self) {
        let s = self.scopes.pop().unwrap();
        self.emit_drops(&s.drops);
    }

    fn emit_drops(&mut self, d: &[Drop]) {
        for d in d.iter().rev() {
            if let Some(c) = &d.code {
                ln!(self, "{c}");
                continue;
            }
            let c = self.drop_call(&d.ty, &d.c);
            match &d.flag {
                Some(f) => ln!(self, "if ({f}) {c}"),
                None => ln!(self, "{c}"),
            }
        }
    }

    /// Frees everything from the innermost scope out to `to`.
    fn unwind(&mut self, to: usize) {
        for i in (to..self.scopes.len()).rev() {
            let d = self.scopes[i].drops.clone();
            self.emit_drops(&d);
        }
    }

    fn name(&mut self) -> String {
        self.n += 1;
        format!("t{}", self.n)
    }

    fn hold(&mut self, c: &str, ty: &Ty) {
        if self.drops(ty) {
            self.scopes.last_mut().unwrap().drops.push(Drop { c: c.into(), ty: ty.clone(), flag: None, code: None });
        }
    }

    /// The value now belongs to someone else.
    fn release(&mut self, c: &str) {
        for s in self.scopes.iter_mut().rev() {
            if let Some(i) = s.drops.iter().rposition(|d| d.c == c && d.flag.is_none()) {
                s.drops.remove(i);
                return;
            }
        }
    }

    fn temp(&mut self, ty: &Ty, init: &str) -> String {
        let (n, t) = (self.name(), self.cty(ty));
        ln!(self, "{t} {n} = {init};");
        self.hold(&n, ty);
        n
    }

    fn blank(&mut self, ty: &Ty) -> String {
        let (n, t) = (self.name(), self.cty(ty));
        ln!(self, "{t} {n};");
        n
    }

    fn own(&mut self, e: &TE) -> String {
        let c = self.val(e);
        if self.drops(&e.ty) {
            self.release(&c);
        }
        c
    }

    /// A key that was made for this line goes into the map as it is. One that
    /// stands somewhere is copied by the map if it is new.
    fn own_key(&mut self, k: &TE, c: &str) -> bool {
        let own = self.drops(&k.ty) && !is_place(k);
        if own {
            self.release(c);
        }
        own
    }

    fn loc(&self, s: Span) -> String {
        c_text(&self.src.loc(s))
    }

    fn block(&mut self, b: &HB, dest: Option<&str>) {
        self.push(Kind::Plain);
        let look = match &self.deep {
            Some((body, k, _)) if std::ptr::eq(*body, b) => Some(*k),
            _ => None,
        };
        for (k, s) in b.stmts.iter().enumerate() {
            if look == Some(k) {
                let line = self.deep.take().unwrap().2;
                ln!(self, "{line}");
            }
            self.stmt(s);
        }
        if let Some(t) = &b.tail {
            if look == Some(b.stmts.len()) {
                let line = self.deep.take().unwrap().2;
                ln!(self, "{line}");
            }
            match dest {
                Some(d) if t.ty != Ty::Never => {
                    let c = self.own(t);
                    ln!(self, "{d} = {c};");
                }
                _ => {
                    self.val(t);
                }
            }
        }
        self.pop();
    }

    /// Leaves the block if a time limit around it has passed.
    /// Steps in a block, or `None` if there is no telling.
    fn work(&mut self, b: &HB) -> Option<u64> {
        let mut n = 0u64;
        for s in &b.stmts {
            n = n.saturating_add(match s {
                HS::Let(v, e) => {
                    if let (false, Some(l)) = (self.vars[*v].mutable, self.limits(e)) {
                        self.known.entry(*v).or_insert(l);
                    }
                    self.steps(e)?
                }
                HS::Assign(p, _, e) => self.steps(p)?.saturating_add(self.steps(e)?),
                HS::Assert(e) | HS::Expr(e) => self.steps(e)?,
                HS::ForRange(v, a, b, closed, body) => {
                    let n = self.rounds(*v, a, b, *closed)?;
                    self.work(body)?.saturating_mul(n)
                }
                HS::ForItems(_, e, body, false) => {
                    let Ty::Array(_, n) = e.ty else { return None };
                    self.work(body)?.saturating_mul(n as u64)
                }
                _ => return None,
            });
        }
        if let Some(e) = &b.tail {
            n = n.saturating_add(self.steps(e)?);
        }
        Some(n.max(1))
    }

    fn rounds(&mut self, v: usize, a: &TE, b: &TE, closed: bool) -> Option<u64> {
        let ((l, _), (_, h)) = (self.limits(a)?, self.limits(b)?);
        let h = if closed { h } else { h - 1 };
        self.known.entry(v).or_insert((l, h.max(l)));
        Some((h - l + 1).clamp(0, 1 << 60) as u64)
    }

    fn steps(&mut self, e: &TE) -> Option<u64> {
        let all = |g: &mut Self, v: &mut dyn Iterator<Item = &TE>| -> Option<u64> {
            let mut n = 1u64;
            for x in v {
                n = n.saturating_add(g.steps(x)?);
            }
            Some(n)
        };
        match &e.kind {
            E::Unit | E::Int(_) | E::Float(_) | E::Bool(_) | E::Str(_) | E::Var(_) | E::Move(_) | E::Break | E::Continue => Some(1),
            E::Field(a, _) | E::Neg(a) | E::Not(a) | E::Cast(a) | E::Retag(a) | E::Return(a) | E::Try(a) => all(self, &mut [&**a].into_iter()),
            E::Copy(a) if matches!(a.ty, Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_) | Ty::Bool | Ty::Range(_)) => self.steps(a),
            E::Index(a, b) if !matches!(a.ty, Ty::Map(..)) => all(self, &mut [&**a, &**b].into_iter()),
            E::Bin(_, a, b) if !matches!(a.ty, Ty::Str | Ty::List(_) | Ty::Map(..)) && e.ty != Ty::Str => all(self, &mut [&**a, &**b].into_iter()),
            E::Prim(p, v) if matches!(*p, "len" | "sqrt" | "abs" | "byte" | "clamp" | "in_range" | "min" | "max" | "push" | "pop" | "swap") => all(self, &mut v.iter()),
            E::New(v) => all(self, &mut v.iter().map(|x| &x.1)),
            E::Variant(_, v) => all(self, &mut v.iter()),
            E::Call(f, v) => Some(self.costs[*f]?.saturating_add(all(self, &mut v.iter().map(|x| &x.1))?)),
            E::If(c, a, b) => Some(self.steps(c)?.saturating_add(self.work(a)?).saturating_add(self.work(b)?)),
            E::Match(x, _, v) => {
                let mut n = self.steps(x)?;
                for (_, b) in v {
                    n = n.saturating_add(self.work(b)?);
                }
                Some(n)
            }
            E::Block(b) => self.work(b),
            E::Else(x, b) => Some(self.steps(x)?.saturating_add(self.work(b)?)),
            _ => None,
        }
    }

    /// Starts a loop from `lo` up to `hi`. In a program with motors a short one
    /// is left alone, and a long one with little in it looks at the rules now
    /// and then. That leaves the C compiler free to work on many rounds at once.
    fn open_loop(&mut self, head: (&str, &str, &str, &str), rounds: Option<u64>, body: &HB) -> Option<String> {
        const FEW: u64 = 20000; // some microseconds
        let (t, n, lo, hi) = head;
        let cost = if self.motors { self.work(body) } else { None };
        let look = self.motors && !matches!((cost, rounds), (Some(c), Some(r)) if c.saturating_mul(r) <= FEW);
        let step = cost.map_or(0, |c| FEW / c);
        self.looks.insert(body as *const HB as usize, if !look { 0 } else if step < 8 { 1 } else { step });
        if !look || step < 8 {
            ln!(self, "for ({t} {n} = {lo}; {n} < {hi}; {n}++) {{");
            if look {
                ln!(self, "DY_LOOK();");
            }
            return None;
        }
        let end = self.name();
        ln!(self, "for ({t} {n} = {lo}; {n} < {hi};) {{\nDY_LOOK();");
        ln!(self, "{t} {end} = (uint64_t){hi} - (uint64_t){n} > {step} ? ({t})({n} + {step}) : {hi};");
        ln!(self, "for (; {n} < {end}; {n}++) {{");
        Some(format!("}}\nif ({n} < {end}) break;"))
    }

    /// The places in the body of a loop over `v` where a list is asked for item
    /// `v`, `v + k` or `v - k`, with a `k` that the loop doesn't change, while
    /// nothing in the body can change how long that list is. Each comes with
    /// its list, and is known by the span of its index.
    fn sure_of(&self, v: usize, body: &HB) -> Vec<(TE, TE)> {
        const QUIET: &[&str] = &["len", "sqrt", "abs", "min", "max", "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "exp", "ln", "floor", "ceil", "round", "clamp", "in_range", "byte"];
        let mut plain = true;
        // variables that the body makes, gives away or assigns to
        let mut set: HashSet<usize> = HashSet::new();
        // how often a variable is named, and how often as the list of an index or of `.len`
        let mut named: HashMap<usize, (usize, usize)> = HashMap::new();
        let mut found: Vec<(Span, TE, TE)> = vec![];
        walk(body, &mut |n| {
            match n {
                crate::hir::Node::Stmt(HS::While(..) | HS::ForRange(..) | HS::ForItems(..) | HS::ForPairs(..) | HS::Every(..)) => plain = false,
                crate::hir::Node::Stmt(HS::Let(u, _)) => {
                    set.insert(*u);
                }
                // `xs[i] = x` leaves the length of `xs` alone, and `xs = ys` names it outside an index
                crate::hir::Node::Stmt(HS::Assign(TE { kind: E::Var(u), .. }, _, _)) => {
                    set.insert(*u);
                }
                crate::hir::Node::Stmt(_) => {}
                crate::hir::Node::Expr(e) => match &e.kind {
                    // what a function does is not looked at here: it may wait, and in a
                    // `together` another loop then has its turn with the same lists
                    E::Call(..) | E::CallValue(..) | E::Within(..) | E::Arena(..) => plain = false,
                    E::Prim(p, _) if !QUIET.contains(p) => plain = false,
                    E::Move(u) => {
                        set.insert(*u);
                    }
                    E::Var(u) => named.entry(*u).or_default().0 += 1,
                    E::Index(l, i) => {
                        if let E::Var(u) = l.kind {
                            named.entry(u).or_default().1 += 1;
                            found.push((e.span, (**l).clone(), (**i).clone()));
                        }
                    }
                    E::Prim("len", a) => {
                        if let E::Var(u) = a[0].kind {
                            named.entry(u).or_default().1 += 1;
                        }
                    }
                    _ => {}
                },
            }
            true
        });
        if !plain || set.contains(&v) {
            return vec![];
        }
        let fixed = |u: usize| !set.contains(&u);
        let mut out = vec![];
        for (place, l, mut i) in found {
            let E::Var(u) = l.kind else { continue };
            if !matches!(l.ty, Ty::List(_)) || self.in_columns(&l.ty) || self.cells.contains_key(&u) || set.contains(&u) {
                continue;
            }
            if named[&u].0 != named[&u].1 || !steps_with(&i, v, &fixed) {
                continue;
            }
            // the place is known by where its index stands
            i.span = place;
            out.push((l, i));
        }
        out
    }

    fn checkpoint(&mut self) {
        for i in 0..self.scopes.len() {
            if let Kind::Within { end, label } = self.scopes[i].kind.clone() {
                ln!(self, "if (dy_now() >= {end}) {{");
                self.unwind(i);
                ln!(self, "goto {label};\n}}");
            }
        }
    }

    fn sleep(&mut self, d: &str) {
        let mut d = d.to_string();
        let ends: Vec<String> = self.scopes.iter().filter_map(|s| if let Kind::Within { end, .. } = &s.kind { Some(end.clone()) } else { None }).collect();
        for e in &ends {
            d = format!("dy_min_f64({d}, {e} - dy_now())");
        }
        ln!(self, "dy_sleep({d});");
        self.checkpoint();
    }

    fn stmt(&mut self, s: &HS) {
        let mark = self.scopes.last().unwrap().drops.len();
        match s {
            HS::Let(v, e) => {
                let mut t = self.cty(&self.vars[*v].ty.clone());
                if self.vars[*v].ty == Ty::Bool && !self.lent.contains(v) {
                    // C compilers do better with a flag that fills a register
                    t = "int".into();
                }
                let c = self.own(e);
                let n = self.var(*v);
                if e.ty == Ty::Never {
                    ln!(self, "{t} {n};");
                } else {
                    ln!(self, "{t} {n} = {c};");
                }
                if !self.vars[*v].mutable {
                    if let Some(l) = self.limits(e) {
                        self.known.insert(*v, l);
                    }
                }
                self.end_stmt(mark);
                self.own_var(*v);
                return;
            }
            HS::Assign(p, op, e) => self.assign(p, *op, e),
            HS::While(c, b) => {
                ln!(self, "for (;;) {{");
                self.push(Kind::Loop);
                if self.motors {
                    ln!(self, "DY_LOOK();");
                }
                self.checkpoint();
                if !matches!(c.kind, E::Bool(true)) {
                    let mut v = self.val(c);
                    if !self.scopes.last().unwrap().drops.is_empty() {
                        v = self.temp(&Ty::Bool, &v);
                        self.end_stmt(0);
                    }
                    ln!(self, "if (!{v}) break;");
                }
                self.block(b, None);
                self.pop();
                ln!(self, "}}");
            }
            HS::ForRange(v, a, b, closed, body) => {
                let t = self.cty(&a.ty);
                let c = self.vals(&[a, b]);
                let lo = self.temp(&a.ty, &c[0]);
                let hi = self.temp(&b.ty, &c[1]);
                let n = self.var(*v);
                if let (Some((l, _)), Some((_, h))) = (self.limits(a), self.limits(b)) {
                    self.known.insert(*v, (l, if *closed { h } else { h - 1 }));
                }
                if *closed {
                    let Ty::Int(k) = a.ty else { unreachable!() };
                    let l = self.loc(b.span);
                    ln!(self, "if ({hi} == {}) dy_panic({l}, \"a loop can't end at the largest number of its type\");", int(k.max(), k));
                }
                let hi = if *closed { self.temp(&b.ty, &format!("{hi} + 1")) } else { hi };
                let rounds = self.rounds(*v, a, b, *closed);
                // A C compiler that can't move the look at an index out of a loop
                // leaves the loop slow. So the loop is written twice: if the first
                // and the last round are inside their lists, the rounds between are
                // too, and it runs without looking. Otherwise it runs as written,
                // and stops in the round where it has to.
                let sites = if self.release && a.ty == Ty::Int(INT) { self.sure_of(*v, body) } else { vec![] };
                let mut ways = vec![false];
                if !sites.is_empty() {
                    let ok = self.name();
                    ln!(self, "bool {ok} = {lo} < {hi};\nif ({ok}) {{\n{t} {n} = {lo};");
                    for (list, at) in &sites {
                        let c = self.val(list);
                        let i = self.val(at);
                        let first = self.temp(&at.ty, &i);
                        ln!(self, "{ok} = {ok} && (uint64_t){first} < (uint64_t){c}.len && (uint64_t){hi} - 1 - (uint64_t){lo} < (uint64_t){c}.len - (uint64_t){first};");
                    }
                    ln!(self, "}}\nif ({ok}) {{");
                    ways = vec![true, false];
                }
                for fast in ways {
                    let keys: Vec<(u32, u32, u32)> = if fast { sites.iter().map(|(_, at)| at.span).map(|s| (s.file, s.lo, s.hi)).collect() } else { vec![] };
                    let new: Vec<(u32, u32, u32)> = keys.into_iter().filter(|k| self.sure.insert(*k)).collect();
                    let rest = self.open_loop((&t, &n, &lo, &hi), rounds, body);
                    self.push(Kind::Loop);
                    self.checkpoint();
                    self.block(body, None);
                    self.pop();
                    if let Some(r) = rest {
                        ln!(self, "{r}");
                    }
                    ln!(self, "}}");
                    for k in new {
                        self.sure.remove(&k);
                    }
                    if fast {
                        ln!(self, "}} else {{");
                    } else if !sites.is_empty() {
                        ln!(self, "}}");
                    }
                }
            }
            HS::ForItems(v, e, body, parallel) => {
                let x = match &e.ty {
                    Ty::List(x) | Ty::Array(x, _) => (**x).clone(),
                    _ => unreachable!(),
                };
                let c = self.val(e);
                let columns = self.in_columns(&e.ty);
                let t = if columns { "char".to_string() } else { self.cty(&x) };
                let var = self.vars[*v].clone();
                let (p, i) = (self.name(), self.name());
                let len = match &e.ty {
                    Ty::Array(_, n) => {
                        ln!(self, "{t} *{p} = ({t} *){c}.a;");
                        n.to_string()
                    }
                    _ => {
                        ln!(self, "{t} *{p} = {c}.p;");
                        let c = format!("{c}.len");
                        self.temp(&Ty::Int(INT), &c)
                    }
                };
                if columns {
                    let cap = self.temp(&Ty::Int(INT), &format!("{c}.cap"));
                    self.cells.insert(*v, Cell { list: e.ty.clone(), p: p.clone(), cap, i: i.clone() });
                }
                if *parallel {
                    self.parallel(*v, body, &p, &t, &i, &len);
                    self.end_stmt(mark);
                    return;
                }
                let rounds = if let Ty::Array(_, n) = &e.ty { Some(*n as u64) } else { None };
                let rest = self.open_loop(("int64_t", &i, "0", &len), rounds, body);
                self.push(Kind::Loop);
                self.checkpoint();
                if columns {
                } else if var.ptr {
                    ln!(self, "{t} *v{v}_{} = &{p}[{i}];", var.name);
                } else {
                    ln!(self, "{t} v{v}_{} = {p}[{i}];", var.name);
                }
                self.block(body, None);
                self.pop();
                if let Some(r) = rest {
                    ln!(self, "{r}");
                }
                ln!(self, "}}");
            }
            HS::ForPairs(kv, vv, e, body) => {
                let c = self.val(e);
                let n = self.cty(&e.ty);
                let (p, i) = (self.name(), self.name());
                ln!(self, "{n}_e *{p} = ({n}_e *){c}.m.p;");
                let len = self.temp(&Ty::Int(INT), &format!("{c}.m.used"));
                let rest = self.open_loop(("int64_t", &i, "0", &len), None, body);
                self.push(Kind::Loop);
                // a pair that was taken out is still in the row
                ln!(self, "if (!{p}[{i}].h) continue;");
                self.checkpoint();
                for (v, f) in [(*kv, "k"), (*vv, "v")] {
                    let var = self.vars[v].clone();
                    let t = self.cty(&var.ty);
                    if var.ptr {
                        ln!(self, "{t} *v{v}_{} = &{p}[{i}].{f};", var.name);
                    } else {
                        ln!(self, "{t} v{v}_{} = {p}[{i}].{f};", var.name);
                    }
                }
                self.block(body, None);
                self.pop();
                if let Some(r) = rest {
                    ln!(self, "{r}");
                }
                ln!(self, "}}");
            }
            HS::Every(p, b) => {
                let c = self.val(p);
                let per = self.temp(&Ty::F64, &c);
                let l = self.loc(p.span);
                ln!(self, "if (!({per} > 0)) dy_panic({l}, \"the period has to be longer than zero\");");
                let next = self.temp(&Ty::F64, "dy_now()");
                let first = self.name();
                ln!(self, "for (bool {first} = true;; {first} = false) {{");
                self.push(Kind::Loop);
                ln!(self, "if (!{first}) {{");
                ln!(self, "double now = dy_now();\n{next} += {per};\nif ({next} < now) {next} = now;");
                self.sleep(&format!("{next} - now"));
                ln!(self, "}}");
                if self.motors {
                    ln!(self, "DY_LOOK();");
                }
                self.checkpoint();
                self.block(b, None);
                self.pop();
                ln!(self, "}}");
            }
            HS::Assert(c) => {
                let l = self.loc(c.span);
                let text = &self.src.files[c.span.file as usize].1[c.span.lo as usize..c.span.hi as usize];
                let text = c_text(text);
                match &c.kind {
                    E::Bin(op, a, b) if !matches!(*op, "&&" | "||") => {
                        let v = self.vals(&[a, b]);
                        let (x, y) = (self.steady(a, &v[0]), self.steady(b, &v[1]));
                        let ok = self.compare(op, &a.ty, &x, &y);
                        let (s, t) = (self.show(&a.ty, "&l_", &x, true), self.show(&b.ty, "&r_", &y, true));
                        ln!(self, "if (!{ok}) {{ dy_str l_ = {{0}}, r_ = {{0}}; {s} {t} dy_assert_fail({l}, {text}, &l_, &r_); }}");
                    }
                    _ => {
                        let v = self.val(c);
                        ln!(self, "if (!{v}) dy_assert_fail({l}, {text}, 0, 0);");
                    }
                }
            }
            HS::Expr(e) => {
                self.val(e);
            }
        }
        self.end_stmt(mark);
    }

    /// Turns the body of a loop into a function that does a piece of it.
    fn parallel(&mut self, v: usize, body: &HB, p: &str, t: &str, i: &str, len: &str) {
        let k = self.loops;
        self.loops += 1;
        let mut used = std::collections::BTreeSet::new();
        visit(body, &mut |e| {
            if let E::Var(x) = e.kind {
                if x < v {
                    used.insert(x);
                }
            }
            true
        });
        // type, name inside, value outside
        let mut take: Vec<(String, String, String)> = vec![(format!("{t} *"), p.into(), p.into())];
        if let Some(c) = self.cells.get(&v) {
            take.push(("int64_t ".into(), c.cap.clone(), c.cap.clone()));
        }
        let mut back = vec![];
        for x in used {
            if let Some(c) = self.cells.get(&x).cloned() {
                for (t, n) in [("char *", c.p), ("int64_t ", c.cap), ("int64_t ", c.i)] {
                    if !take.iter().any(|t| t.1 == n) {
                        take.push((t.into(), n.clone(), n));
                    }
                }
                continue;
            }
            let var = self.vars[x].clone();
            let (c, n) = (self.cty(&var.ty), format!("v{x}_{}", var.name));
            if var.ptr {
                take.push((format!("{c} *"), n.clone(), n));
            } else if self.ck.by_value(&var.ty) {
                take.push((format!("{c} "), n.clone(), n));
            } else {
                take.push((format!("{c} *"), n.clone(), format!("&{n}")));
                self.vars[x].ptr = true;
                back.push(x);
            }
        }
        let out = std::mem::take(&mut self.out);
        let scopes = std::mem::take(&mut self.scopes);
        for (n, (t, name, _)) in take.iter().enumerate() {
            ln!(self, "{t}{name} = c_->x{n};");
        }
        let rest = self.open_loop(("int64_t", i, "lo_", "hi_"), None, body);
        self.push(Kind::Loop);
        if !self.cells.contains_key(&v) {
            ln!(self, "{t} *v{v}_{} = &{p}[{i}];", self.vars[v].name);
        }
        self.block(body, None);
        self.pop();
        if let Some(r) = rest {
            ln!(self, "{r}");
        }
        ln!(self, "}}");
        self.scopes = scopes;
        let code = std::mem::replace(&mut self.out, out);
        for x in back {
            self.vars[x].ptr = false;
        }
        let fields: Vec<String> = take.iter().enumerate().map(|(n, t)| format!("{}x{n};", t.0)).collect();
        write!(
            self.extra,
            "typedef struct {{ {} }} par{k}_c;\nstatic void par{k}(void *a_, int64_t lo_, int64_t hi_) {{\npar{k}_c *c_ = a_;\n{code}}}\n\n",
            fields.join(" ")
        )
        .unwrap();
        let init: Vec<String> = take.iter().map(|t| format!("({}){}", t.0, t.2)).collect();
        let init = init.iter().zip(&take).map(|(i, t)| if t.0.starts_with(|c: char| c == 'L') || t.0.starts_with("dy_str") { t.2.clone() } else { i.clone() }).collect::<Vec<_>>();
        ln!(self, "par{k}_c c{k}_ = {{{}}};\ndy_parallel(par{k}, &c{k}_, {len});", init.join(", "));
    }

    fn end_stmt(&mut self, mark: usize) {
        let d = self.scopes.last_mut().unwrap().drops.split_off(mark);
        self.emit_drops(&d);
    }

    /// Gives a value a name, so that it can be used twice.
    fn steady(&mut self, e: &TE, c: &str) -> String {
        if self.ck.is_scalar(&e.ty) {
            return self.temp(&e.ty, c);
        }
        if e.ty == Ty::Str {
            let n = self.name();
            ln!(self, "dy_str {n} = {c};");
            return n;
        }
        c.into()
    }

    fn assign(&mut self, p: &TE, op: Option<&'static str>, e: &TE) {
        let Some(op) = op else {
            let v = self.own(e);
            if let Some(c) = self.cell(p) {
                let c = self.fixed(c);
                if self.drops(&p.ty) {
                    let old = self.gather(&c, None);
                    let d = self.drop_call(&p.ty, &old);
                    ln!(self, "{d}");
                }
                self.scatter(&c, &v, None);
                return;
            }
            if let E::Var(i) = p.kind {
                let c = self.var(i);
                if self.drops(&p.ty) {
                    let var = &self.vars[i];
                    let flag = (var.owned && var.moved).then(|| format!("live{i}"));
                    let d = self.drop_call(&p.ty, &c);
                    match &flag {
                        Some(f) => ln!(self, "if ({f}) {d}\n{f} = true;"),
                        None => ln!(self, "{d}"),
                    }
                }
                ln!(self, "{c} = {v};");
                return;
            }
            let c = self.val(p);
            if self.drops(&p.ty) {
                let (t, q) = (self.cty(&p.ty), self.name());
                ln!(self, "{t} *{q} = &{c};");
                let d = self.drop_call(&p.ty, &format!("(*{q})"));
                ln!(self, "{d}\n*{q} = {v};");
            } else {
                ln!(self, "{c} = {v};");
            }
            return;
        };
        let v = self.val(e);
        // The value comes first, as in a plain `=`: where it and the place can both
        // stop the program, it is the value that does.
        let plain = matches!(p.kind, E::Var(_)) || (pure(p) && matches!(e.kind, E::Var(_)));
        // one that can't stop the program stays in the statement, where the C
        // compiler may join its `*` to the `+` of the assignment
        let v = if plain || constant(e) || self.calm(e) { v } else { self.steady(e, &v) };
        let c = self.val(p);
        if p.ty == Ty::Str {
            let q = self.name();
            ln!(self, "dy_str {q} = {v};\ndy_str_put(&{c}, {q}.p, {q}.len);");
            return;
        }
        if let E::Var(_) = p.kind {
            let r = self.math(op, &p.ty, &c, &v, p.span);
            ln!(self, "{c} = {r};");
            return;
        }
        let (t, q) = (self.cty(&p.ty), self.name());
        ln!(self, "{t} *{q} = &{c};");
        let r = self.math(op, &p.ty, &format!("*{q}"), &v, p.span);
        ln!(self, "*{q} = {r};");
    }

    // ---- expressions ----

    /// The place `c` that `b` gives, held by its address when the index `i` that
    /// follows could otherwise be worked out before it.
    fn first(&mut self, b: &TE, i: &TE, c: String) -> String {
        if self.stays(b, &[i]) {
            return c;
        }
        let (n, t) = (self.name(), self.cty(&b.ty));
        ln!(self, "{t} *{n} = ({t} *)&{c};");
        format!("(*{n})")
    }

    /// Working this out can't stop the program and changes nothing.
    fn calm(&self, e: &TE) -> bool {
        let float = |t: &Ty| matches!(t, Ty::F64 | Ty::F32 | Ty::Qty(_));
        match &e.kind {
            E::Unit | E::Int(_) | E::Float(_) | E::Bool(_) | E::Str(_) | E::Var(_) => true,
            E::Field(a, _) | E::Not(a) | E::Retag(a) => self.calm(a),
            E::Neg(a) => float(&a.ty) && self.calm(a),
            E::Bin("==" | "!=" | "<" | ">" | "<=" | ">=", a, b) => matches!(a.ty, Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_) | Ty::Bool) && self.calm(a) && self.calm(b),
            E::Bin("+" | "-" | "*" | "/", a, b) => float(&e.ty) && float(&a.ty) && float(&b.ty) && self.calm(a) && self.calm(b),
            _ => false,
        }
    }

    /// Can `e` stay where it is written, in one C expression with `rest` after
    /// it? C doesn't say which of them it works out first. So nothing after `e`
    /// may change what it gives, and only one side may be able to stop the
    /// program: of two that can, the left one has to be the one that does.
    fn stays(&self, e: &TE, rest: &[&TE]) -> bool {
        rest.iter().all(|x| pure(x)) && (self.calm(e) || rest.iter().all(|x| self.calm(x)))
    }

    /// Evaluates values from left to right. C doesn't promise that order, so
    /// a value is stored first if a later one could change it, or come before it.
    fn vals(&mut self, es: &[&TE]) -> Vec<String> {
        let mut out = vec![];
        for (i, e) in es.iter().enumerate() {
            let c = self.val(e);
            let quiet = self.stays(e, &es[i + 1..]);
            if quiet || constant(e) || self.drops(&e.ty) {
                out.push(c);
            } else {
                out.push(self.temp(&e.ty, &c));
            }
        }
        out
    }

    fn suffix(&self, t: &Ty) -> String {
        match t {
            Ty::Int(k) => format!("{}{}", if k.signed { "i" } else { "u" }, k.bits),
            Ty::F32 => "f32".into(),
            Ty::Range(n) => self.suffix(&self.ck.ranges[&**n].base),
            _ => "f64".into(),
        }
    }

    fn math(&mut self, op: &str, t: &Ty, a: &str, b: &str, span: Span) -> String {
        if t.is_float() {
            return match op {
                "%" if *t == Ty::F32 => format!("fmodf({a}, {b})"),
                "%" => format!("fmod({a}, {b})"),
                _ => format!("({a} {op} {b})"),
            };
        }
        if self.release && matches!(op, "+" | "-" | "*") {
            return format!("(({})({a} {op} {b}))", self.cty(t));
        }
        let f = match op {
            "+" => "add",
            "-" => "sub",
            "*" => "mul",
            "/" => "div",
            "%" => "rem",
            "<<" => "shl",
            ">>" => "shr",
            _ => {
                let c = self.cty(t);
                return format!("(({c})({a} {op} {b}))");
            }
        };
        format!("dy_{f}_{}({a}, {b}, {})", self.suffix(t), self.loc(span))
    }

    fn compare(&mut self, op: &str, t: &Ty, a: &str, b: &str) -> String {
        match op {
            "==" => self.eq_call(t, a, b),
            "!=" => format!("(!{})", self.eq_call(t, a, b)),
            _ if *t == Ty::Str => format!("(dy_str_cmp({a}, {b}) {op} 0)"),
            _ => format!("({a} {op} {b})"),
        }
    }

    fn bound(&self, c: Const, t: &Ty) -> String {
        match (c, t) {
            (Const::I(n), Ty::Int(k)) => int(n, *k),
            (Const::F(f), t) => float(f, *t == Ty::F32),
            _ => unreachable!(),
        }
    }

    /// Writes the code for a value and returns a C expression for it. A value
    /// that isn't a number, text or list is always returned as a variable.
    fn val(&mut self, e: &TE) -> String {
        match &e.kind {
            E::Unit => "0".into(),
            E::Int(n) => match &e.ty {
                Ty::Int(k) => int(*n, *k),
                _ => n.to_string(),
            },
            E::Float(f) => float(*f, e.ty == Ty::F32),
            E::Bool(b) => b.to_string(),
            E::Str(s) => format!("DY_LIT({}, {})", c_text(s), s.len()),
            E::Interp(parts) => {
                let t = self.temp(&Ty::Str, "{0}");
                for p in parts {
                    match p {
                        HPart::Text(s) => ln!(self, "dy_str_put(&{t}, {}, {});", c_text(s), s.len()),
                        HPart::Value(v) => {
                            let c = self.val(v);
                            let c = if self.ck.is_scalar(&v.ty) || v.ty == Ty::Str { self.steady(v, &c) } else { c };
                            let s = self.show(&v.ty, &format!("&{t}"), &c, false);
                            ln!(self, "{s}");
                        }
                    }
                }
                t
            }
            E::Var(v) => match self.cells.get(v).cloned() {
                Some(c) => self.gather(&c, None),
                None => self.var(*v),
            },
            E::Field(b, n) => {
                if let Some(c) = self.cell(b) {
                    return self.cell_field(&c, n);
                }
                let c = self.val(b);
                format!("{c}.f_{n}")
            }
            E::Index(b, i) => {
                if let Some(c) = self.cell(e) {
                    let c = self.fixed(c);
                    return self.gather(&c, None);
                }
                if let Ty::Map(..) = &b.ty {
                    let (c, loc) = (self.val(b), self.loc(i.span));
                    let c = self.first(b, i, c);
                    let key = self.val(i);
                    let key = if pure(i) { key } else { self.steady(i, &key) };
                    return format!("(*{}(&{c}, {key}, {loc}))", self.ask("at", &b.ty));
                }
                let c = self.val(b);
                let c = self.first(b, i, c);
                let i2 = self.val(i);
                let loc = self.loc(i.span);
                match &b.ty {
                    Ty::Array(_, n) => match i.kind {
                        E::Int(k) => format!("{c}.a[{k}]"),
                        _ if self.limits(i).map_or(false, |(lo, hi)| lo >= 0 && hi < *n as i128) => format!("{c}.a[{i2}]"),
                        _ => format!("{c}.a[dy_ix({i2}, {n}, {loc})]"),
                    },
                    _ if self.sure.contains(&(e.span.file, e.span.lo, e.span.hi)) => format!("{c}.p[{i2}]"),
                    _ => format!("{c}.p[dy_ix({i2}, {c}.len, {loc})]"),
                }
            }
            E::Move(v) => {
                let c = self.var(*v);
                let t = self.temp(&e.ty, &c);
                ln!(self, "live{v} = false;");
                t
            }
            E::Copy(x) => {
                let c = self.val(x);
                let c = self.copy_call(&x.ty, &c);
                self.temp(&e.ty, &c)
            }
            E::Neg(x) => {
                let c = self.val(x);
                match &e.ty {
                    Ty::Int(k) => format!("dy_sub_{}(0, {c}, {})", self.suffix(&Ty::Int(*k)), self.loc(e.span)),
                    _ => format!("(-{c})"),
                }
            }
            E::Not(x) => {
                let c = self.val(x);
                format!("(!{c})")
            }
            E::Bin(op @ ("&&" | "||"), a, b) => {
                let a = self.val(a);
                if pure(b) {
                    let mark = self.out.len();
                    let b = self.val(b);
                    if self.out.len() == mark {
                        return format!("({a} {op} {b})");
                    }
                    // `b` needs lines of its own, which must only run if it counts
                    let lines = self.out.split_off(mark);
                    let r = self.temp(&Ty::Bool, &a);
                    ln!(self, "if ({}{r}) {{\n{lines}{r} = {b};\n}}", if *op == "&&" { "" } else { "!" });
                    return r;
                }
                let r = self.temp(&Ty::Bool, &a);
                ln!(self, "if ({}{r}) {{", if *op == "&&" { "" } else { "!" });
                self.push(Kind::Plain);
                let b = self.val(b);
                ln!(self, "{r} = {b};");
                self.pop();
                ln!(self, "}}");
                r
            }
            E::Bin(op, a, b) => {
                let v = self.vals(&[a, b]);
                if matches!(*op, "==" | "!=" | "<" | ">" | "<=" | ">=") {
                    return self.compare(op, &a.ty, &v[0], &v[1]);
                }
                if e.ty == Ty::Str {
                    return self.temp(&Ty::Str, &format!("dy_str_join({}, {})", v[0], v[1]));
                }
                if *op == "to" {
                    return format!("dy_to({}, {})", v[0], v[1]);
                }
                if self.fits(op, &e.ty, a, b) {
                    let t = self.cty(&e.ty);
                    return format!("(({t})({} {op} {}))", v[0], v[1]);
                }
                self.math(op, &e.ty, &v[0], &v[1], e.span)
            }
            E::Call(i, args) => self.call(*i, args, e),
            E::Closure(i, held) => {
                if held.is_empty() {
                    return format!("((dy_fn){{(void (*)(void))fv{i}, NULL, NULL}})");
                }
                let vs: Vec<String> = held.iter().map(|h| self.own(h)).collect();
                let env = self.name();
                ln!(self, "struct fe{i} *{env} = (struct fe{i} *)dy_alloc(1, sizeof(struct fe{i}));");
                for (k, v) in vs.iter().enumerate() {
                    ln!(self, "{env}->c{k} = {v};");
                }
                self.temp(&e.ty, &format!("{{(void (*)(void))fv{i}, {env}, &ft{i}}}"))
            }
            E::CallValue(f, args) => {
                // the value is read first: working out what it is called with can't swap it for another
                let c = self.val(f);
                let fv = self.name();
                ln!(self, "dy_fn {fv} = {c};");
                let v = self.lend(args);
                let mut takes = vec!["void *".to_string()];
                for a in args {
                    let t = self.cty(&a.ty);
                    takes.push(if self.ck.by_value(&a.ty) { t } else { format!("const {t} *") });
                }
                let ret = self.cty(&e.ty);
                let given: String = v.iter().map(|a| format!(", {a}")).collect();
                let c = format!("(({ret} (*)({}))({fv}.call))({fv}.env{given})", takes.join(", "));
                if e.ty == Ty::Unit {
                    ln!(self, "{c};");
                    "0".into()
                } else {
                    self.temp(&e.ty, &c)
                }
            }
            E::Prim(p, args) => self.prim(p, args, e),
            E::New(fields) => {
                let es: Vec<&TE> = fields.iter().map(|f| &f.1).collect();
                let v = self.vals(&es);
                let t = self.blank(&e.ty);
                for ((n, x), c) in fields.iter().zip(&v) {
                    self.put(&format!("{t}.f_{n}"), x, c);
                }
                self.hold(&t, &e.ty);
                t
            }
            E::Variant(i, args) => {
                if self.ck.plain_enum(&e.ty) {
                    return format!("((int32_t){i})");
                }
                let es: Vec<&TE> = args.iter().collect();
                let v = self.vals(&es);
                let t = self.blank(&e.ty);
                ln!(self, "{t}.tag = {i};");
                for (j, (x, c)) in args.iter().zip(&v).enumerate() {
                    self.put(&format!("{t}.u.v{i}.a{j}"), x, c);
                }
                self.hold(&t, &e.ty);
                t
            }
            E::List(items) => {
                let es: Vec<&TE> = items.iter().collect();
                let v = self.vals(&es);
                let at = if let Ty::List(_) = &e.ty {
                    if items.is_empty() {
                        return self.temp(&e.ty, "{0}");
                    }
                    let (n, c) = (items.len(), self.item_size(&e.ty));
                    let t = self.temp(&e.ty, &format!("{{dy_alloc({n}, {c}), {n}, {n}}}"));
                    if self.in_columns(&e.ty) {
                        for (i, (x, c)) in items.iter().zip(&v).enumerate() {
                            if self.drops(&x.ty) {
                                self.release(c);
                            }
                            let s = self.set_item(&e.ty, &t, &i.to_string(), c);
                            ln!(self, "{s}");
                        }
                        return t;
                    }
                    (t, "p")
                } else {
                    (self.blank(&e.ty), "a")
                };
                let (t, f) = at;
                for (i, (x, c)) in items.iter().zip(&v).enumerate() {
                    self.put(&format!("{t}.{f}[{i}]"), x, c);
                }
                if f == "a" {
                    self.hold(&t, &e.ty);
                }
                t
            }
            E::Map(pairs) => {
                let t = self.temp(&e.ty, "{{0}}");
                if pairs.is_empty() {
                    return t;
                }
                let (n, put) = (self.cty(&e.ty), self.ask("put", &e.ty));
                ln!(self, "dy_map_room(&{t}.m, sizeof({n}_e), {});", pairs.len());
                for (k, v) in pairs {
                    let key = self.val(k);
                    // a text key has a name already, and can't change while its value is worked out
                    let key = if self.stays(k, &[v]) || self.drops(&k.ty) { key } else { self.steady(k, &key) };
                    let val = self.own(v);
                    let own = self.own_key(k, &key);
                    ln!(self, "{put}(&{t}, {key}, {own}, {val});");
                }
                t
            }
            E::Repeat(x, n) => {
                let v = self.vals(&[x, n]);
                if let Ty::Array(_, k) = &e.ty {
                    let t = self.blank(&e.ty);
                    let x = self.temp(&x.ty, &v[0]);
                    ln!(self, "for (int64_t i = 0; i < {k}; i++) {t}.a[i] = {x};");
                    return t;
                }
                let (n2, l) = (self.temp(&Ty::Int(INT), &v[1]), self.loc(n.span));
                ln!(self, "if ({n2} < 0) dy_panic({l}, \"a list can't have less than zero items\");");
                let ct = self.item_size(&e.ty);
                let x2 = if self.drops(&x.ty) { self.steady(x, &v[0]) } else { self.temp(&x.ty, &v[0]) };
                let c = self.copy_call(&x.ty, &x2);
                if constant(x) && matches!(x.kind, E::Int(0) | E::Bool(false)) || matches!(x.kind, E::Float(f) if f.to_bits() == 0) {
                    // zeroed pages come from the system for free
                    return self.temp(&e.ty, &format!("{{dy_zeroed({n2}, {ct}), {n2}, {n2}}}"));
                }
                let t = self.temp(&e.ty, &format!("{{dy_alloc({n2}, {ct}), {n2}, {n2}}}"));
                let s = self.set_item(&e.ty, &t, "i", &c);
                ln!(self, "for (int64_t i = 0; i < {n2}; i++) {s}");
                t
            }
            E::If(c, a, b) => {
                let c = self.val(c);
                let r = self.result(&e.ty);
                ln!(self, "if ({c}) {{");
                self.block(a, r.as_deref());
                ln!(self, "}} else {{");
                self.block(b, r.as_deref());
                ln!(self, "}}");
                self.done(r, &e.ty)
            }
            E::Block(b) => {
                let r = self.result(&e.ty);
                ln!(self, "{{");
                self.block(b, r.as_deref());
                ln!(self, "}}");
                self.done(r, &e.ty)
            }
            E::Arena(b) => {
                let r = self.result(&e.ty);
                let m = self.name();
                ln!(self, "{{\ndy_mark {m} = dy_arena_in();");
                self.push(Kind::Plain);
                self.at_end(format!("dy_arena_out({m});"));
                self.block(b, r.as_deref());
                self.pop();
                ln!(self, "}}");
                self.done(r, &e.ty)
            }
            E::Match(x, owned, arms) => {
                let s = if *owned {
                    let c = self.own(x);
                    let (n, t) = (self.name(), self.cty(&x.ty));
                    ln!(self, "{t} {n} = {c};");
                    n
                } else if is_place(x) && !self.ck.is_scalar(&x.ty) {
                    let c = self.val(x);
                    let (n, t) = (self.name(), self.cty(&x.ty));
                    ln!(self, "const {t} *{n} = &{c};");
                    format!("(*{n})")
                } else {
                    let c = self.val(x);
                    self.temp(&x.ty, &c)
                };
                let r = self.result(&e.ty);
                for (i, (p, b)) in arms.iter().enumerate() {
                    let cond = if i + 1 == arms.len() { None } else { self.test(p, &s, &x.ty) };
                    match cond {
                        Some(c) => ln!(self, "{}if ({c}) {{", if i > 0 { "} else " } else { "" }),
                        None => ln!(self, "{}", if i > 0 { "} else {" } else { "{" }),
                    }
                    self.push(Kind::Plain);
                    self.bind(p, &s, &x.ty, *owned);
                    self.block(b, r.as_deref());
                    self.pop();
                }
                ln!(self, "}}");
                self.done(r, &e.ty)
            }
            E::Within(d, a, b) => {
                let l = self.loc(d.span);
                let known = written(d);
                let d = self.val(d);
                let d = if known { d } else { self.temp(&Ty::F64, &d) };
                if !known {
                    ln!(self, "if ({d} != {d}) dy_panic({l}, \"the time limit is not a number\");");
                }
                let end = self.temp(&Ty::F64, &format!("dy_now() + {d}"));
                let r = self.result(&e.ty);
                let id = self.name();
                self.push(Kind::Within { end: end.clone(), label: format!("late_{id}") });
                ln!(self, "{{");
                self.block(a, r.as_deref());
                ln!(self, "}}");
                self.pop();
                // the block may have spent its time where nothing looks at the clock, in C
                let free = match &r {
                    Some(r) if self.drops(&e.ty) => self.drop_call(&e.ty, r),
                    _ => String::new(),
                };
                ln!(self, "if (dy_now() >= {end}) {{\n{free}\ngoto late_{id};\n}}");
                ln!(self, "goto done_{id};\nlate_{id}:;\n{{");
                self.block(b, r.as_deref());
                ln!(self, "}}\ndone_{id}:;");
                self.done(r, &e.ty)
            }
            E::Try(x) => {
                let s = self.own(x);
                let back = self.ret.clone();
                let rt = self.cty(&back);
                ln!(self, "if ({s}.tag == 1) {{\n{rt} e_;\ne_.tag = 1;");
                if x.ty.as_result().is_some() {
                    ln!(self, "e_.u.v1.a0 = {s}.u.v1.a0;");
                }
                self.unwind(0);
                ln!(self, "return e_;\n}}");
                self.temp(&e.ty, &format!("{s}.u.v0.a0"))
            }
            E::Else(x, b) => {
                let s = self.own(x);
                let r = self.blank(&e.ty);
                ln!(self, "if ({s}.tag == 0) {{\n{r} = {s}.u.v0.a0;\n}} else {{");
                if let Some((_, et)) = x.ty.as_result() {
                    if self.drops(et) {
                        let c = self.drop_call(et, &format!("{s}.u.v1.a0"));
                        ln!(self, "{c}");
                    }
                }
                self.block(b, if e.ty == Ty::Unit { None } else { Some(&r) });
                ln!(self, "}}");
                self.hold(&r, &e.ty);
                r
            }
            E::Cast(x) => {
                let c = self.val(x);
                let t = self.cty(&e.ty);
                let l = self.loc(e.span);
                match (&x.ty, &e.ty) {
                    (Ty::Int(a), Ty::Int(b)) if b.min() <= a.min() && b.max() >= a.max() => format!("(({t}){c})"),
                    (Ty::Int(a), Ty::Int(b)) if a.signed => format!("(({t})dy_fit_i({c}, {}, {}ULL, {l}))", int(b.min(), INT), b.max()),
                    (Ty::Int(_), Ty::Int(b)) => format!("(({t})dy_fit_u({c}, {}ULL, {l}))", b.max()),
                    (Ty::F64 | Ty::F32, Ty::Int(b)) => format!("(({t})dy_fit_f({c}, {}, {}, {l}))", float(b.min() as f64, false), float(if b.bits == 64 { b.max() as f64 - 1.0 } else { b.max() as f64 }, false)),
                    _ => format!("(({t}){c})"),
                }
            }
            E::Retag(x) => self.val(x),
            E::Return(x) => {
                let c = self.own(x);
                if self.ret == Ty::Unit {
                    self.unwind(0);
                    ln!(self, "return 0;");
                } else {
                    let t = self.cty(&self.ret.clone());
                    let n = self.name();
                    ln!(self, "{t} {n} = {c};");
                    self.unwind(0);
                    ln!(self, "return {n};");
                }
                "0".into()
            }
            E::Break | E::Continue => {
                let i = self.scopes.iter().rposition(|s| s.kind == Kind::Loop).unwrap();
                self.unwind(i);
                ln!(self, "{};", if matches!(e.kind, E::Break) { "break" } else { "continue" });
                "0".into()
            }
        }
    }

    fn put(&mut self, to: &str, x: &TE, c: &str) {
        if self.drops(&x.ty) {
            self.release(c);
        }
        ln!(self, "{to} = {c};");
    }

    fn result(&mut self, t: &Ty) -> Option<String> {
        (!matches!(t, Ty::Unit | Ty::Never)).then(|| self.blank(t))
    }

    fn done(&mut self, r: Option<String>, t: &Ty) -> String {
        match r {
            Some(r) => {
                self.hold(&r, t);
                r
            }
            None => "0".into(),
        }
    }

    fn call(&mut self, i: usize, args: &[(Mode, TE)], e: &TE) -> String {
        let mut v = vec![];
        let mut back = vec![];
        for (k, (m, a)) in args.iter().enumerate() {
            let by_ref = *m == Mode::Mut || (*m == Mode::Borrow && !self.ck.by_value(&a.ty));
            if let (true, Some(c)) = (by_ref, self.cell(a)) {
                // the item has no address: pass a copy, and put it back after the call
                let c = self.fixed(c);
                let only = self.touched.get(&(i, k)).cloned().flatten();
                let t = self.gather(&c, only.as_ref());
                v.push(format!("&{t}"));
                if *m == Mode::Mut {
                    back.push((c, t, only));
                }
                continue;
            }
            let c = self.val(a);
            let rest: Vec<&TE> = args[k + 1..].iter().map(|x| &x.1).collect();
            if by_ref {
                // hold on to the place, later arguments can't move it
                if pure(a) && self.stays(a, &rest) {
                    v.push(format!("&{c}"));
                } else {
                    let (n, t) = (self.name(), self.cty(&a.ty));
                    ln!(self, "{t} *{n} = ({t} *)&{c};");
                    v.push(n);
                }
            } else if constant(a) || self.drops(&a.ty) || self.stays(a, &rest) {
                v.push(c);
            } else {
                v.push(self.temp(&a.ty, &c));
            }
        }
        for ((m, a), c) in args.iter().zip(&v) {
            if *m == Mode::Own && self.drops(&a.ty) {
                self.release(c);
            }
        }
        let c = format!("{}({})", self.fnames[i], v.join(", "));
        let r = if e.ty == Ty::Unit {
            ln!(self, "{c};");
            "0".into()
        } else {
            self.temp(&e.ty, &c)
        };
        for (c, t, only) in back {
            self.scatter(&c, &t, only.as_ref());
        }
        r
    }

    fn prim(&mut self, p: &str, args: &[TE], e: &TE) -> String {
        if let Some(c) = self.io_prim(p, args, e) {
            return c;
        }
        let l = self.loc(e.span);
        match p {
            "print" => {
                let c = self.val(&args[0]);
                if args[0].ty == Ty::Str {
                    ln!(self, "dy_print_str({c});");
                } else {
                    let c = self.steady(&args[0], &c);
                    let b = self.temp(&Ty::Str, "{0}");
                    let s = self.show(&args[0].ty, &format!("&{b}"), &c, false);
                    ln!(self, "{s}\ndy_print_str({b});");
                }
                "0".into()
            }
            // a round that keeps its time: the checker has looked at it, here it is a block
            "steady" => self.val(&args[0]),
            "panic" => {
                let c = self.val(&args[0]);
                ln!(self, "dy_panic_str({l}, {c});");
                "0".into()
            }
            "now" => self.temp(&Ty::F64, "dy_now()"),
            "program_ends" | "program_crashes" => {
                ln!(self, "dy_program_over({});", p == "program_crashes");
                "0".into()
            }
            "recorded" => {
                // from here on the sensors of that run read what they read then
                let E::Int(k) = args[0].kind else { unreachable!() };
                for (name, n) in self.recs.get(k as usize).cloned().unwrap_or_default() {
                    if self.world {
                        ln!(self, "w_{name}.on = false;");
                    }
                    ln!(self, "r_{name}.t = rt_{k}_{name};\nr_{name}.late = ra_{k}_{name};\nr_{name}.ok = ro_{k}_{name};\nr_{name}.v = rv_{k}_{name};\nr_{name}.n = {n};\nr_{name}.next = 0;\nr_{name}.from = dy_virtual_now;");
                }
                // and the settings are what that run was started with
                let given = self.ck.tapes.get(k as usize).map(|t| t.settings.clone()).unwrap_or_default();
                for (name, value) in given {
                    let Some(i) = self.ck.settings.iter().position(|s| s.name == name) else { continue };
                    let c = match crate::settings::read(self.ck, i, &value) {
                        Ok(crate::settings::Read::I(n)) => format!("{n}LL"),
                        Ok(crate::settings::Read::F(x)) => float(x, false),
                        Ok(crate::settings::Read::B(b)) => b.to_string(),
                        Ok(crate::settings::Read::S(s)) => format!("DY_LIT({}, {})", c_text(&s), s.len()),
                        Err(_) => continue,
                    };
                    ln!(self, "dy_setting{i} = {c};");
                }
                "0".into()
            }
            "setting" => {
                let E::Int(k) = args[0].kind else { unreachable!() };
                format!("dy_setting{k}")
            }
            "setting_given" => {
                let E::Int(k) = args[0].kind else { unreachable!() };
                let c = self.val(&args[1]);
                ln!(self, "dy_setting{k} = {c};");
                "0".into()
            }
            "sleep" => {
                let known = written(&args[0]);
                let c = self.val(&args[0]);
                let c = if known { c } else { self.temp(&Ty::F64, &c) };
                if !known {
                    ln!(self, "if ({c} != {c}) dy_panic({l}, \"the time to sleep is not a number\");");
                }
                self.sleep(&c);
                "0".into()
            }
            "push" | "pop" | "clear" | "swap" | "reserve" => {
                let c = self.val(&args[0]);
                let (q, t) = (self.name(), self.cty(&args[0].ty));
                ln!(self, "{t} *{q} = &{c};");
                let Some(x) = (match &args[0].ty {
                    Ty::List(x) | Ty::Array(x, _) => Some((**x).clone()),
                    _ => None,
                }) else {
                    unreachable!()
                };
                let (list, at) = (args[0].ty.clone(), format!("(*{q})"));
                match p {
                    "push" => {
                        let v = self.own(&args[1]);
                        let grow = self.grow(&list, &q, &format!("{q}->cap ? {q}->cap * 2 : 4"));
                        ln!(self, "if ({q}->len == {q}->cap) {{ dy_room g_ = {grow}; {q}->p = g_.p; {q}->cap = g_.cap; }}");
                        let s = self.set_item(&list, &at, &format!("{q}->len"), &v);
                        ln!(self, "{s}\n{q}->len++;");
                        "0".into()
                    }
                    "reserve" => {
                        let n = self.val(&args[1]);
                        let n = self.temp(&Ty::Int(INT), &n);
                        let grow = self.grow(&list, &q, &format!("{q}->len + {n}"));
                        ln!(self, "if ({n} < 0 || {n} > (1LL << 47)) dy_panic({l}, \"can't make room for this many items\");");
                        ln!(self, "if ({q}->cap - {q}->len < {n}) {{ dy_room g_ = {grow}; {q}->p = g_.p; {q}->cap = g_.cap; }}");
                        "0".into()
                    }
                    "pop" => {
                        let r = self.blank(&e.ty);
                        let g = self.item(&list, &at, &format!("{q}->len"));
                        ln!(self, "if ({q}->len) {{ {q}->len--; {r}.tag = 0; {r}.u.v0.a0 = {g}; }} else {r}.tag = 1;");
                        self.hold(&r, &e.ty);
                        r
                    }
                    "clear" => {
                        if self.drops(&x) && self.in_columns(&list) {
                            let (g, d, t) = (self.item(&list, &at, "i"), self.drop_call(&x, "x"), self.cty(&x));
                            ln!(self, "for (int64_t i = 0; i < {q}->len; i++) {{ {t} x = {g}; {d} }}");
                        } else if self.drops(&x) {
                            let d = self.drop_call(&x, &format!("{q}->p[i]"));
                            ln!(self, "for (int64_t i = 0; i < {q}->len; i++) {d}");
                        }
                        ln!(self, "{q}->len = 0;");
                        "0".into()
                    }
                    _ => {
                        let v = self.vals(&[&args[1], &args[2]]);
                        let (n, f) = match &args[0].ty {
                            Ty::Array(_, n) => (n.to_string(), "a"),
                            _ => (format!("{q}->len"), "p"),
                        };
                        let int = Ty::Int(INT);
                        let i = self.temp(&int, &format!("dy_ix({}, {n}, {l})", v[0]));
                        let j = self.temp(&int, &format!("dy_ix({}, {n}, {l})", v[1]));
                        let t = self.cty(&x);
                        if self.in_columns(&list) {
                            let (a, b) = (self.item(&list, &at, &i), self.item(&list, &at, &j));
                            let (c, d) = (self.set_item(&list, &at, &i, "b_"), self.set_item(&list, &at, &j, "a_"));
                            ln!(self, "{{ {t} a_ = {a}, b_ = {b}; {c} {d} }}");
                            return "0".into();
                        }
                        ln!(self, "{{ {t} s_ = {q}->{f}[{i}]; {q}->{f}[{i}] = {q}->{f}[{j}]; {q}->{f}[{j}] = s_; }}");
                        "0".into()
                    }
                }
            }
            "len" => {
                let c = self.val(&args[0]);
                if let Ty::Map(..) = args[0].ty {
                    return format!("{c}.m.len");
                }
                format!("{c}.len")
            }
            // the value first, as in every assignment, then the map and the key
            "map_put" => {
                let v = self.own(&args[2]);
                let c = self.val(&args[0]);
                let (q, t) = (self.name(), self.cty(&args[0].ty));
                ln!(self, "{t} *{q} = ({t} *)&{c};");
                let key = self.val(&args[1]);
                let own = self.own_key(&args[1], &key);
                let put = self.ask("put", &args[0].ty);
                ln!(self, "{put}({q}, {key}, {own}, {v});");
                "0".into()
            }
            // the map before its key, where both could stop the program
            "map_has" => {
                let c = self.val(&args[0]);
                let c = self.first(&args[0], &args[1], c);
                let key = self.val(&args[1]);
                format!("({}(&{c}, {key}) >= 0)", self.ask("find", &args[0].ty))
            }
            // a copy of the value, or nothing
            "map_get" => {
                let Ty::Map(_, x) = &args[0].ty else { unreachable!() };
                let c = self.val(&args[0]);
                let c = self.first(&args[0], &args[1], c);
                let key = self.val(&args[1]);
                let (i, n) = (self.name(), self.cty(&args[0].ty));
                let find = self.ask("find", &args[0].ty);
                ln!(self, "int64_t {i} = {find}(&{c}, {key});");
                let r = self.blank(&e.ty);
                let v = self.copy_call(x, &format!("(({n}_e *){c}.m.p)[{i}].v"));
                ln!(self, "if ({i} >= 0) {{ {r}.tag = 0; {r}.u.v0.a0 = {v}; }} else {r}.tag = 1;");
                self.hold(&r, &e.ty);
                r
            }
            "map_remove" => {
                let c = self.val(&args[0]);
                let (q, t) = (self.name(), self.cty(&args[0].ty));
                ln!(self, "{t} *{q} = ({t} *)&{c};");
                let key = self.val(&args[1]);
                let r = self.blank(&e.ty);
                let take = self.ask("take", &args[0].ty);
                ln!(self, "{r}.tag = {take}({q}, {key}, &{r}.u.v0.a0) ? 0 : 1;");
                self.hold(&r, &e.ty);
                r
            }
            "map_clear" => {
                let c = self.val(&args[0]);
                let (clear, t) = (self.ask("clear", &args[0].ty), self.cty(&args[0].ty));
                ln!(self, "{clear}(({t} *)&{c});");
                "0".into()
            }
            "map_keys" => {
                let c = self.val(&args[0]);
                let keys = self.ask("keys", &args[0].ty);
                self.temp(&e.ty, &format!("{keys}(&{c})"))
            }
            "sum" | "dot" => {
                let es: Vec<&TE> = args.iter().collect();
                let v = self.vals(&es);
                let mut a = vec![];
                for (x, c) in args.iter().zip(&v) {
                    a.push(match &x.ty {
                        Ty::Array(_, n) => format!("{c}.a, {n}"),
                        _ => format!("{c}.p, {c}.len"),
                    });
                }
                format!("dy_{p}_{}({}, {l})", self.suffix(&e.ty), a.join(", "))
            }
            "byte" => {
                let v = self.vals(&[&args[0], &args[1]]);
                format!("((uint8_t){}.p[dy_ix({}, {}.len, {l})])", v[0], v[1], v[0])
            }
            "slice" => {
                let v = self.vals(&[&args[0], &args[1], &args[2]]);
                self.temp(&Ty::Str, &format!("dy_str_slice({}, {}, {}, {l})", v[0], v[1], v[2]))
            }
            "clamp" | "check" | "in_range" => {
                let t = if p == "check" { e.ty.as_option().unwrap().clone() } else { e.ty.clone() };
                let Ty::Range(n) = &t else { unreachable!() };
                let r = self.ck.ranges[&**n].clone();
                let (lo, hi, k) = (self.bound(r.lo, &r.base), self.bound(r.hi, &r.base), self.suffix(&r.base));
                let c = self.val(&args[0]);
                if p == "check" {
                    let c = self.temp(&r.base, &c);
                    let o = self.blank(&e.ty);
                    ln!(self, "{o}.tag = !dy_inside_{k}({c}, {lo}, {hi});\n{o}.u.v0.a0 = {c};");
                    return o;
                }
                format!("dy_{p}_{k}({c}, {lo}, {hi}, {l})")
            }
            "abs" => {
                let c = self.val(&args[0]);
                match &e.ty {
                    Ty::Int(k) if !k.signed => c,
                    Ty::Int(_) => {
                        let k = self.suffix(&e.ty);
                        format!("dy_max_{k}({c}, dy_sub_{k}(0, {c}, {l}))")
                    }
                    Ty::F32 => format!("fabsf({c})"),
                    _ => format!("fabs({c})"),
                }
            }
            "min" | "max" => {
                let v = self.vals(&[&args[0], &args[1]]);
                format!("dy_{p}_{}({}, {})", self.suffix(&e.ty), v[0], v[1])
            }
            "turn_scale" => {
                let es: Vec<&TE> = args.iter().collect();
                let v = self.vals(&es);
                format!("dy_turn_scale({}, {l})", v.join(", "))
            }
            "ln" => format!("log({})", self.val(&args[0])),
            _ => {
                let es: Vec<&TE> = args.iter().collect();
                let v = self.vals(&es);
                format!("{p}({})", v.join(", "))
            }
        }
    }

    // ---- patterns ----

    fn test(&mut self, p: &HP, s: &str, t: &Ty) -> Option<String> {
        match p {
            HP::Wild | HP::Bind(_) => None,
            HP::Int(a, b) => {
                let base = if let Ty::Range(n) = t { self.ck.ranges[&**n].base.clone() } else { t.clone() };
                let Ty::Int(k) = base else { unreachable!() };
                // a pattern may lie outside the type, so stay inside it
                let (lo, hi) = ((*a).max(k.min()), (*b).min(k.max()));
                Some(if lo > hi {
                    "false".into()
                } else if lo == hi {
                    format!("{s} == {}", int(lo, k))
                } else {
                    format!("({s} >= {} && {s} <= {})", int(lo, k), int(hi, k))
                })
            }
            HP::Bool(b) => Some(if *b { s.into() } else { format!("!{s}") }),
            HP::Str(x) => Some(format!("dy_str_eq({s}, DY_LIT({}, {}))", c_text(x), x.len())),
            HP::Or(v) => {
                let mut c = vec![];
                for p in v {
                    c.push(self.test(p, s, t)?);
                }
                Some(format!("({})", c.join(" || ")))
            }
            HP::Variant(i, subs) => {
                if self.ck.plain_enum(t) {
                    return Some(format!("{s} == {i}"));
                }
                let tys = self.ck.variants(t).unwrap_or_default()[*i].1.clone();
                let mut c = vec![format!("{s}.tag == {i}")];
                for (j, (p, t)) in subs.iter().zip(&tys).enumerate() {
                    c.extend(self.test(p, &format!("{s}.u.v{i}.a{j}"), t));
                }
                Some(format!("({})", c.join(" && ")))
            }
        }
    }

    /// Names the parts of a matched value. When the match owns the value, the
    /// parts without a name are freed here.
    fn bind(&mut self, p: &HP, s: &str, t: &Ty, owned: bool) {
        match p {
            HP::Bind(v) => {
                let c = self.cty(t);
                let var = self.vars[*v].clone();
                let n = format!("v{v}_{}", var.name);
                if var.ptr {
                    ln!(self, "const {c} *{n} = &{s};");
                } else {
                    ln!(self, "{c} {n} = {s};");
                    self.own_var(*v);
                }
            }
            HP::Variant(i, subs) if !subs.is_empty() => {
                let tys = self.ck.variants(t).unwrap_or_default()[*i].1.clone();
                for (j, (p, t)) in subs.iter().zip(&tys).enumerate() {
                    self.bind(p, &format!("{s}.u.v{i}.a{j}"), t, owned);
                }
            }
            HP::Variant(..) => {}
            _ => {
                if owned && self.drops(t) {
                    let c = self.drop_call(t, s);
                    ln!(self, "{c}");
                }
            }
        }
    }
}
