//! Starts programs with settings, as `name=value`. The built program and the
//! one that runs inside `dyno` have to take and refuse the same values with
//! the same words. A recording keeps what a run was started with, and a
//! library takes its settings from C.

use std::path::{Path, PathBuf};
use std::process::Command;

fn cc() -> String {
    std::env::var("CC").unwrap_or_else(|_| if cfg!(windows) { "gcc" } else { "cc" }.into())
}

fn windows() -> bool {
    cfg!(windows) || cc().contains("mingw")
}

fn run(c: &mut Command) -> (i32, String, String) {
    let o = c.output().unwrap();
    let s = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n").trim_end().to_string();
    (o.status.code().unwrap_or(-1), s(&o.stdout), s(&o.stderr))
}

fn dyno() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyno"))
}

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/settings")
}

fn room(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn built(dir: &Path, name: &str, more: &[&str]) -> PathBuf {
    let exe = dir.join(name).with_extension(if windows() { "exe" } else { "" });
    let mut d = dyno();
    d.arg("build").arg(here().join(format!("{name}.dy")));
    if !more.contains(&"--record") {
        d.arg("--release");
    }
    let (code, _, err) = run(d.args(more).arg("-o").arg(&exe));
    assert_eq!(code, 0, "{err}");
    exe
}

fn start(exe: &Path, given: &[&str]) -> Command {
    let mut p = if let Ok(r) = std::env::var("RUN") { Command::new(r) } else { Command::new(exe) };
    if std::env::var("RUN").is_ok() {
        p.arg(exe);
    }
    p.args(given);
    p
}

const LIST: &str = "  speed=0.2rad/s\n  other=192.168.1.20\n  rounds=3\n  gain=1.5\n  dry=false\n  reach=40cm\n  small=7";

#[test]
fn values() {
    let dir = room("values");
    let exe = built(&dir, "plain", &[]);
    let nothing = "speed 0.2 rad/s, other 192.168.1.20, rounds 3, gain 1.5, dry false, reach 0.4 m, small 7";
    let unknown = |name: &str| format!("`{name}` is not a setting of this program. It has these, each with what it is when nothing is said:\n{LIST}");
    let all: Vec<(Vec<&str>, i32, String, String)> = vec![
        (vec![], 0, nothing.into(), String::new()),
        (
            vec!["speed=-0.3rad/s", "other=robot.local", "rounds=-12", "gain=-2e-1", "dry=true", "reach=1.5m", "small=255"],
            0,
            "speed -0.3 rad/s, other robot.local, rounds -12, gain -0.2, dry true, reach 1.5 m, small 255".into(),
            String::new(),
        ),
        // the unit is the user's choice, as it is in a program
        (vec!["speed=10deg/s", "reach=3ft"], 0, nothing.replace("0.2 rad/s", "0.17453292519943295 rad/s").replace("0.4 m", "0.9144000000000001 m"), String::new()),
        (vec!["other=", "gain=3"], 0, nothing.replace("192.168.1.20", "").replace("1.5", "3.0"), String::new()),
        (vec!["other=a=b c"], 0, nothing.replace("192.168.1.20", "a=b c"), String::new()),
        // the last one counts
        (vec!["rounds=1", "rounds=2"], 0, nothing.replace("rounds 3", "rounds 2"), String::new()),
        (vec!["speed=0.5rad/s"], 2, String::new(), "speed=0.5rad/s: it is outside `Speed`, which goes from -0.3 rad/s to 0.3 rad/s".into()),
        (vec!["speed=3rev/min"], 2, String::new(), "speed=3rev/min: it is outside `Speed`, which goes from -0.3 rad/s to 0.3 rad/s".into()),
        (vec!["speed=0.2"], 2, String::new(), "speed=0.2: it needs its unit, as in `speed=0.2rad/s`".into()),
        (vec!["speed=0.2m"], 2, String::new(), "speed=0.2m: it measures something else than `speed`, which is written as in `speed=0.2rad/s`".into()),
        (vec!["reach=2m^2"], 2, String::new(), "reach=2m^2: it measures something else than `reach`, which is written as in `reach=40cm`".into()),
        (vec!["speed=0.2radd/s"], 2, String::new(), "speed=0.2radd/s: there is no unit `radd`".into()),
        (vec!["speed=fast"], 2, String::new(), "speed=fast: `speed` is a measurement, as in `speed=0.2rad/s`".into()),
        (vec!["rounds=1.5"], 2, String::new(), "rounds=1.5: `rounds` is a whole number, as in `rounds=3`".into()),
        (vec!["rounds=99999999999999999999"], 2, String::new(), "rounds=99999999999999999999: it is too large for `rounds`, which is `int`".into()),
        (vec!["small=256"], 2, String::new(), "small=256: it is too large for `small`, which is `u8`".into()),
        (vec!["small=-1"], 2, String::new(), "small=-1: it is too large for `small`, which is `u8`".into()),
        (vec!["dry=yes"], 2, String::new(), "dry=yes: `dry` is `true` or `false`".into()),
        (vec!["gain=abc"], 2, String::new(), "gain=abc: `gain` is a number, as in `gain=1.5`".into()),
        (vec!["gain=1e400"], 2, String::new(), "gain=1e400: `gain` is a number, as in `gain=1.5`".into()),
        // one good value doesn't let the program start with a bad one
        (vec!["rounds=5", "sped=1"], 2, String::new(), unknown("sped")),
        (vec!["help"], 2, String::new(), unknown("help")),
    ];
    for (given, code, out, err) in all {
        let got = run(&mut start(&exe, &given));
        assert_eq!(got, (code, out, err), "the built program with {given:?}");
        let inside = run(dyno().arg("run").arg("--direct").arg(here().join("plain.dy")).arg("--").args(&given));
        assert_eq!(inside, got, "run inside dyno with {given:?}");
    }
    // `dyno run` passes on what comes after `--`
    let (code, out, _) = run(dyno().arg("run").arg(here().join("plain.dy")).args(["--", "rounds=8"]));
    assert_eq!((code, out), (0, nothing.replace("rounds 3", "rounds 8")));
    let (code, _, err) = run(dyno().arg("check").arg(here().join("plain.dy")).args(["--", "rounds=8"]));
    assert_eq!(code, 1);
    assert!(err.contains("is given to the program that `dyno run` starts"), "{err}");
}

/// A recording is played with the settings of its run, and says so when the
/// program doesn't take them any more.
#[test]
fn recorded() {
    let dir = room("recorded");
    let arm = here().join("arm.c");
    let exe = built(&dir, "arm", &[arm.to_str().unwrap(), "--record"]);
    let rec = dir.join("run.rec");
    let (code, out, err) = run(start(&exe, &["speed=0.25rad/s", "name=left", "rounds=2"]).env("DYNO_RECORD", &rec));
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "turn 0.25\nleft 0: true\nturn 0.25\nleft 1: true\nturn 0.00");
    let text = std::fs::read_to_string(&rec).unwrap();
    assert!(text.contains("setting speed 0.25rad/s\nsetting name left\nsetting rounds 2\n"), "{text}");

    let (code, out, err) = run(dyno().arg("replay").arg(here().join("arm.dy")).arg(&rec));
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "left 0: true\nleft 1: true");
    assert!(err.contains("the same run again"), "{err}");

    // a test that plays the recording starts with what that run was started with
    let test = "\ntest \"as it was started\" {\n    given recorded(\"run.rec\")\n    assert speed == 0.25rad/s && name == \"left\" && rounds == 2\n    assert step()\n    assert sent(turn) == 0.25rad/s\n}\n";
    let arm = std::fs::read_to_string(here().join("arm.dy")).unwrap();
    let played = dir.join("played.dy");
    std::fs::write(&played, format!("{arm}{test}")).unwrap();
    let (code, out, err) = run(dyno().arg("test").arg(&played));
    assert_eq!(code, 0, "{out}{err}");
    std::fs::write(&played, format!("{}{test}", arm.replace("type Speed = -0.3rad/s..=0.3rad/s", "type Speed = -0.2rad/s..=0.2rad/s"))).unwrap();
    let (code, _, err) = run(dyno().arg("test").arg(&played));
    assert_eq!(code, 1);
    assert!(err.contains("error[D064]") && err.contains("was made with `speed=0.25rad/s`, and the program doesn't take that: it is outside `Speed`"), "{err}");

    // the program has changed, and no longer goes that fast
    let changed = dir.join("arm.dy");
    std::fs::write(&changed, std::fs::read_to_string(here().join("arm.dy")).unwrap().replace("type Speed = -0.3rad/s..=0.3rad/s", "type Speed = -0.2rad/s..=0.2rad/s")).unwrap();
    let (code, _, err) = run(dyno().arg("replay").arg(&changed).arg(&rec));
    assert_eq!(code, 1);
    assert!(err.contains("the recording was made with `speed=0.25rad/s`, and the program doesn't take that: it is outside `Speed`"), "{err}");
}

