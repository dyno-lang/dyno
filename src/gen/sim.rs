//! A program built to run against a simulator. On a robot the motors and the
//! sensors are C functions and the clock is the computer's. Here all three are
//! Python functions, and `dyno sim` writes the C functions that call them.
use super::*;

/// The names that the Python module has for itself. An exported function with
/// one of them gets a `_` at its end there.
pub const WORDS: &[&str] = &["time", "sensor", "motor", "main", "Panic", "Stuck"];

/// `dyno_look` and the two next to it get another name inside, so that the
/// ones Python calls can have theirs.
pub const SETTINGS: &str = "#define DY_SIM\n#undef DY_API\n#define DY_API(name) dy_inner_##name\n";

/// A motor or a sensor, as the Python function behind it sees it.
struct Part {
    name: String,
    motor: bool,
    /// the C types of the values it is called with
    takes: Vec<String>,
    /// How many numbers come back: none, one, three for a point or a vector,
    /// seven for the way from one frame to another.
    numbers: usize,
    /// the C type of one of them
    of: String,
    /// it can have no reading
    maybe: bool,
    /// the C function that the program calls for it
    c: String,
    /// its first line in the program
    said: String,
}

/// What the runtime needs for a call from Python, the clock and the wait.
const RUNTIME: &str = r#"
// ---- against a simulator ----

// The functions that Python gave: the clock, the wait, then one for each
// sensor and each motor. Each says -1 when it raised.
static const char dy_sim_name[] = @name@;
static void (*dy_sim_given[@count@])(void);
void dy_sim_py_give(int place, void (*f)(void)) DY_SYMBOL(@w@_dyno_give);
void dy_sim_py_give(int place, void (*f)(void)) {
    if (place >= 0 && place < @count@) dy_sim_given[place] = f;
}
int dy_sim_py_how(void) DY_SYMBOL(@w@_dyno_how);
int dy_sim_py_how(void) { return dy_sim_how; }
const char *dy_sim_py_said(void) DY_SYMBOL(@w@_dyno_said);
const char *dy_sim_py_said(void) { return dy_sim_text; }

// Ctrl+C can reach one of the functions before it has caught anything. Python
// says so here, and what the function gave back counts for nothing then.
static volatile int dy_sim_lost;
void dy_sim_py_lost(void) DY_SYMBOL(@w@_dyno_lost);
void dy_sim_py_lost(void) { dy_sim_lost = 1; }
#define DY_SIM_RAISED(r) ((r) < 0 || dy_sim_lost)

// The program is stopped: 2 a Python function raised, 3 it was stuck on the
// simulator's clock, 4 something is missing. The motors are Python functions
// too. One that raises now comes back here, and the next motor is next.
static DY_COLD void dy_sim_end(int how) {
    if (!dy_sim_how) dy_sim_how = how;
    dy_sim_lost = 0;
    dy_shut_down(true);
    fflush(stdout);
    if (dy_sim_back) longjmp(*dy_sim_back, 1);
    fputs(dy_sim_text, stderr); // nobody is there to raise it
    exit(101);
}
static DY_COLD void dy_sim_fail(int how, const char *form, ...) {
    va_list a;
    va_start(a, form);
    if (!dy_sim_how) vsnprintf(dy_sim_text, sizeof dy_sim_text, form, a);
    va_end(a);
    dy_sim_end(how);
}

static double dy_sim_clock(void) {
    double t = 0;
    int (*f)(double *) = (int (*)(double *))dy_sim_given[0];
    if (!f) dy_sim_fail(4, "the program asked for the time, and has no clock. Give it one first: `%s.time(now, sleep)`", dy_sim_name);
    if (DY_SIM_RAISED(f(&t))) dy_sim_end(2);
    return t;
}

// On a robot a program is stuck when it doesn't come round to the rules of its
// motors for a tenth of a second. Here only the simulator's time counts, and
// it runs in two places: in a wait, and in Python between two calls.
static double dy_sim_left; // when the last call went back to Python with a motor on
static bool dy_sim_away;

