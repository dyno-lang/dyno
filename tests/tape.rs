//! Records runs of tests/tape/cart.dy and plays them back. Each run ends in
//! another way, and some are played with a program that has changed.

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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tape")
}

fn room(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-tape-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The cart, built to write its runs down.
fn cart(dir: &Path) -> PathBuf {
    let exe = dir.join(if cfg!(windows) { "cart.exe" } else { "cart" });
    let (code, _, err) = run(dyno().arg("build").arg(here().join("cart.dy")).arg(here().join("cart.c")).arg("--record").arg("-o").arg(&exe));
    assert_eq!(code, 0, "{err}");
    exe
}

fn record(exe: &Path, how: &str, to: &Path) -> (i32, String, String) {
    let mut p = if let Ok(r) = std::env::var("RUN") { Command::new(r) } else { Command::new(exe) };
    if std::env::var("RUN").is_ok() {
        p.arg(exe);
    }
    run(p.env("HOW", how).env("DYNO_RECORD", to))
}

/// A run that is not meant to hang. Where the machine itself stands still for
/// a tenth of a second, the watcher takes the program for stuck: run it again.
fn record_through(exe: &Path, how: &str, to: &Path) -> (i32, String, String) {
    let mut r = record(exe, how, to);
    for _ in 0..4 {
        if !r.2.contains("stuck for a tenth of a second") {
            break;
        }
        r = record(exe, how, to);
    }
    r
}

fn replay(program: &Path, recording: &Path) -> (i32, String, String) {
    run(dyno().arg("replay").arg(program).arg(recording))
}

/// The cart's program with one piece of it changed.
fn changed(dir: &Path, name: &str, from: &str, to: &str) -> PathBuf {
    let text = std::fs::read_to_string(here().join("cart.dy")).unwrap();
    assert!(text.contains(from));
    let at = dir.join(name);
    std::fs::write(&at, text.replace(from, to)).unwrap();
    at
}

#[test]
fn same() {
    let dir = room("same");
    let exe = cart(&dir);
    for (how, code, ended) in [("3", 0, "the program came to its end"), ("2", 101, "with a panic")] {
        let rec = dir.join(format!("{how}.rec"));
        let (c, out, err) = record_through(&exe, how, &rec);
        assert_eq!(c, code, "{err}");
        let tape = std::fs::read_to_string(&rec).unwrap();
        assert!(tape.starts_with("dyno recording 1\nprogram cart.dy\nsensor range_ahead() -> m?\n"), "{tape}");
        assert!(tape.contains("\nmotor drive(Speed)\n") && tape.contains("\nextern trim(int, float) -> float\n"));
        // a point is three numbers, and the watcher's looks at the rules are there
        assert!(tape.contains("\ns seen = 1 0.001 -1.5 3.3333333333333337e-10\n") && tape.contains("\nx trim 1 0.5 = 0.6\n") && tape.contains("\nc "), "{tape}");
        let (c, again, said) = replay(&here().join("cart.dy"), &rec);
        assert_eq!((c, again.as_str()), (0, out.as_str()), "{said}");
        assert!(said.contains("the same run again: ") && said.ends_with(&format!("It ended as it did then: {ended}")), "{said}");
        if how == "2" {
            assert!(said.contains("panic at ") && err.contains("panic at "));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn changed_program() {
    let dir = room("changed");
    let exe = cart(&dir);
    let rec = dir.join("run.rec");
    assert_eq!(record_through(&exe, "3", &rec).0, 0);
    // a line that prints is still the same run
    let (c, out, said) = replay(&changed(&dir, "says.dy", "round += 1", "round += 1\n        print(\"round {round}\")"), &rec);
    assert!(c == 0 && out.contains("round 2\n") && said.contains("the same run again"), "{said}");
    let (c, _, said) = replay(&changed(&dir, "slower.dy", "far - 20cm", "far - 120cm"), &rec);
    assert_eq!(c, 1);
    assert!(said.contains("not the same run: ") && said.contains("the recorded run gave `drive` 1, and this program gives it 0."), "{said}");
    let (c, _, said) = replay(&changed(&dir, "shorter.dy", "let end = how()", "let end = how()\n        if round == 2 { return }"), &rec);
    assert_eq!(c, 1);
    // what the recorded run did next depends on the machine
    assert!(said.contains("not the same run: ") && said.ends_with(", and this program comes to its end"), "{said}");
    let (c, _, said) = replay(&changed(&dir, "longer.dy", "if end == 3 { break }", "if end == 4 { break }"), &rec);
    assert_eq!(c, 1);
    assert!(said.contains("not the same run: ") && said.ends_with(", and this program looks at the clock"), "{said}");
    let (c, _, said) = replay(&changed(&dir, "asks.dy", "trim(round, 0.5)", "trim(round + 1, 0.5)"), &rec);
    assert_eq!(c, 1);
    assert!(said.contains("the recorded run asked `trim` with 1, and this program asks it with 2"), "{said}");
    // a sensor that gives something else now: the numbers would mean something else
    let (c, _, said) = replay(&changed(&dir, "other.dy", "extern fn how() -> int", "extern fn how() -> i32"), &rec);
    assert_eq!(c, 1);
    assert!(said.contains("was made with another program: there it is `extern how() -> int`, and in "), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refused() {
    let dir = room("refused");
    let cart = here().join("cart.dy");
    let (c, _, said) = run(dyno().arg("test").arg(&cart).arg("--record"));
    assert!(c == 1 && said.contains("`--record` goes with `run` and `build`"), "{said}");
    let (c, _, said) = run(dyno().arg("build").arg(&cart).arg("--record").arg("--host-clock"));
    assert!(c == 1 && said.contains("--host-clock"), "{said}");
    let (c, _, said) = run(dyno().arg("replay").arg(&cart));
    assert!(c == 1 && said.contains("takes the program and one recording"), "{said}");
    let other = dir.join("notes.txt");
    std::fs::write(&other, "hello\n").unwrap();
    let (c, _, said) = replay(&cart, &other);
    assert!(c == 1 && said.contains("is not a recording that this dyno can read"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Runs that were stopped: stuck in C, by Ctrl+C, and killed outright.
#[cfg(unix)]
#[test]
fn stopped() {
    let dir = room("stopped");
    let exe = cart(&dir);
    let rec = dir.join("stuck.rec");
    for attempt in 0..=4 {
        let (c, _, err) = record(&exe, "1", &rec);
        assert!(c == 101 && err.contains("stuck for a tenth of a second"), "{err}");
        let tape = std::fs::read_to_string(&rec).unwrap();
        assert!(tape.contains("\nstop stuck ") && tape.ends_with("m drive 0\nend\n"), "{tape}");
        // Only after how() returns 1 is the cart meant to get stuck in hang().
        if tape.contains("\nx how = 1\n") || attempt == 4 {
            break;
        }
    }
    let (c, _, said) = replay(&here().join("cart.dy"), &rec);
    assert!(c == 0 && said.ends_with("it was stuck for a tenth of a second with a motor on, and `hang` had not come back"), "{said}");

    for (signal, last) in [("-INT", "\nstop outside "), ("-KILL", "")] {
        let mut attempt = 0;
        let (rec, tape) = loop {
            let rec = dir.join(format!("{signal}-{attempt}.rec"));
            let mut p = Command::new(&exe).env("HOW", "0").env("DYNO_RECORD", &rec).stderr(std::process::Stdio::piped()).spawn().unwrap();
            // a runner that is busy starts it late, so wait for what it has written
            for _ in 0..500 {
                std::thread::sleep(std::time::Duration::from_millis(20));
                if p.try_wait().unwrap().is_some() || std::fs::read_to_string(&rec).is_ok_and(|t| t.lines().count() > 250) {
                    break;
                }
            }
            let running = p.try_wait().unwrap().is_none();
            if running {
                assert!(Command::new("kill").arg(signal).arg(p.id().to_string()).status().unwrap().success());
            }
            let o = p.wait_with_output().unwrap();
            if attempt < 4 && String::from_utf8_lossy(&o.stderr).contains("stuck for a tenth of a second") {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(200 * attempt));
                continue;
            }
            assert!(running, "the cart ended before the signal: {}", String::from_utf8_lossy(&o.stderr));
            let tape = std::fs::read_to_string(&rec).unwrap();
            break (rec, tape);
        };
        assert!(tape.contains(last) && tape.lines().count() > 200, "{tape}");
        assert_eq!(tape.ends_with("m drive 0\nend\n"), signal == "-INT");
        let (c, _, said) = replay(&here().join("cart.dy"), &rec);
        let ended = if signal == "-INT" { "It ended as it did then: it was stopped from outside" } else { "The recording was cut off there" };
        assert!(c == 0 && said.contains("the same run again: ") && said.ends_with(ended), "{said}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A test gives the readings of a recorded run to its sensors.
#[test]
fn in_a_test() {
    let dir = room("test");
    let (c, out, said) = run(dyno().arg("test").arg(here().join("wall.dy")));
    assert!(c == 0 && out.ends_with("3 passed, 0 failed"), "{out}\n{said}");
    let text = std::fs::read_to_string(here().join("wall.dy")).unwrap();
    std::fs::copy(here().join("wall.rec"), dir.join("wall.rec")).unwrap();
    // the lid gives something else here than in the run
    let other = text.replace("sensor fn lid_closed() -> bool", "sensor fn lid_closed() -> int").replace("(lid_closed() && ", "(lid_closed() == 1 && ").replace("lid_closed() = true", "lid_closed() = 1").replace("lid_closed() = false", "lid_closed() = 0");
    std::fs::write(dir.join("other.dy"), other).unwrap();
    let (c, _, said) = run(dyno().arg("test").arg(dir.join("other.dy")));
    assert!(c == 1 && said.contains("was made with another program: there it is `sensor lid_closed() -> bool`, and here it is `sensor lid_closed() -> int`"), "{said}");
    std::fs::write(dir.join("lost.dy"), text.replace("wall.rec", "lost.rec")).unwrap();
    let (c, _, said) = run(dyno().arg("test").arg(dir.join("lost.dy")));
    assert!(c == 1 && said.contains("error[D064]: can't read the recording ") && said.contains("given recorded(\"lost.rec\")"), "{said}");
    // built to run, the program doesn't need the recording
    let (c, _, said) = run(dyno().arg("check").arg(dir.join("lost.dy")));
    assert_eq!(c, 0, "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A signal that comes while a part of the recording is written. The part is on
/// the recording once, and after a pause the program goes on as if nothing was.
#[test]
#[cfg(unix)]
fn signal_in_a_write() {
    use std::os::unix::process::ExitStatusExt;
    let dir = room("late");
    let exe = dir.join("late");
    let (code, _, err) = run(dyno().arg("build").arg(here().join("late.dy")).arg(here().join("late.c")).arg("--record").arg("-o").arg(&exe));
    assert_eq!(code, 0, "{err}");
    for name in ["QUIT", "TSTP"] {
        let rec = dir.join(format!("{name}.rec"));
        let p = Command::new(&exe).env("AT", name).env("DYNO_RECORD", &rec).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
        if name == "TSTP" {
            std::thread::sleep(std::time::Duration::from_millis(700));
            assert!(Command::new("kill").args(["-CONT", &p.id().to_string()]).status().unwrap().success());
        }
        let o = p.wait_with_output().unwrap();
        let (out, err) = (String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        match name {
            "TSTP" => assert!(o.status.success() && out == "saw 1770\n", "after the pause: {:?} {out}\n{err}", o.status),
            _ => assert_eq!(o.status.signal(), Some(3), "{out}\n{err}"),
        }
        let text = std::fs::read_to_string(&rec).unwrap();
        assert_eq!((text.matches("\nstop outside ").count(), text.matches("\nend\n").count()), (1, 1), "{name}");
        let (code, _, said) = replay(&here().join("late.dy"), &rec);
        assert!(code == 0 && said.contains("It ended as it did then: it was stopped from outside"), "{name}: {code}\n{said}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