/// The program around a library gives the settings as values of C.
#[test]
fn library() {
    let dir = room("library");
    let (code, _, err) = run(dyno().arg("lib").arg(here().join("arm.dy")).arg("-o").arg(dir.join("arm")));
    assert_eq!(code, 0, "{err}");
    let exe = dir.join("host").with_extension(if windows() { "exe" } else { "" });
    let mut c = Command::new(cc());
    c.arg("-I").arg(&dir).arg(here().join("host.c")).arg(here().join("arm.c")).arg("-L").arg(&dir).arg("-larm").arg("-o").arg(&exe);
    c.args(if windows() { &["-static", "-lwinmm"][..] } else { &["-lm", "-pthread"][..] });
    let (code, _, err) = run(&mut c);
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = run(&mut start(&exe, &[]));
    assert_eq!(code, 0, "{err}");
    let want = "speed 0.5: the value for `speed` is outside `Speed`, which goes from -0.3 rad/s to 0.3 rad/s
speed nan: `speed` got a value that is no number
speed -0.1: taken
rounds 9: taken
name: taken
turn -0.10
step: 1
rounds: 9
turn 0.00";
    assert_eq!(out, want);
    let header = std::fs::read_to_string(dir.join("arm.h")).unwrap();
    assert!(header.contains("const char *arm_dyno_set_speed(double speed /* rad/s */);"), "{header}");
}

