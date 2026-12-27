//! Signals that end or stop a program while a motor is on. The motor has to get
//! its `off` value first, whatever the C code around the program does with
//! signals. tests/signals has the programs.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const STUCK: &str = "stopped: a motor was on, and the program was stuck for a tenth of a second\n";

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/signals")
}

fn room(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-signals-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn dyno(args: &[&std::ffi::OsStr]) {
    let o = Command::new(env!("CARGO_BIN_EXE_dyno")).args(args).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

fn rover(dir: &Path) -> PathBuf {
    let exe = dir.join("rover");
    dyno(&["build".as_ref(), here().join("rover.dy").as_ref(), here().join("rover.c").as_ref(), "-o".as_ref(), exe.as_ref()]);
    exe
}

/// A program that runs, and the lines it has printed so far.
struct Run {
    child: Child,
    lines: Receiver<String>,
    out: Vec<String>,
}

impl Run {
    fn start(c: &mut Command) -> Run {
        // In a group of its own, as a program that a shell starts. In the group
        // of the tests a signal like Ctrl+Z may stop nothing.
        let mut child = c.process_group(0).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (send, lines) = channel();
        let from = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in from.lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Run { child, lines, out: vec![] }
    }

    /// Waits until the program has printed this line.
    fn until(&mut self, line: &str) {
        while self.out.last().map(String::as_str) != Some(line) {
            match self.lines.recv_timeout(Duration::from_secs(20)) {
                Ok(l) => self.out.push(l),
                Err(_) => {
                    let _ = self.child.kill();
                    panic!("`{line}` never came after {:?}", self.out);
                }
            }
        }
    }

    fn signal(&self, name: &str) {
        let pid = self.child.id().to_string();
        assert!(Command::new("kill").arg(format!("-{}", number(name))).arg(pid).status().unwrap().success());
    }

    /// `T` while the program is stopped, as after Ctrl+Z.
    fn state(&self) -> String {
        let o = Command::new("ps").args(["-o", "state=", "-p"]).arg(self.child.id().to_string()).output().unwrap();
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    }

    /// How the program ended, all it printed, and what it said on stderr.
    fn end(mut self) -> (ExitStatus, String, String) {
        let began = Instant::now();
        let status = loop {
            if let Some(s) = self.child.try_wait().unwrap() {
                break s;
            }
            if began.elapsed().as_secs() > 20 {
                let _ = self.child.kill();
                panic!("the program never ended after {:?}", self.out);
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        while let Ok(l) = self.lines.recv_timeout(Duration::from_secs(20)) {
            self.out.push(l);
        }
        let mut err = String::new();
        self.child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
        (status, self.out.join("\n"), err)
    }
}

/// The number of a signal on this system.
fn number(name: &str) -> i32 {
    let mac = cfg!(target_os = "macos");
    match name {
        "HUP" => 1,
        "INT" => 2,
        "QUIT" => 3,
        "TRAP" => 5,
        "USR1" => [10, 30][mac as usize],
        "USR2" => [12, 31][mac as usize],
        "PIPE" => 13,
        "ALRM" => 14,
        "TERM" => 15,
        "CONT" => [18, 19][mac as usize],
        "TSTP" => [20, 18][mac as usize],
        "TTIN" => 21,
        "TTOU" => 22,
        "XFSZ" => 25,
        "VTALRM" => 26,
        "PROF" => 27,
        "SYS" => [31, 12][mac as usize],
        _ => panic!("{name}"),
    }
}

/// Every signal that ends a program: the motor is off, and the program has ended
/// as that signal ends one.
#[test]
fn ends() {
    let dir = room("ends");
    let exe = rover(&dir);
    for name in ["INT", "TERM", "HUP", "QUIT", "PIPE", "ALRM", "USR1", "USR2", "VTALRM", "PROF", "XFSZ", "TRAP", "SYS"] {
        let mut p = Run::start(&mut Command::new(&exe));
        p.until("first: true");
        p.signal(name);
        let (status, out, err) = p.end();
        assert_eq!((status.signal(), out.as_str(), err.as_str()), (Some(number(name)), "drive 0.5\nfirst: true\ndrive 0", ""), "{name}");
    }
    // a handler that was there before the program started stays
    let mut p = Run::start(Command::new(&exe).env("HOW", "early"));
    p.until("first: true");
    p.signal("USR1");
    p.until("sdk: usr1");
    p.signal("TERM");
    let (status, out, _) = p.end();
    assert_eq!((status.signal(), out.as_str()), (Some(number("TERM")), "drive 0.5\nfirst: true\nsdk: usr1\ndrive 0"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ctrl+Z and the other signals that stop a program: the motor is off while it
/// is stopped, and the program goes on when it is continued.
#[test]
fn pauses() {
    let dir = room("pauses");
    let exe = rover(&dir);
    let stopped = |p: &Run| {
        let began = Instant::now();
        while !p.state().starts_with('T') {
            assert!(began.elapsed().as_secs() < 20, "the program was not stopped: {:?}", p.out);
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    for name in ["TSTP", "TTIN", "TTOU"] {
        let mut p = Run::start(&mut Command::new(&exe));
        p.until("first: true");
        p.signal(name);
        p.until("drive 0");
        stopped(&p);
        p.signal("CONT");
        let (status, out, err) = p.end();
        assert_eq!((status.code(), out.as_str(), err.as_str()), (Some(0), "drive 0.5\nfirst: true\ndrive 0\ndrive 0.3\non again: true\ndrive 0", ""), "{name}");
    }
    // The pause comes while the driver is busy with the 0.5. It finishes that
    // after the `off` value, so the `off` value is sent once more, and the
    // program hears that the motor is not on.
    let mut p = Run::start(Command::new(&exe).env("HOW", "inside"));
    p.until("drive 0");
    stopped(&p);
    p.signal("CONT");
    let (status, out, _) = p.end();
    assert_eq!((status.code(), out.as_str()), (Some(0), "drive 0\ndrive 0.5\ndrive 0\nfirst: false\ndrive 0.3\non again: true\ndrive 0"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// C code keeps every signal away from the thread of the program. The watcher
/// can't reach that thread, and does the work on another one.
#[test]
fn kept_away() {
    let dir = room("away");
    let exe = rover(&dir);
    // it hangs there, with the motor on
    let p = Run::start(Command::new(&exe).env("HOW", "hang"));
    let (status, out, err) = p.end();
    assert_eq!((status.code(), out.as_str(), err.as_str()), (Some(101), "drive 0.5\nfirst: true\ndrive 0", STUCK));
    // it goes on, a kill waits, and nothing lets the signals in again
    let p = Run::start(Command::new(&exe).env("HOW", "shut"));
    let (status, out, err) = p.end();
    assert_eq!((status.signal(), out.as_str(), err.as_str()), (Some(number("TERM")), "drive 0.5\nfirst: true\ndrive 0", ""));
    let _ = std::fs::remove_dir_all(&dir);
}

/// C code puts its own handlers on Ctrl+C and kill after the program started.
/// The motor is off before they run, and the program ends.
#[test]
fn own_handler() {
    let dir = room("own");
    let exe = rover(&dir);
    for name in ["INT", "TERM"] {
        let mut p = Run::start(Command::new(&exe).env("HOW", "own"));
        // the next look at the rules puts the handler of Dyno back
        p.until("sdk: its handler is not the first any more");
        p.signal(name);
        let (status, out, _) = p.end();
        let want = "drive 0.5\nfirst: true\nsdk: its handler is not the first any more\ndrive 0\nsdk: asked to end";
        assert_eq!((status.signal(), out.as_str()), (Some(number(name)), want), "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A library that is called from a thread which keeps signals away.
#[test]
fn library() {
    let dir = room("lib");
    dyno(&["lib".as_ref(), here().join("elbow.dy").as_ref(), "-o".as_ref(), dir.join("elbow").as_ref()]);
    let exe = dir.join("host");
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
    let o = Command::new(cc).arg("-I").arg(&dir).arg(here().join("host.c")).arg("-L").arg(&dir).args(["-lelbow", "-lm", "-pthread", "-o"]).arg(&exe).output().unwrap();
    assert!(o.status.success(), "the host doesn't build:\n{}", String::from_utf8_lossy(&o.stderr));

    let p = Run::start(Command::new(&exe).arg("stuck"));
    let (status, out, err) = p.end();
    assert_eq!((status.code(), out.as_str(), err.as_str()), (Some(101), "turn 0.5\nready\nturn 0", STUCK));
    // Ctrl+C and kill come to the first thread of the program
    for name in ["INT", "TERM", "QUIT"] {
        let mut p = Run::start(&mut Command::new(&exe));
        p.until("ready");
        p.signal(name);
        let (status, out, _) = p.end();
        assert_eq!((status.signal(), out.as_str()), (Some(number(name)), "turn 0.5\nready\nturn 0"), "{name}");
    }
    // the program has its own handler, set before the first call or after it
    for when in ["own", "late"] {
        let mut p = Run::start(Command::new(&exe).arg(when));
        p.until("ready");
        p.signal("INT");
        let (status, out, _) = p.end();
        assert_eq!((status.code(), out.as_str()), (Some(0), "turn 0.5\nready\nturn 0\nthe program heard it: 1, and ends in its own way"), "{when}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two libraries in one program, called from a thread that keeps signals away.
/// Whichever of them a signal comes to first, the motors of both are off.
#[test]
fn two_libraries() {
    let dir = room("two");
    let lib = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lib");
    for name in ["pump", "fan"] {
        dyno(&["lib".as_ref(), lib.join(name).with_extension("dy").as_ref(), "-o".as_ref(), dir.join(name).as_ref()]);
    }
    let exe = dir.join("two");
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
    let o = Command::new(cc).arg("-I").arg(&dir).arg(here().join("two.c")).arg("-L").arg(&dir).args(["-lpump", "-lfan", "-lm", "-pthread", "-o"]).arg(&exe).output().unwrap();
    assert!(o.status.success(), "the host doesn't build:\n{}", String::from_utf8_lossy(&o.stderr));
    // what happens, the signal that is sent, how the program ends, and what it prints at the end
    let all = [
        ("pump-stuck", "", Some(101), None, ""),
        ("fan-stuck", "", Some(101), None, ""),
        ("", "INT", None, Some(number("INT")), ""),
        ("", "QUIT", None, Some(number("QUIT")), ""),
        ("own", "INT", Some(0), None, "heard 1"),
    ];
    for (what, signal, code, by, last) in all {
        for order in [&[][..], &["fan"][..]] {
            let mut p = Run::start(Command::new(&exe).arg(what).args(order));
            p.until("ready");
            if !signal.is_empty() {
                p.signal(signal);
            }
            let (status, out, err) = p.end();
            // the two `off` values come in any order
            let mut got: Vec<&str> = out.lines().collect();
            let mut want = vec!["pump 50", "fan 5", "ready", "pump 0", "fan 0"];
            want.extend(Some(last).filter(|l| !l.is_empty()));
            got.sort();
            want.sort();
            let stuck = if what.ends_with("stuck") { STUCK } else { "" };
            assert_eq!((status.code(), status.signal(), got, err.as_str()), (code, by, want, stuck), "`{what}` {signal} {order:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A recording of a run that was ended by a signal, or paused, ends there.
#[test]
fn recorded() {
    let dir = room("rec");
    let tape = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tape");
    let exe = dir.join("cart");
    dyno(&["build".as_ref(), tape.join("cart.dy").as_ref(), tape.join("cart.c").as_ref(), "--record".as_ref(), "-o".as_ref(), exe.as_ref()]);
    for name in ["QUIT", "TSTP"] {
        let mut attempt = 0;
        let (rec, text) = loop {
            let rec = dir.join(format!("{name}-{attempt}.rec"));
            let mut p = Command::new(&exe).env("HOW", "0").env("DYNO_RECORD", &rec).process_group(0).stderr(Stdio::piped()).spawn().unwrap();
            // the cart runs for as long as it is left alone, unless the watcher stops it first
            let began = Instant::now();
            while std::fs::read_to_string(&rec).map_or(0, |t| t.lines().count()) < 300 && p.try_wait().unwrap().is_none() {
                assert!(began.elapsed().as_secs() < 20, "the cart writes nothing down");
                std::thread::sleep(Duration::from_millis(20));
            }
            let pid = p.id().to_string();
            let send = |name: &str| assert!(Command::new("kill").arg(format!("-{}", number(name))).arg(&pid).status().unwrap().success());
            let mut continued = false;
            let running = p.try_wait().unwrap().is_none();
            if running {
                send(name);
                if name == "TSTP" {
                    // it goes on after the pause, and nothing of that is written down
                    while !std::fs::read_to_string(&rec).unwrap().ends_with("\nend\n") {
                        assert!(began.elapsed().as_secs() < 20, "the recording has no end");
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    send("CONT");
                    std::thread::sleep(Duration::from_millis(200));
                    continued = p.try_wait().unwrap().is_none();
                    let _ = p.kill();
                }
            }
            let o = p.wait_with_output().unwrap();
            if attempt < 4 && String::from_utf8_lossy(&o.stderr).contains(STUCK) {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(200 * attempt));
                continue;
            }
            assert!(running, "the cart ended before the signal: {}", String::from_utf8_lossy(&o.stderr));
            if name == "TSTP" {
                assert!(continued);
            }
            let text = std::fs::read_to_string(&rec).unwrap();
            break (rec, text);
        };
        assert!(text.contains("\nstop outside ") && text.ends_with("m drive 0\nend\n") && text.lines().count() > 200, "{name}\n{text}");
        let o = Command::new(env!("CARGO_BIN_EXE_dyno")).arg("replay").arg(tape.join("cart.dy")).arg(&rec).output().unwrap();
        let said = String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success() && said.trim_end().ends_with("It ended as it did then: it was stopped from outside"), "{name}\n{said}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
