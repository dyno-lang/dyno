//! Builds tests/sim/crane.dy for a simulator and runs it from Python, where the
//! robot is a few lines with physics that are made up. No simulator is needed.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn dyno() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyno"))
}

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sim")
}

/// A Python that can load a library, if there is one.
fn python() -> Option<String> {
    let all = [std::env::var("PYTHON").unwrap_or_default(), "python3".into(), "python".into()];
    let found = all.into_iter().find(|p| !p.is_empty() && Command::new(p).args(["-c", "import ctypes"]).output().map_or(false, |o| o.status.success()));
    // the machines that test every push have one
    assert!(found.is_some() || std::env::var("CI").is_err(), "no python here");
    found
}

/// Runs it to its end, but not for longer than a minute: a program that waits
/// for a simulator that never moves would wait for ever.
fn run(c: &mut Command) -> (i32, String, String) {
    fn read(mut from: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = from.read_to_string(&mut s);
            s.replace("\r\n", "\n").trim_end().to_string()
        })
    }
    let mut p = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (o, e) = (read(p.stdout.take().unwrap()), read(p.stderr.take().unwrap()));
    let began = Instant::now();
    let code = loop {
        if let Some(s) = p.try_wait().unwrap() {
            break s.code().unwrap_or(-1);
        }
        if began.elapsed() > Duration::from_secs(60) {
            let _ = p.kill();
            let _ = p.wait();
            break -2;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    (code, o.join().unwrap(), e.join().unwrap())
}

fn py(python: &str, script: &Path) -> Command {
    let mut c = Command::new(python);
    c.arg("-u").arg(script).env("PYTHONDONTWRITEBYTECODE", "1");
    c
}

/// Builds a program of tests/sim for a simulator, under this name.
fn build(dir: &Path, file: &str, name: &str, more: &[&str]) {
    let (s, _, e) = run(dyno().current_dir(here()).arg("sim").arg(file).args(more).arg("-o").arg(dir.join(name)));
    assert!(s == 0, "{file} doesn't build for a simulator\n{e}");
}

/// Line by line. A line that ends in `...` is the start of a longer one.
fn same(got: &str, want: &str) -> bool {
    let (got, want): (Vec<&str>, Vec<&str>) = (got.lines().collect(), want.lines().collect());
    got.len() == want.len() && got.iter().zip(&want).all(|(g, w)| w.strip_suffix("...").map_or(g == w, |w| g.starts_with(w)))
}

#[test]
fn from_python() {
    let Some(python) = python() else { return };
    let dir = std::env::temp_dir().join(format!("dyno-sim-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    build(&dir, "crane.dy", "crane", &[]);
    build(&dir, "crane.dy", "other", &["--release"]);
    assert!(!dir.join("crane.h").exists(), "a program for a simulator has no header");
    // where the list is read, as a panic names it
    let source = std::fs::read_to_string(here().join("crane.dy")).unwrap();
    let at = format!("crane.dy:{}", source.lines().position(|l| l.trim() == "xs[i]").unwrap() + 1);
    let all = [
        // `main` against a rope that follows the winch
        (
            "plain",
            "to 1 m: There\nto 3 m: Refused\ncoming in after a second: 0 m/s\ngoing out after a second: 0 m/s\nthe rope is out 2.0 m after 6.6 s\nnever past 2 m: True\nstopped when the door opened: True\nstopped when the reading was old: True\nthe brake at the end: False\nagain: `main` ran already, and a program runs once"
                .to_string(),
        ),
        (
            "exports",
            "lower: True 0.3\nmore than it may: True 0.5\nlength: 0.2\nheavy: 10.0 None\nspot: (1.1, 2.0, 3.3)\nlight: True 3\nafter a second: 0.7 m\nthe door is open: 0.0 False\nstopped: False 0".to_string(),
        ),
        // what stops the program reaches Python, after the motors got their `off` values
        ("panic", format!("lower: True 0.3 False\npanic: {at}: index 7 is outside a list of 3\nthe winch and the brake: 0.0 True\nafter it: the program is over: {at}: index 7 is outside a list of 3\npython goes on")),
        ("motor", "light: True 2 False\nraised: the winch is jammed\nthe winch, the lamp and the brake: 0.0 0 True".to_string()),
        ("dead", "light: True 2 False\nraised: no winch\nthe lamp and the brake: 0 True".to_string()),
        ("leave", "the winch gets 0.3\nthe winch gets 0.0".to_string()),
        ("raise", "raised: the simulator lost the rope\nthe winch at 0.5 s: 0.0\nafter it: the program is over: a function that it called raised ValueError('the simulator lost the rope')".to_string()),
        ("interrupt", "interrupted\nthe winch at 0.5 s: 0.0".to_string()),
        ("none", "none: the sensor `door_closed` always has a reading, and its function gave None\nthe winch: 0.0".to_string()),
        ("back", "length: 0.2\npanic: dyno_now: the clock went back, and it has to count on".to_string()),
        ("inside", "inside: the program is at work, and a function that it called can't call it".to_string()),
        ("two", "two numbers: a reading of `seen` is 3 numbers, and its function gave 2".to_string()),
        ("text", "no number: TypeError".to_string()),
        // what Python has to give
        ("missing", "missing: the program has no function for these yet: crane.motor(\"winch\", ...)\nwrong name: crane.dy has no motor `winsh`. It has: winch, lamp, brake\nlower: True 0.3".to_string()),
        ("decorated", "the door is open: False False True 20".to_string()),
        // stuck is counted on the simulator's clock, and not on the computer's
        ("away", "lower: True\n90 ms are fine: 0.3\nstuck: stopped: a motor was on, and the simulator ran for 0.3 s between two calls into the program...\nthe winch: 0.0".to_string()),
        ("off", "lower: True True\nlength: 0.2".to_string()),
        ("coarse", "stuck: stopped: a motor was on, and one `sleep` let the simulator run for 0.25 s when 0.005 s were asked...\nthe winch: 0.0".to_string()),
        ("still", "still: `sleep` came back after 0.5 s were asked, and the simulator's clock had not moved...".to_string()),
        ("step", "waited: 0.500 s in 500 steps".to_string()),
        ("slow", "lower: True\nwaited through it: 1 0.3 0.2".to_string()),
        ("both", format!("both lower: True True 0.3 [-0.2]\none panics: {at}: index 5 is outside a list of 3\nits winch: [-0.2, 0.0]\nthe other goes on: True 0.1")),
    ];
    // once more with the program optimised, where a jump back out of it is another thing
    let fast = dir.join("fast");
    build(&fast, "crane.dy", "crane", &["--release"]);
    for (what, want) in all {
        for dir in [&dir, &fast] {
            if what == "both" && dir == &fast {
                continue;
            }
            let (s, o, e) = run(py(&python, &here().join("host.py")).arg(dir).arg(what));
            assert!(s == 0 && same(&o, &want) && e.is_empty(), "`{what}` in {} ended with {s}\n{o}\n{e}", dir.display());
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// C code of its own for an `extern fn`, a parallel loop, and a `main` that fails.
#[test]
fn with_c_code() {
    let Some(python) = python() else { return };
    let dir = std::env::temp_dir().join(format!("dyno-sim-odd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    build(&dir, "odd.dy", "odd", &["twice.c"]);
    let (s, o, e) = run(py(&python, &here().join("odd.py")).arg(&dir));
    assert!(s == 0 && o == "twice: 96\nfailed: error: nothing more to do\ntones: [5, 0] after 0.05 s" && e.is_empty(), "{s}\n{o}\n{e}");
    // the motors and the sensors come from Python, and an `extern fn` still needs its C file
    let (s, _, e) = run(dyno().current_dir(here()).arg("sim").arg("odd.dy").arg("-o").arg(dir.join("alone")));
    assert!(s == 3 && e.contains("`twice` is declared here, but no C code has it") && e.contains("`dyno sim odd.dy hw.c`"), "{s}\n{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ctrl+C at a moment when no function of Python's is there to catch it.
#[test]
fn interrupted() {
    // on Windows the C code and Python can have two C libraries, each with its own signals
    if cfg!(windows) {
        return;
    }
    let Some(python) = python() else { return };
    let dir = std::env::temp_dir().join(format!("dyno-sim-poke-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    build(&dir, "poke.dy", "poke", &["poke.c"]);
    let (s, o, e) = run(py(&python, &here().join("poke.py")).arg(&dir));
    assert!(s == 0 && o == "interrupted\nthe lamp: [2, 0]\nafter it: the program is over: a function that it called raised KeyboardInterrupt()" && e.is_empty(), "{s}\n{o}\n{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A function that is exported can have a name that the module has for itself.
#[test]
fn names() {
    let Some(python) = python() else { return };
    let dir = std::env::temp_dir().join(format!("dyno-sim-names-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    build(&dir, "names.dy", "names", &[]);
    let (s, o, e) = run(py(&python, &here().join("names.py")).arg(&dir));
    assert!(s == 0 && o == "7 True 1 0.0 3 4 True [2, 0]\nmain ran\na second main: False" && e.is_empty(), "{s}\n{o}\n{e}");
    // and in a library for Python, the names of what its module has loaded
    std::fs::write(dir.join("short.dy"), "export fn c() -> int {\n    1\n}\n\nexport fn lib() -> int {\n    2\n}\n").unwrap();
    let (s, _, e) = run(dyno().current_dir(&dir).args(["lib", "short.dy", "--python"]));
    assert!(s == 0, "{e}");
    let (s, o, e) = run(Command::new(&python).current_dir(&dir).args(["-c", "import short; print(short.c(), short.lib())"]).env("PYTHONDONTWRITEBYTECODE", "1"));
    assert!(s == 0 && o == "1 2", "{s}\n{o}\n{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refused() {
    let dir = std::env::temp_dir().join(format!("dyno-sim-no-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("crane");
    // a recording is of a run on the computer's clock
    let (s, _, e) = run(dyno().current_dir(here()).args(["sim", "crane.dy", "--record", "-o"]).arg(&out));
    assert!(s == 1 && e.contains("a program that is built for a simulator has the simulator's"), "{s}\n{e}");
    let empty = dir.join("empty.dy");
    std::fs::write(&empty, "fn helper() {}\n").unwrap();
    let (s, _, e) = run(dyno().arg("sim").arg(&empty).arg("-o").arg(dir.join("empty")));
    assert!(s == 1 && e.contains("has no `fn main()` and exports nothing. Python needs one of them to call"), "{s}\n{e}");
    let taken = dir.join("taken.dy");
    std::fs::write(&taken, "export fn dyno_how() {}\n").unwrap();
    let (s, _, e) = run(dyno().arg("sim").arg(&taken).arg("-o").arg(dir.join("taken")));
    assert!(s == 1 && e.contains("`dyno_how` is a name that every library for a simulator has"), "{s}\n{e}");
    assert!(std::fs::read_dir(&dir).unwrap().count() == 2, "something was written");
    // the program as `sim` builds it
    let (s, o, e) = run(dyno().current_dir(here()).args(["emit", "crane.dy", "--sim"]));
    assert!(s == 0 && o.starts_with("#define DY_MOTORS\n") && o.contains("#define DY_SIM\n") && o.contains("#define DY_HOST_CLOCK\n"), "{s}\n{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The example runs against MuJoCo, where the Python that was found has one.
/// `PYTHON` names another Python.
#[test]
fn mujoco_example() {
    let Some(python) = python() else { return };
    if !Command::new(&python).args(["-c", "import mujoco"]).env("PYTHONDONTWRITEBYTECODE", "1").output().map_or(false, |o| o.status.success()) {
        println!("{python} has no mujoco, so the example wasn't run against it");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mujoco");
    let dir = std::env::temp_dir().join(format!("dyno-sim-mujoco-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (s, _, e) = run(dyno().arg("sim").arg(root.join("lift.dy")).arg("-o").arg(dir.join("lift")));
    assert!(s == 0, "the example doesn't build for a simulator\n{e}");
    let (s, o, e) = run(py(&python, &root.join("run.py")).env("PYTHONPATH", &dir));
    assert!(s == 0 && o.starts_with("nobody asks any more\nparked\n") && o.contains("\nparked at 0.1"), "{s}\n{o}\n{e}");
    let _ = std::fs::remove_dir_all(&dir);
}
