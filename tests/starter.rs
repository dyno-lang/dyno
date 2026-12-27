//! `dyno hw`: the C file to start from. It has to build as it is, without a
//! warning, and with it no motor may run that a rule keeps off.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(c: &mut Command) -> (i32, String, String) {
    let o = c.output().unwrap();
    let s = |b: &[u8]| String::from_utf8_lossy(b).trim_end().to_string();
    (o.status.code().unwrap_or(-1), s(&o.stdout), s(&o.stderr))
}

fn dyno() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyno"))
}

fn room(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-starter-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn started(dir: &Path, program: &str) -> (PathBuf, PathBuf) {
    let (p, c) = (dir.join("it.dy"), dir.join("it_hw.c"));
    std::fs::write(&p, program).unwrap();
    let (code, out, err) = run(dyno().arg("hw").arg("it.dy").current_dir(dir));
    assert!(code == 0 && out.contains("dyno run it.dy it_hw.c"), "{code} {out}\n{err}");
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
    let (code, _, err) = run(Command::new(cc).args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-pedantic", "-c"]).arg(&c).arg("-o").arg(dir.join("it.o")));
    assert_eq!(code, 0, "{err}\n{}", std::fs::read_to_string(&c).unwrap());
    (p, c)
}

/// Everything that can cross to C, with settings and a function of the C library next to it.
const ALL: &str = "type P = 0..=9
type Pace = -1m/s..=1m/s
enum Leg { Left, Right }
frame Cam
frame Base
setting pace = 3
sensor fn near(leg: Leg) -> bool? fresh 1s
sensor fn dist(angle: rad) -> m? fresh 1s
sensor fn seen() -> point in Cam? fresh 1s
sensor fn mount() -> Cam to Base? fresh 1s
motor fn go(leg: Leg, v: Pace)
    when v == 0m/s || near(leg)
    off 0m/s
motor fn lamp(on: bool)
    when !on || dist(1rad) > 1m
    off false
motor fn pump(p: P)
    when true
    off 0
extern fn pow(a: float, b: float) -> float
fn main() {
    for l in Leg.all { print(go(l, 0.5m/s)) }
    print(lamp(true))
    print(seen() == none)
    print(mount() == none)
    pump(P.clamp(pace))
    print(pow(2.0, 3.0))
}
";

#[test]
fn no_reading_no_motor() {
    let dir = room("all");
    let (p, c) = started(&dir, ALL);
    let (code, out, err) = run(dyno().arg("run").arg(&p).arg(&c));
    // the lamp and the legs never run: only the pump has no rule
    assert_eq!((code, out.as_str()), (0, "go 0 0\nfalse\ngo 1 0\nfalse\nlamp off\nfalse\ntrue\ntrue\npump 3\n8.0\npump 0"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_has_to_answer() {
    let dir = room("answer");
    let (p, c) = started(&dir, "type P = 0..=9\nsensor fn closed() -> bool\nextern fn level(a: int) -> f32\nmotor fn go(p: P)\n    when p == 0 || closed()\n    off 0\nfn main() {\n    print(level(1))\n    let _ = go(3)\n}\n");
    let (code, _, err) = run(dyno().arg("run").arg(&p).arg(&c));
    assert!(code == 1 && err.contains("`level` has no code yet. Write it in it_hw.c"), "{code} {err}");
    // nobody is told that the lid is closed
    let text = std::fs::read_to_string(&c).unwrap();
    assert!(text.contains("not_written(\"closed\")"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stays() {
    let dir = room("stays");
    let (_, c) = started(&dir, ALL);
    std::fs::write(&c, "// mine\n").unwrap();
    let (code, _, err) = run(dyno().arg("hw").arg("it.dy").current_dir(&dir));
    assert!(code == 1 && err.contains("it_hw.c is there already"), "{code} {err}");
    assert_eq!(std::fs::read_to_string(&c).unwrap(), "// mine\n");
    // a program that needs none, and the way there from the usual mistake
    std::fs::write(dir.join("no.dy"), "fn main() { print(1) }\n").unwrap();
    let (code, _, err) = run(dyno().arg("hw").arg("no.dy").current_dir(&dir));
    assert!(code == 1 && err.contains("needs no C file") && !dir.join("no_hw.c").exists(), "{err}");
    let (code, _, err) = run(dyno().arg("run").arg("it.dy").current_dir(&dir));
    assert!(code == 3 && err.contains("`dyno hw it.dy` writes such a file"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