double dyno_now(void) {
    double t = dy_sim_clock();
    if (dy_sim_away) {
        dy_sim_away = false;
        if (DY_SIM_ON() && t - dy_sim_left > 0.1) dy_sim_fail(3, "stopped: a motor was on, and the simulator ran for %g s between two calls into the program. A robot stops a program that is away for a tenth of a second: call at least every 50 ms while a motor is on, `dyno_look()` if there is nothing to ask", t - dy_sim_left);
    }
    return t;
}

// A wait may come back early, after one step of the simulator for example. It
// is asked again until the time is over.
void dyno_sleep(double seconds) {
    int (*f)(double) = (int (*)(double))dy_sim_given[1];
    if (!f) dy_sim_fail(4, "the program waits, and has nothing that lets the simulator run. Give it first: `%s.time(now, sleep)`", dy_sim_name);
    bool on = DY_SIM_ON();
    double at = dy_sim_clock(), end = at + seconds, left;
    fflush(stdout); // what the program printed is out before Python prints
    while ((left = end - at) > 0) {
        // a wait that is too short for the clock to show is one of a nanosecond
        if (DY_SIM_RAISED(f(left < 1e-9 ? 1e-9 : left))) dy_sim_end(2);
        double t = dy_sim_clock();
        if (!(t > at)) dy_sim_fail(4, "`sleep` came back after %g s were asked, and the simulator's clock had not moved. It has to let the simulator run, and one step is enough", left);
        if (on && t - at > 0.1) dy_sim_fail(3, "stopped: a motor was on, and one `sleep` let the simulator run for %g s when %g s were asked. The rules of the motors are looked at every 5 ms, so a step of the simulator has to be shorter than a tenth of a second", t - at, left);
        at = t;
    }
}

static void dy_sim_leave(void) {
    dy_sim_away = DY_SIM_ON();
    if (dy_sim_away) dy_sim_left = dy_sim_clock();
}

// A call from Python. What stops the program in there comes back to here, and
// Python asks `dy_sim_py_how` after every call.
#define DY_SIM_CALL(call) do { \
    jmp_buf here; \
    if (dy_sim_back || dy_sim_how) break; \
    dy_sim_back = &here; \
    if (DY_SIM_SET(here) == 0) { \
        call; \
        dy_sim_leave(); \
    } \
    dy_sim_back = NULL; \
    fflush(stdout); \
} while (0)

void dy_sim_py_look(void) DY_SYMBOL(@w@_dyno_look);
void dy_sim_py_look(void) { DY_SIM_CALL(DY_API(look)()); }
void dy_sim_py_stop(void) DY_SYMBOL(@w@_dyno_stop);
void dy_sim_py_stop(void) { DY_SIM_CALL(DY_API(stop)()); }
void dy_sim_py_failed(void) DY_SYMBOL(@w@_dyno_failed);
void dy_sim_py_failed(void) { DY_SIM_CALL(DY_API(failed)()); }
"#;

const PYTHON: &str = r#""""Made by `dyno sim @from@`. Change @from@, not this file.

The program in @from@, built to run against a simulator. Its clock, its
sensors and its motors are Python functions. Give every one of them first:

@list@

A measurement is a plain number in metres, kilograms, seconds, amperes, kelvin
and radians. A sensor's function gives None when it has no reading. The rules
of the motors hold as on a robot: a motor's function gets the `off` value when
a rule refuses or stops the motor, and when the program ends or is stopped.

