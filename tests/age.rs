//! A reading that is older than the call that fetched it: the C code of the
//! sensor says so, and a recording keeps it.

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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/age")
}

fn room(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-age-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["far.dy", "far.c"] {
        std::fs::copy(here().join(f), dir.join(f)).unwrap();
    }
    dir
}

const RAN: &str = "some(2 m)
true
some(2 m)
true
none";

#[test]
fn driver() {
    let dir = room("driver");
    let (code, out, err) = run(dyno().current_dir(&dir).args(["run", "far.dy", "far.c"]));
    assert_eq!((code, out.as_str()), (0, RAN), "{err}");
}

/// The age is in the recording, so the run is the same one again, and a test
/// that plays the recording gets readings that are as old.
#[test]
fn recorded() {
    let dir = room("recorded");
    let (code, out, err) = run(dyno().current_dir(&dir).env("DYNO_RECORD", "far.rec").args(["run", "far.dy", "far.c", "--record"]));
    assert_eq!((code, out.as_str()), (0, RAN), "{err}");
    let tape = std::fs::read_to_string(dir.join("far.rec")).unwrap();
    let ages: Vec<&str> = tape.lines().filter(|l| l.starts_with("age ")).collect();
    assert_eq!(ages, ["age 0.2", "age 0.7", "age 0.7"], "{tape}");

    let (code, out, err) = run(dyno().current_dir(&dir).args(["replay", "far.dy", "far.rec"]));
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.starts_with(RAN) && err.contains("the same run again"), "{out}\n{err}");

    let (code, out, err) = run(dyno().current_dir(&dir).args(["test", "far.dy"]));
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("1 passed, 0 failed"), "{out}\n{err}");
}

/// A library has the call under its own name.
#[test]
fn header() {
    let dir = room("header");
    let (code, _, err) = run(dyno().current_dir(&dir).args(["lib", "far.dy", "-o", "far"]));
    assert_eq!(code, 0, "{err}");
    let header = std::fs::read_to_string(dir.join("far.h")).unwrap();
    assert!(header.contains("void far_dyno_taken(double seconds_ago);"), "{header}");
}
