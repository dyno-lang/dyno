//! Builds tests/lib/pump.dy as a library and calls it from C, and from C++ where
//! there is a compiler for it. Each run of the host goes wrong in another way.

use std::path::Path;
use std::process::{Command, Output};

fn cc() -> String {
    std::env::var("CC").unwrap_or_else(|_| if cfg!(windows) { "gcc" } else { "cc" }.into())
}

/// The C++ compiler that belongs to it.
fn cxx() -> String {
    std::env::var("CXX").unwrap_or_else(|_| match cc().as_str() {
        c if c.ends_with("gcc") => format!("{}g++", c.trim_end_matches("gcc")),
        c if c.ends_with("clang") => format!("{c}++"),
        _ => "c++".into(),
    })
}

fn windows() -> bool {
    cfg!(windows) || cc().contains("mingw")
}

fn run(c: &mut Command) -> (i32, String, String) {
    result(c.output().unwrap())
}

fn result(o: Output) -> (i32, String, String) {
    let s = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n").trim_end().to_string();
    (o.status.code().unwrap_or(-1), s(&o.stdout), s(&o.stderr))
}

fn dyno() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyno"))
}

/// Compiles the host against the library in `dir`. `None` if there is no such compiler.
fn host(compiler: &str, dir: &Path, name: &str, more: &[&str]) -> Option<std::path::PathBuf> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lib");
    let exe = dir.join(name).with_extension(if windows() { "exe" } else { "" });
    let mut c = Command::new(compiler);
    c.args(more).arg("-I").arg(dir).arg(here.join("host.c")).arg("-L").arg(dir).arg("-lpump").arg("-o").arg(&exe);
    c.args(if windows() { &["-static", "-lwinmm"][..] } else { &["-lm", "-pthread"][..] });
    let o = c.output().ok()?;
    assert!(o.status.success(), "{compiler} doesn't take the host:\n{}", String::from_utf8_lossy(&o.stderr));
    Some(exe)
}

const STUCK: &str = "stuck for a tenth of a second";

// A machine that stands still can make even a host that calls on time look stuck.
fn run_host(c: &mut Command, what: &str) -> Output {
    let mut attempt = 0;
    loop {
        let o = c.output().unwrap();
        if what.ends_with("stuck") || o.status.code() != Some(101) || !String::from_utf8_lossy(&o.stderr).contains(STUCK) {
            return o;
        }
        assert!(attempt < 4, "`{what}`: {}", String::from_utf8_lossy(&o.stderr));
        attempt += 1;
    }
}

fn start(exe: &Path, what: &str) -> (i32, String, String) {
    let mut p = if let Ok(r) = std::env::var("RUN") { Command::new(r) } else { Command::new(exe) };
    if std::env::var("RUN").is_ok() {
        p.arg(exe);
    }
    result(run_host(p.arg(what), what))
}

const BEGIN: &str = "pump 100\nasked for 250: 1\npower now 100\nmissing 0.30 m\nlight 0\n";

fn check(exe: &Path) {
    let all = [
        // what goes wrong, the exit code, what it prints after BEGIN, and on stderr
        ("plain", Some(0), "pump 0\npump 0\nasked with the lid open: 0\nthird is 3\npump 0", ""),
        ("early", Some(0), "pump 0\npump 0\nasked with the lid open: 0\nthird is 3\npump 0", ""),
        ("after", Some(0), "pump 0\nasked after the end: 0", ""),
        ("exit", Some(3), "pump 0\nlight 1", ""),
        ("stuck", Some(101), "pump 0\nlight 1", STUCK),
        ("crash", None, "pump 0\nlight 1", ""),
        ("failed", Some(4), "pump 0\nlight 1\nasked after it failed: 0", ""),
        ("rest", Some(0), "pump 0\nlight 1\npump 30\nasked after a rest: 1\npump 0\npump 0\nasked with the lid open: 0\nthird is 3\npump 0", ""),
        ("panic", Some(101), "pump 0\nlight 1", "index 7 is outside a list of 3"),
        ("thread", Some(101), "pump 0\nlight 1", "pump_run: called from a second thread"),
    ];
    for (what, code, out, err) in all {
        let (s, o, e) = start(exe, what);
        let good = code.map_or(s != 0, |c| c == s) && o == format!("{BEGIN}{out}") && e.contains(err);
        assert!(good, "{}: `{what}` ended with {s}\n{o}\n{e}", exe.display());
    }
    // without a reading the rule of the pump doesn't hold
    let (s, o, _) = start(exe, "blind");
    assert!(s == 0 && o.starts_with("pump 0\nasked for 250: 0\npower now 0\nno level\n"), "blind: {s}\n{o}");
}