Time is the simulator's. While the program is at work only `sleep` lets the
simulator run. A panic in the program is raised as `Panic`, with its message.
What one of your functions raises comes out of the call into the program. Both
come after every motor got its `off` value, and the program is over then.
`Stuck` is a program that a robot would have stopped: a motor was on, and the
simulator ran for more than a tenth of a second without a look at the rules.
Call all of it from one thread.
"""
import atexit as _atexit
import ctypes as _c
import os as _os
import sys as _sys

_file = {"darwin": "lib@lib@.dylib", "win32": "@lib@.dll"}.get(_sys.platform, "lib@lib@.so")
_lib = _c.CDLL(_os.path.join(_os.path.dirname(_os.path.abspath(__file__)), _file))


class Panic(RuntimeError):
    """The program stopped with a panic. Every motor got its `off` value first."""


class Stuck(RuntimeError):
    """A motor was on, and the simulator ran for more than a tenth of a second
    before the program looked at its rules again. Every motor got its `off`
    value. On a robot such a program is stuck, and is ended."""


_lib.@w@_dyno_how.restype = _c.c_int
_lib.@w@_dyno_said.restype = _c.c_char_p
_lib.@w@_dyno_give.restype = None
_lib.@w@_dyno_give.argtypes = [_c.c_int, _c.c_void_p]
_lib.@w@_dyno_lost.restype = None
_given = {}      # the functions that were given, by their place in the library
_raised = None   # what one of them raised, until the call into the program is back
_inside = False  # the program is at work
_over = None     # what stopped it
_whole = False   # every function is there


def _c_function(name, result, *values):
    f = getattr(_lib, name)
    f.restype = result
    f.argtypes = list(values)
    return lambda *given: _call(f, *given)


def _call(f, *values):
    """Calls into the program, and raises what stopped it in there."""
    global _inside, _over, _raised, _whole
    if _inside:
        raise RuntimeError("the program is at work, and a function that it called can't call it")
    if _over is not None:
        raise RuntimeError("the program is over: " + _over)
    if not _whole:
        missing = [] if 0 in _given else ["@lib@.time(now, sleep)"]
        missing += ['@lib@.sensor("%s", ...)' % n for n, s in _sensors.items() if s[0] not in _given]
        missing += ['@lib@.motor("%s", ...)' % n for n, m in _motors.items() if m[0] not in _given]
        if missing:
            raise RuntimeError("the program has no function for these yet: " + ", ".join(missing))
        _whole = True
    try:
        _sys.stdout.flush()  # so that what the program prints comes after it
    except Exception:
        pass
    _inside = True
    try:
        result = f(*values)
    finally:
        _inside = False
    how = _lib.@w@_dyno_how()
    if how == 0:
        return result
    text = _lib.@w@_dyno_said().decode("utf-8", "replace").strip()
    if text.startswith("panic at "):
        text = text[9:]
    error, _raised = _raised, None
    if how == 2 and error is not None:
        _over = "a function that it called raised %r" % (error,)
        raise error
    _over = text
    raise {1: Panic, 3: Stuck}.get(how, RuntimeError)(text) from error


def _give(place, kind, f):
    """Hands the program a function. What it raises waits for the call into the program to come back."""
    global _wrapper

    def call(*values):
        global _raised
        try:
            return f(*values)
        except BaseException as error:
            if _raised is None:
                _raised = error
            return -1

    if _inside:
        raise RuntimeError("the program is at work, and its functions can't change in there")
    _wrapper = call.__code__
    _given[place] = kind(call)
    _lib.@w@_dyno_give(place, _c.cast(_given[place], _c.c_void_p))


def _lost(unraisable):
    # Ctrl+C can come when `call` above has begun and is not in its `try` yet.
    # ctypes would print it and let the program go on with a result that nobody
    # gave. So it is kept here, and the program is told.
    global _raised
    at = unraisable.exc_traceback
    if not _inside or at is None or at.tb_frame.f_code is not _wrapper:
        return _earlier(unraisable)
    if _raised is None:
        _raised = unraisable.exc_value
    _lib.@w@_dyno_lost()


_wrapper = None
_earlier = _sys.unraisablehook
_sys.unraisablehook = _lost


def time(now, sleep):
    """The clock of the simulator. `now()`, `sleep`, `every`, `within` and
    `fresh` in the program all go by it. `now()` gives the simulator's time in
    seconds. `sleep(seconds)` lets the simulator run and comes back: the
    program waits in there. It may come back early, after one step, and is
    called again until the time is over."""
    def read(out):
        out[0] = now()
        return 1

    def wait(seconds):
        sleep(seconds)
        return 1

    _give(0, _c.CFUNCTYPE(_c.c_int, _c.POINTER(_c.c_double)), read)
    _give(1, _c.CFUNCTYPE(_c.c_int, _c.c_double), wait)


# its place in the library, how the library calls it, how many numbers a reading is, and whether there can be none
_sensors = {
@sensors@}
# its place in the library, and how the library calls it
_motors = {
@motors@}


def sensor(name, read=None):
    """Gives the program the function behind one of its sensors. It is called
    with the values that the sensor is asked with, and gives the reading:
    one number, three for a point or a vector, or None when there is none.
    `@@lib@.sensor("name")` above a function does the same."""
    if read is None:
        return lambda f: sensor(name, f) or f
    if name not in _sensors:
        raise ValueError("@from@ has no sensor `%s`. It has: %s" % (name, ", ".join(_sensors) or "none"))
    place, kind, numbers, maybe = _sensors[name]

    def ask(*values):
        if numbers == 0:
            read(*values)
            return 1
        reading = read(*values[:-1])
        if reading is None:
            if not maybe:
                raise ValueError("the sensor `%s` always has a reading, and its function gave None" % name)
            return 0
        if numbers == 1:
            values[-1][0] = reading
            return 1
        reading = tuple(reading)
        if len(reading) != numbers:
            raise ValueError("a reading of `%s` is %d numbers, and its function gave %d" % (name, numbers, len(reading)))
        for i in range(numbers):
            values[-1][i] = reading[i]
        return 1

    _give(place, kind, ask)


def motor(name, write=None):
    """Gives the program the function behind one of its motors. It is called
    with every value that the motor gets, its `off` value too.
    `@@lib@.motor("name")` above a function does the same."""
    if write is None:
        return lambda f: motor(name, f) or f
    if name not in _motors:
        raise ValueError("@from@ has no motor `%s`. It has: %s" % (name, ", ".join(_motors) or "none"))
    place, kind = _motors[name]

    def send(value):
        write(value)
        return 1

    _give(place, kind, send)
"#;

const PYTHON_MAIN: &str = r#"

_run = _c_function("@w@_main", None)
_ran = False


def main():
    """Runs `main`, and comes back when it does. Every motor has its `off` value then."""
    global _ran
    if _ran:
        raise RuntimeError("`main` ran already, and a program runs once")
    _run()
    _ran = True
"#;

const PYTHON_END: &str = r#"

_look = _c_function("@w@_dyno_look", None)
_stop = _c_function("@w@_dyno_stop", None)


def dyno_look():
    """Looks at the rules of the motors."""
    _look()


def dyno_stop():
    """The normal end: every motor gets its `off` value, and none runs after it."""
    if _whole and _over is None:
        _stop()


def _leave():
    # Python ends, so the program does: every motor gets its `off` value
    if _whole and _over is None and not _inside:
        _lib.@w@_dyno_failed()


_atexit.register(_leave)
"#;

/// What the module has after the exported functions.
pub fn python_end(w: &str, main: bool) -> String {
    format!("{}{PYTHON_END}", if main { PYTHON_MAIN } else { "" }).replace("@w@", w)
}

impl Gen<'_> {
    /// The motors and the sensors of the program, in the order they are declared.
    fn parts(&mut self, insts: &[FnInst]) -> Vec<Part> {
        let mut all = vec![];
        for f in insts.iter().filter(|f| f.ext && matches!(f.role, Role::Motor(..) | Role::Sensor(_))) {
            let name = f.name.split('\'').next().unwrap();
            if f.name != name && !f.name.ends_with("'run") {
                continue;
            }
            let motor = matches!(f.role, Role::Motor(..));
            let takes: Vec<String> = f.params.iter().map(|(v, _)| self.cty(&f.vars[*v].ty)).collect();
            let back = f.ret.as_option().unwrap_or(&f.ret).clone();
            let (numbers, of) = match () {
                _ if motor || back == Ty::Unit => (0, String::new()),
                _ if seven(&back) => (7, "double".to_string()),
                _ if three(&back) => (3, "double".to_string()),
                _ => (1, self.cty(&back)),
            };
            // a point or a way comes from a function of its own, with one that the program calls around it
            let c = format!("{}_{name}", if self.shim(name, f).is_some() { "y" } else { "x" });
            let mut said = String::new();
            if let Some(func) = self.ck.funcs.get(&f.name) {
                let text = &self.src.files[func.span.file as usize].1;
                let start = text[..func.span.lo as usize].rfind('\n').map_or(0, |p| p + 1);
                said = text[start..].lines().next().unwrap_or("").split("//").next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
            }
            if motor {
                let unit = self.unit_note(&f.vars[f.params[0].0].ty);
                let unit = unit.trim().trim_start_matches("/*").trim_end_matches("*/").trim();
                if !unit.is_empty() {
                    write!(said, ", in {unit}").unwrap();
                }
            }
            all.push(Part { name: name.to_string(), motor, takes, numbers, of, maybe: !motor && f.ret.as_option().is_some(), c, said });
        }
        all
    }

    /// The end of the program's C code: what Python calls, and the C functions
    /// of the motors, the sensors and the clock, which call Python.
    pub fn sim(&mut self, insts: &[FnInst], lib: &str) -> String {
        let w = c_word(lib);
        let parts = self.parts(insts);
        let mut out = format!("\n#define DY_SIM_ON() {}\n", if self.motors { "(dy_motors_on() && !dy_finished)" } else { "false" });
        out.push_str(&RUNTIME.replace("@count@", &(parts.len() + 2).to_string()).replace("@w@", &w).replace("@name@", &c_text(lib)));
        for (k, p) in parts.iter().enumerate() {
            let kind = if p.motor { "motor" } else { "sensor" };
            let mut ps: Vec<String> = p.takes.iter().enumerate().map(|(i, t)| format!("{t} a{i}")).collect();
            let mut types = p.takes.clone();
            let mut args: Vec<String> = (0..p.takes.len()).map(|i| format!("a{i}")).collect();
            let (ret, before, after) = if p.numbers == 0 {
                ("void".to_string(), String::new(), "")
            } else if p.maybe || p.numbers > 1 {
                // the reading goes where the program has room for it
                ps.push(format!("{} *out", p.of));
                args.push("out".into());
                (if p.maybe { "bool" } else { "void" }.to_string(), String::new(), if p.maybe { "return r > 0;\n" } else { "" })
            } else {
                args.push("&v".into());
                (p.of.clone(), format!("{} v = 0;\n", p.of), "return v;\n")
            };
            if p.numbers > 0 {
                types.push(format!("{} *", p.of));
            }
            let (ps, types) = (if ps.is_empty() { "void".to_string() } else { ps.join(", ") }, if types.is_empty() { "void".to_string() } else { types.join(", ") });
            let missing = c_text(&format!("the program used the {kind} `{}`, and has no function for it. Give it one first: `{lib}.{kind}(\"{}\", ...)`", p.name, p.name));
            let none = if p.numbers > 0 && !p.maybe { format!("if (r == 0) dy_sim_fail(4, \"%s\", {});\n", c_text(&format!("the sensor `{}` always has a reading, and its function gave none", p.name))) } else { String::new() };
            write!(
                out,
                "\n{ret} {}({ps}) {{\nint (*f)({types}) = (int (*)({types}))dy_sim_given[{}];\nif (!f) dy_sim_fail(4, \"%s\", {missing});\nfflush(stdout);\n{before}int r = f({});\nif (DY_SIM_RAISED(r)) dy_sim_end(2);\n{none}{after}}}\n",
                p.c,
                k + 2,
                args.join(", ")
            )
            .unwrap();
        }
        // An exported function as every library has it, and around it the one that Python calls.
        for (i, f) in insts.iter().enumerate().filter(|(_, f)| f.role == Role::Export && f.name != "main") {
            let (line, body) = self.export(i, f, "");
            let name = format!("{w}_{}", f.name);
            let (ret, list) = line.split_once(&format!(" e_{}(", f.name)).unwrap_or(("void", "void)"));
            let list = list.strip_suffix(')').unwrap_or(list);
            let mut args: Vec<String> = (0..f.params.len()).map(|k| format!("a{k}")).collect();
            if three(f.ret.as_option().unwrap_or(&f.ret)) || f.ret.as_option().is_some() {
                args.push("out".into());
            }
            let call = format!("e_{}({})", f.name, args.join(", "));
            write!(out, "\nstatic {line} {{\ndy_enter({});\n{body}}}\n{ret} py_{}({list}) DY_SYMBOL({name});\n{ret} py_{}({list}) {{\n", c_text(&name), f.name, f.name).unwrap();
            if ret == "void" {
                writeln!(out, "DY_SIM_CALL({call});\n}}").unwrap();
            } else {
                writeln!(out, "volatile {ret} r = 0;\nDY_SIM_CALL(r = {call});\nreturn r;\n}}").unwrap();
            }
        }
        if let Some((i, f)) = insts.iter().enumerate().find(|(_, f)| f.name == "main" && !f.test) {
            let name = format!("{w}_main");
            write!(out, "\nstatic void dy_sim_main(void) {{\ndy_enter({});\n", c_text(&name)).unwrap();
            if let Some((_, e)) = f.ret.as_result() {
                let show = self.show(e, "&b", "r.u.v1.a0", false);
                write!(out, "{} r = {}();\nif (r.tag == 1) {{\ndy_str b = {{0}};\n{show}\nDY_SAY(\"error: %.*s\\n\", (int)b.len, b.p);\ndy_stop();\n}}\n", self.cty(&f.ret), self.fnames[i]).unwrap();
            } else {
                writeln!(out, "{}();", self.fnames[i]).unwrap();
            }
            write!(out, "dy_shut_down(false);\n}}\nvoid dy_sim_py_main(void) DY_SYMBOL({name});\nvoid dy_sim_py_main(void) {{\nDY_SIM_CALL(dy_sim_main());\n}}\n").unwrap();
        }
        out
    }

    /// The Python module up to its exported functions: how the program gets
    /// its clock, its sensors and its motors.
    pub fn sim_python(&mut self, lib: &str, insts: &[FnInst]) -> String {
        let w = c_word(lib);
        let from = std::path::Path::new(&self.src.files[0].0).file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
        let parts = self.parts(insts);
        let quiet = |s: &str| s.replace('\\', "/").replace('"', "'");
        let mut list = vec![(format!("{lib}.time(now, sleep)"), "its clock: the simulator's time in seconds, and a wait that lets it run".to_string())];
        let (mut sensors, mut motors) = (String::new(), String::new());
        for (k, p) in parts.iter().enumerate() {
            let mut types: Vec<String> = p.takes.iter().map(|t| format!("_c.c_{}", t.trim_end_matches("_t"))).collect();
            if p.numbers > 0 {
                types.push(format!("_c.POINTER(_c.c_{})", p.of.trim_end_matches("_t")));
            }
            let types: String = types.iter().map(|t| format!(", {t}")).collect();
            let kind = format!("_c.CFUNCTYPE(_c.c_int{types})");
            if p.motor {
                writeln!(motors, "    \"{}\": ({}, {kind}),", p.name, k + 2).unwrap();
            } else {
                writeln!(sensors, "    \"{}\": ({}, {kind}, {}, {}),", p.name, k + 2, p.numbers, if p.maybe { "True" } else { "False" }).unwrap();
            }
            list.push((format!("{lib}.{}(\"{}\", f)", if p.motor { "motor" } else { "sensor" }, p.name), quiet(&p.said)));
        }
        if let Some(first) = self.ck.settings.first() {
            list.push((format!("{lib}.dyno_set({}=...)", first.name), "what it is started with, if not what the program says".to_string()));
        }
        if insts.iter().any(|f| f.name == "main" && !f.test) {
            list.push((format!("{lib}.main()"), "runs `main`".to_string()));
        }
        if insts.iter().any(|f| f.role == Role::Export && f.name != "main") {
            list.push(("and its exported functions".to_string(), String::new()));
        }
        let wide = list.iter().filter(|l| !l.1.is_empty()).map(|l| l.0.len()).max().unwrap_or(0);
        let list: Vec<String> = list.iter().map(|(a, b)| format!("    {a:<wide$}    {b}").trim_end().to_string()).collect();
        PYTHON.replace("@list@", &list.join("\n")).replace("@sensors@", &sensors).replace("@motors@", &motors).replace("@from@", &quiet(&from)).replace("@w@", &w).replace("@lib@", lib)
    }
}