fn python() -> Option<String> {
    let all = [std::env::var("PYTHON").unwrap_or_default(), "python3".into(), "python".into()];
    all.into_iter().find(|p| !p.is_empty() && Command::new(p).args(["-c", "import ctypes"]).output().is_ok_and(|o| o.status.success()))
}

/// And Python gives them by name.
#[test]
fn from_python() {
    let Some(py) = python() else {
        assert!(std::env::var("CI").is_err(), "no python here");
        return;
    };
    let dir = room("python");
    let (code, _, err) = run(dyno().arg("lib").arg(here().join("arm.dy")).arg(here().join("arm.c")).arg("--python").arg("-o").arg(dir.join("arm")));
    assert_eq!(code, 0, "{err}");
    let (code, out, err) = run(Command::new(py).arg(here().join("host.py")).arg(&dir));
    assert_eq!(code, 0, "{err}");
    let want = "{'speed': 0.5} -> the value for `speed` is outside `Speed`, which goes from -0.3 rad/s to 0.3 rad/s
{'speed': 'fast'} -> `speed` is a number
{'speed': nan} -> `speed` got a value that is no number
{'sped': 1} -> `sped` is not a setting of this program. It has: speed, name, rounds
{'rounds': 256} -> `rounds` is a whole number from 0 to 255
{'rounds': 1.5} -> `rounds` is a whole number
{'name': 7} -> `name` is a text
step True rounds 9";
    // what C prints comes when its own buffer is written
    let said: Vec<&str> = out.lines().filter(|l| !l.starts_with("turn ")).collect();
    assert_eq!(said.join("\n"), want);
    assert!(out.contains("turn -0.10"), "{out}");
}