#[test]
fn library() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lib");
    let dir = std::env::temp_dir().join(format!("dyno-lib-{}", std::process::id()));
    for (build, flags) in [("checked", &[][..]), ("release", &["--release"][..])] {
        let dir = dir.join(build);
        std::fs::create_dir_all(&dir).unwrap();
        let (s, _, e) = run(dyno().arg("lib").arg(here.join("pump.dy")).arg("-o").arg(dir.join("pump")).args(flags));
        assert!(s == 0, "the library doesn't build\n{e}");
        check(&host(&cc(), &dir, "host", &[]).expect("no C compiler"));
        // the header has to be good for C++ too
        match host(&cxx(), &dir, "hostpp", &["-x", "c++"]) {
            Some(exe) => check(&exe),
            None => println!("no {}, so the library was only tried from C", cxx()),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The program around the library calls it from a second thread and gets Ctrl+C on
/// its first. It has to go on from there, with the motor off. The same when the
/// thread of the library is gone by then, and when a call to the motor is cut in two.
#[test]
fn interrupted_on_another_thread() {
    if windows() {
        return;
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lib");
    let dir = std::env::temp_dir().join(format!("dyno-lib-threads-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (s, _, e) = run(dyno().arg("lib").arg(here.join("pump.dy")).arg("-o").arg(dir.join("pump")));
    assert!(s == 0, "the library doesn't build\n{e}");
    let exe = dir.join("threads");
    let mut c = Command::new(cc());
    c.arg("-I").arg(&dir).arg(here.join("threads.c")).arg("-L").arg(&dir).args(["-lpump", "-lm", "-pthread", "-o"]).arg(&exe);
    let o = c.output().unwrap();
    assert!(o.status.success(), "the host doesn't build:\n{}", String::from_utf8_lossy(&o.stderr));
    // the motor goes off at Ctrl+C in the first run, and at `dyno_stop` in the second
    let runs = [
        ("", "pump 100\nasked for 250: 1\npump 0\nasked at the end: 0\nthe program heard it: 1, and ends in its own way\n"),
        ("after", "pump 100\nasked for 250: 1\npump 40\nasked at the end: 1\npump 0\nthe program heard it: 1, and ends in its own way\n"),
        // Ctrl+C while the driver is busy with a 77: it finishes that after the `off`
        // value, so the `off` value is sent once more
        ("inside", "pump 0\npump 77\npump 0\nasked for 77: 0\nthe program heard it: 1, and ends in its own way\n"),
    ];
    for (when, want) in runs {
        let mut p = Command::new(&exe).arg(when).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let began = std::time::Instant::now();
        let ended = loop {
            if let Some(s) = p.try_wait().unwrap() {
                break s.code();
            }
            if began.elapsed().as_secs() > 20 {
                let _ = p.kill();
                panic!("`{when}`: the program never ended after Ctrl+C");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let mut out = String::new();
        std::io::Read::read_to_string(&mut p.stdout.take().unwrap(), &mut out).unwrap();
        assert!(ended == Some(0) && out == want, "`{when}` ended with {ended:?}\n{out}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two libraries in one program. Each keeps its own motors, and when one of them
/// is stuck or the program ends in any way, the motors of both are off.
#[test]
fn two_libraries() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lib");
    let dir = std::env::temp_dir().join(format!("dyno-lib-two-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for lib in ["pump", "fan"] {
        let (s, _, e) = run(dyno().arg("lib").arg(here.join(lib).with_extension("dy")).arg("-o").arg(dir.join(lib)));
        assert!(s == 0, "{lib} doesn't build\n{e}");
    }
    let end: &[&str] = if windows() { &["-static", "-lwinmm"] } else { &["-lm", "-pthread"] };
    let build = |file: &Path, exe: &Path| {
        let mut c = Command::new(cc());
        c.arg("-I").arg(&dir).arg(file).arg("-L").arg(&dir).args(["-lpump", "-lfan", "-o"]).arg(exe).args(end);
        c.output().unwrap()
    };
    let exe = dir.join("two").with_extension(if windows() { "exe" } else { "" });
    let o = build(&here.join("two.c"), &exe);
    assert!(o.status.success(), "the host doesn't build:\n{}", String::from_utf8_lossy(&o.stderr));

    let (s, o, e) = start(&exe, "");
    let plain = "pump 50\npump: 1\nfan 5\nfan: 1\npump 0\nfan 3\nfan at the end: 1\nfan 0";
    assert!(s == 0 && o == plain, "ended with {s}\n{o}\n{e}");
    // what goes wrong, with the fan on its own thread or not, the exit code, and
    // what it prints after both motors are on. The two `off` values come in any order.
    let began = ["pump 50", "pump: 1", "fan 5", "fan: 1"];
    let mut all = vec![("exit", "", Some(3), vec![], "")];
    if !windows() {
        for threads in ["", "threads"] {
            all.push(("pump-stuck", threads, Some(101), vec![], STUCK));
            all.push(("fan-stuck", threads, Some(101), vec![], STUCK));
            all.push(("ctrlc", threads, Some(0), vec!["heard 1, pump: 0", "fan at the end: 0"], ""));
        }
        all.push(("crash", "", None, vec![], ""));
    }
    for (what, threads, code, more, err) in all {
        let o = run_host(Command::new(&exe).arg(what).arg(threads), what);
        let (s, out, e) = (o.status.code(), String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        let mut got: Vec<&str> = out.lines().collect();
        let mut want: Vec<&str> = began.iter().chain(&["pump 0", "fan 0"]).chain(&more).copied().collect();
        got.sort();
        want.sort();
        let good = code.map_or(s != Some(0), |c| s == Some(c)) && got == want && e.matches(STUCK).count() == usize::from(!err.is_empty());
        assert!(good, "`{what} {threads}` ended with {s:?}\n{out}\n{e}");
    }

    // the short names don't say which library, and the compiler has to say so
    let both = dir.join("both.c");
    std::fs::write(&both, "#include \"pump.h\"\n#include \"fan.h\"\nint main(void) { dyno_look(); return 0; }\n").unwrap();
    let o = build(&both, &dir.join("both"));
    let said = String::from_utf8_lossy(&o.stderr);
    assert!(!o.status.success() && said.contains("with_two_dyno_libraries_say_which_one"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A Python that can load a library, if there is one.
fn python() -> Option<String> {
    let all = [std::env::var("PYTHON").unwrap_or_default(), "python3".into(), "python".into()];
    all.into_iter().find(|p| !p.is_empty() && Command::new(p).args(["-c", "import ctypes"]).output().map_or(false, |o| o.status.success()))
}

/// The same library as a shared one, called from Python.
#[test]
fn from_python() {
    let Some(py) = python() else {
        // the machines that test every push have one
        assert!(std::env::var("CI").is_err(), "no python here");
        return;
    };
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lib");
    let dir = std::env::temp_dir().join(format!("dyno-py-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (s, _, e) = run(dyno().arg("lib").arg(here.join("pump.dy")).arg(here.join("driver.c")).arg("--python").arg("-o").arg(dir.join("pump")));
    assert!(s == 0, "the shared library doesn't build\n{e}");
    let begin = "pump 100\nasked for 250: True\npower now 100\nmissing 0.30 m\nlight 0\n";
    let plain = "pump 0\npump 0\nasked with the lid open: False\nthird is 3\npump 0";
    let slow = format!("power after the slow answer 100\n{plain}");
    let rest = format!("pump 0\nlight 1\npump 30\nasked after a rest: True\n{plain}");
    let mut all: Vec<(&str, &[i32], &str, &str)> = vec![
        ("plain", &[0], plain, ""),
        ("slow", &[0], &slow, ""),
        ("rest", &[0], &rest, ""),
        ("after", &[0], "pump 0\nasked after the end: False", ""),
        ("exit", &[3], "pump 0\nlight 1", ""),
        ("exit slowly", &[3], "pump 0\nlight 1", ""),
        ("raise", &[1], "pump 0\nlight 1", "a bug in the program"),
        ("raise slowly", &[1], "pump 0\nlight 1", "a bug in the program"),
        ("stuck", &[101], "pump 0\nlight 1", "stuck for a tenth of a second"),
        ("panic", &[101], "pump 0\nlight 1", "index 7 is outside a list of 3"),
    ];
    if !windows() {
        // Ctrl+C: the motors first, then Python gets its KeyboardInterrupt
        all.push(("interrupt", &[], "pump 0\nlight 1", "KeyboardInterrupt"));
    }
    for (what, code, out, err) in all {
        let (s, o, e) = run(Command::new(&py).arg(here.join("host.py")).arg(&dir).arg(what));
        let good = (code.contains(&s) || code.is_empty() && s != 0) && o == format!("{begin}{out}") && e.contains(err);
        assert!(good, "python: `{what}` ended with {s}\n{o}\n{e}");
    }
    let (s, o, e) = run(Command::new(&py).arg(here.join("host.py")).arg(&dir).arg("blind"));
    assert!(s == 0 && o.starts_with("pump 0\nasked for 250: False\npower now 0\nno level\n"), "blind: {s}\n{o}\n{e}");
    // without the C code of the pump there is no shared library
    let (s, _, e) = run(dyno().arg("lib").arg(here.join("pump.dy")).arg("--shared").arg("-o").arg(dir.join("alone")));
    assert!(s == 3 && e.contains("no C code has them"), "{s}\n{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A name that is fine in Dyno can be a word of C or C++. The header is for both.
#[test]
fn keywords() {
    let words = [
        "alignas", "alignof", "and", "asm", "auto", "bitand", "bitor", "case", "catch", "char", "class", "compl", "constexpr", "decltype", "default", "delete",
        "do", "double", "explicit", "extern", "friend", "goto", "inline", "long", "mutable", "namespace", "new", "noexcept", "not", "nullptr", "operator", "or",
        "private", "protected", "public", "register", "restrict", "short", "signed", "sizeof", "static", "static_assert", "switch", "template", "this",
        "thread_local", "throw", "try", "typedef", "typeid", "typename", "union", "unsigned", "using", "virtual", "void", "volatile", "wchar_t", "xor",
    ];
    let dir = std::env::temp_dir().join(format!("dyno-keywords-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut program = String::from("type P = 0..=9\nextern fn delete()\nextern fn using(x: int) -> int\n");
    for (k, w) in words.iter().enumerate() {
        if !["delete", "using"].contains(w) {
            program += &format!("setting {w} = {k}\n"); // those two are functions here
        }
        program += &format!("motor fn motor{k}({w}: P)\n    when true\n    off 0\nexport fn ask{k}({w}: int) {{ motor{k}(P.clamp({w})) }}\n");
    }
    std::fs::write(dir.join("words.dy"), program + "export fn go() -> int {\n    delete()\n    using(1)\n}\n").unwrap();
    let (s, _, e) = run(dyno().arg("lib").arg(dir.join("words.dy")).arg("-o").arg(dir.join("words")));
    assert!(s == 0, "the library doesn't build\n{e}");
    std::fs::write(dir.join("host.c"), "#include \"words.h\"\nint main(void) { return words_dyno_set_explicit(3) != 0; }\n").unwrap();
    for (compiler, more) in [(cc(), &[][..]), (cxx(), &["-x", "c++", "-std=c++17"][..])] {
        let Ok(o) = Command::new(&compiler).args(more).arg("-fsyntax-only").arg(dir.join("host.c")).output() else {
            println!("no {compiler}, so the header wasn't tried with it");
            continue;
        };
        assert!(o.status.success(), "{compiler} doesn't take the header:\n{}", String::from_utf8_lossy(&o.stderr));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A point and a vector are three numbers on both sides, in C and in Python.
#[test]
fn places() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lib");
    let dir = std::env::temp_dir().join(format!("dyno-places-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (s, _, e) = run(dyno().arg("lib").arg(here.join("places.dy")).arg("-o").arg(dir.join("places")));
    assert!(s == 0, "the library doesn't build\n{e}");
    let want = "on the base: 0.30 0.00 0.30\nspeed: 0.15 0.00 0.10\n";
    for (compiler, more) in [(cc(), &[][..]), (cxx(), &["-x", "c++"][..])] {
        let exe = dir.join("host").with_extension(if windows() { "exe" } else { "" });
        let mut c = Command::new(&compiler);
        c.args(more).arg("-I").arg(&dir).arg(here.join("places.c")).arg("-L").arg(&dir).arg("-lplaces").arg("-o").arg(&exe);
        c.args(if windows() { &["-static", "-lwinmm"][..] } else { &["-lm", "-pthread"][..] });
        let Ok(o) = c.output() else {
            println!("no {compiler}, so the places weren't tried with it");
            continue;
        };
        assert!(o.status.success(), "{compiler} doesn't take the host:\n{}", String::from_utf8_lossy(&o.stderr));
        let (s, o, e) = start(&exe, "");
        assert!(s == 0 && o == format!("{want}no speed in no time, and nothing written: 7\nrange: 0.20"), "{compiler}: {s}\n{o}\n{e}");
    }
    if let Some(py) = python() {
        let (s, _, e) = run(dyno().arg("lib").arg(here.join("places.dy")).arg("--python").arg("-o").arg(dir.join("places")));
        assert!(s == 0, "the shared library doesn't build\n{e}");
        let (s, o, e) = run(Command::new(&py).arg(here.join("places.py")).arg(&dir));
        let rest = "no speed in no time: None\nrange: 0.20\ntwo numbers are no place: not enough values to unpack (expected 3, got 2)";
        assert!(s == 0 && o == format!("{want}{rest}"), "python: {s}\n{o}\n{e}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Python example has to keep working.
#[test]
fn python_example() {
    let Some(py) = python() else { return };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let dir = std::env::temp_dir().join(format!("dyno-egg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (s, _, e) = run(dyno().arg("lib").arg(root.join("gripper.dy")).arg(root.join("gripper_hw.c")).arg("--python").arg("-o").arg(dir.join("gripper")));
    assert!(s == 0, "the shared library doesn't build\n{e}");
    let (s, o, e) = run(Command::new(&py).arg("-u").arg(root.join("hold_egg.py")).env("PYTHONPATH", &dir));
    let want = "fingers: 4.0 N\nasked for 30 N: True\nthe guard opens\nfingers: 0.0 N\nstill holding: False\nasked again: False";
    assert!(s == 0 && o == want, "{s}\n{o}\n{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The example in examples/gripper.cpp has to keep working.
#[test]
fn example() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("dyno-gripper-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (s, _, e) = run(dyno().arg("lib").arg(root.join("examples/gripper.dy")).arg("-o").arg(dir.join("gripper")));
    assert!(s == 0, "the library doesn't build\n{e}");
    let exe = dir.join("gripper").with_extension(if windows() { "exe" } else { "bin" });
    let mut c = Command::new(cxx());
    c.arg("-std=c++17").arg(root.join("examples/gripper.cpp")).arg("-I").arg(&dir).arg("-L").arg(&dir).arg("-lgripper").arg("-o").arg(&exe);
    c.args(if windows() { &["-static", "-lwinmm"][..] } else { &["-lm", "-pthread"][..] });
    let Ok(o) = c.output() else {
        println!("no {}, so the example wasn't built", cxx());
        return;
    };
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let (s, o, e) = start(&exe, "");
    let want = "fingers: 4.0 N\nasked for 30 N: holding\nthe guard opens\nfingers: 0.0 N\nstill holding: no\nasked again: refused\nthe fingers feel 0.0 N";
    assert!(s == 0 && o == want, "{s}\n{o}\n{e}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nothing_to_export() {
    let dir = std::env::temp_dir().join(format!("dyno-nolib-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("plain.dy");
    std::fs::write(&file, "fn main() {}\n").unwrap();
    let (s, _, e) = run(dyno().arg("lib").arg(&file).arg("-o").arg(dir.join("plain")));
    assert!(s == 1 && e.contains("exports nothing"), "{s}\n{e}");
    assert!(!dir.join("plain.h").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
