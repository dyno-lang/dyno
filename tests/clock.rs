//! tests/clock/loop.dy with the time from C, as on a microcontroller, and a
//! clock that does not count as it should.

use std::path::Path;
use std::process::Command;

fn run(c: &mut Command) -> (i32, String, String) {
    let o = c.output().unwrap();
    let s = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n").trim_end().to_string();
    (o.status.code().unwrap_or(-1), s(&o.stdout), s(&o.stderr))
}

#[test]
fn goes_back() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/clock");
    let dir = std::env::temp_dir().join(format!("dyno-clock-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(if cfg!(windows) { "loop.exe" } else { "loop" });
    let mut build = Command::new(env!("CARGO_BIN_EXE_dyno"));
    let (code, _, err) = run(build.arg("build").arg(here.join("loop.dy")).arg(here.join("clock.c")).arg("--host-clock").arg("-o").arg(&exe));
    assert_eq!(code, 0, "{err}");
    let with = |clock: &str| {
        let mut p = if let Ok(r) = std::env::var("RUN") { Command::new(r) } else { Command::new(&exe) };
        if std::env::var("RUN").is_ok() {
            p.arg(&exe);
        }
        run(p.env("CLOCK", clock))
    };
    let whole = "drive 0.5\n100 rounds\ndrive 0";
    assert_eq!(with("good"), (0, whole.to_string(), String::new()));
    // less than a millisecond back is no time at all
    assert_eq!(with("unsure"), (0, whole.to_string(), String::new()));
    // a counter that starts again from zero: the motor is off, and the program says why
    let (code, out, err) = with("wraps");
    assert_eq!((code, out.as_str()), (101, "drive 0.5\ndrive 0"), "{err}");
    assert!(err.contains("the clock went back"), "{err}");
    for bad in ["nan", "infinite"] {
        let (code, out, err) = with(bad);
        assert_eq!((code, out.as_str()), (101, "drive 0.5\ndrive 0"), "{bad}: {err}");
        assert!(err.contains("the clock gave no finite time"), "{err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
