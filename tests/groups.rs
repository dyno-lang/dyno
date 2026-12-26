//! A group, `motor fn speed(j: Joint, v: Speed)`, where it meets what is
//! outside the program: one function in C, and one name each in a recording.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(c: &mut Command) -> (i32, String, String) {
    let o = c.output().unwrap();
    let s = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n").trim_end().to_string();
    (o.status.code().unwrap_or(-1), s(&o.stdout), s(&o.stderr))
}

fn dyno() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyno"))
}

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/groups")
}

fn room(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-groups-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const RAN: &str = "joint 0 gets 0.10
true
joint 1 gets -0.20
true some(0.1 rad)
joint 2 gets 0.00
false some(2 rad)
joint 3 gets 0.00
false none
-0.2 rad/s
joint 0 gets 0.00
joint 1 gets 0.00";

/// The header of a library has the group once, with the number of each case.
#[test]
fn header() {
    let dir = room("header");
    let (code, _, err) = run(dyno().arg("lib").arg(here().join("arm.dy")).arg("-o").arg(dir.join("arm")));
    assert_eq!(code, 0, "{err}");
    let header = std::fs::read_to_string(dir.join("arm.h")).unwrap();
    let theirs = header.split("Write them in your program.\n").nth(1).unwrap_or("").split("\n\n").next().unwrap_or("");
    let want = "bool angle(int j /* 0 Pan, 1 Shoulder, 2 Elbow, 3 Tilt */, double *out /* rad */);
void speed(int j /* 0 Pan, 1 Shoulder, 2 Elbow, 3 Tilt */, double v /* rad/s */);";
    assert_eq!(theirs, want, "{header}");
}

/// A recording has each one of a group by its own name, and plays the same.
#[test]
fn recorded() {
    let dir = room("recorded");
    let exe = dir.join(if cfg!(windows) { "arm.exe" } else { "arm" });
    let (code, _, err) = run(dyno().arg("build").arg(here().join("arm.dy")).arg(here().join("arm.c")).arg("--record").arg("-o").arg(&exe));
    assert_eq!(code, 0, "{err}");
    let rec = dir.join("run.rec");
    let mut p = if let Ok(r) = std::env::var("RUN") { Command::new(r) } else { Command::new(&exe) };
    if std::env::var("RUN").is_ok() {
        p.arg(&exe);
    }
    let (code, out, err) = run(p.env("DYNO_RECORD", &rec));
    assert_eq!((code, out.as_str()), (0, RAN), "{err}");
    let text = std::fs::read_to_string(&rec).unwrap();
    for line in ["motor speed_pan(Speed)", "motor speed_tilt(Speed)", "sensor angle_elbow() -> rad?", "m speed_shoulder -0.2", "s angle_tilt = 0"] {
        assert!(text.lines().any(|l| l == line), "no `{line}` in\n{text}");
    }
    let (code, out, err) = run(dyno().arg("replay").arg(here().join("arm.dy")).arg(&rec));
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, RAN.lines().filter(|l| !l.starts_with("joint ")).collect::<Vec<_>>().join("\n"));
    assert!(err.contains("the same run again"), "{err}");
}

/// Built without a recording it is the same program.
#[test]
fn runs() {
    let (code, out, err) = run(dyno().arg("run").arg(here().join("arm.dy")).arg(here().join("arm.c")));
    assert_eq!((code, out.as_str()), (0, RAN), "{err}");
}
