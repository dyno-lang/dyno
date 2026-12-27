//! The servo drivers in drivers/, against the stand-in that comes with them
//! (drivers/standin.py) at the other end of a pseudo-terminal. No servo was
//! ever at that end. tests/drivers has the programs.
#![cfg(unix)]

use std::f64::consts::TAU;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::OnceLock;
use std::time::Duration;

/// One family of servos: the middle of its turn in steps, and the steps in a
/// radian. These are written down here a second time, on purpose.
struct Family {
    name: &'static str,
    middle: f64,
    per_rad: f64,
    /// a mode in which a servo doesn't go to a place
    other_mode: &'static str,
}

const STS: Family = Family { name: "sts", middle: 2048.0, per_rad: 4096.0 / TAU, other_mode: "1" };
const DXL: Family = Family { name: "dxl", middle: 2048.0, per_rad: 4096.0 / TAU, other_mode: "4" };
const LX: Family = Family { name: "lx", middle: 500.0, per_rad: 1000.0 / (TAU * 240.0 / 360.0), other_mode: "1" };

/// What the README promises, in seconds and radians.
const OLD: f64 = 0.050;
const LEAD: f64 = 0.10;
const STOP: f64 = 0.050;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn python() -> Option<&'static str> {
    static FOUND: OnceLock<Option<&'static str>> = OnceLock::new();
    *FOUND.get_or_init(|| {
        // the drivers use termios, which a compiler for Windows doesn't have
        if std::env::var("CC").unwrap_or_default().contains("mingw") {
            return None;
        }
        let works = |p: &&str| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success());
        let found = ["python3", "python"].into_iter().find(works);
        if found.is_none() {
            println!("no Python for the stand-in, so the drivers were not tried");
        }
        found
    })
}

/// A folder with, for one family, `probe` and `joint`: tests/drivers/probe.c and
/// joint.dy, each built with the driver.
fn built(f: &Family) -> PathBuf {
    static DIRS: OnceLock<std::sync::Mutex<Vec<(&'static str, PathBuf)>>> = OnceLock::new();
    let mut dirs = DIRS.get_or_init(Default::default).lock().unwrap();
    if let Some((_, dir)) = dirs.iter().find(|(name, _)| *name == f.name) {
        return dir.clone();
    }
    let here = root().join("tests/drivers");
    let dir = std::env::temp_dir().join(format!("dyno-drivers-{}-{}", f.name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let hw = here.join(format!("joint_{}.c", f.name));
    let driver = root().join(format!("drivers/{}.c", f.name));
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
    let o = Command::new(cc).args(["-std=gnu11", "-Wall", "-Wextra", "-Werror"]).arg(here.join("probe.c")).arg(&hw).arg(&driver).arg("-o").arg(dir.join("probe")).args(["-lm", "-pthread"]).output().unwrap();
    assert!(o.status.success(), "the driver doesn't build:\n{}", String::from_utf8_lossy(&o.stderr));
    let o = Command::new(env!("CARGO_BIN_EXE_dyno")).arg("build").arg(here.join("joint.dy")).arg(&hw).arg(&driver).arg("-o").arg(dir.join("joint")).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    dirs.push((f.name, dir.clone()));
    dir
}

/// The stand-in while it runs.
struct StandIn {
    child: Child,
    port: String,
    rest: Receiver<String>,
}

impl StandIn {
    fn start(f: &Family, python: &str, args: &[&str]) -> StandIn {
        let mut child = Command::new(python).arg(root().join("drivers/standin.py")).arg(f.name).args(["--ids", "1"]).args(args).stdout(Stdio::piped()).spawn().unwrap();
        let mut said = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        said.read_line(&mut line).unwrap();
        let port = line.trim().strip_prefix("port ").unwrap_or_else(|| panic!("the stand-in said `{line}`")).to_string();
        // it prints more than a pipe holds, so somebody has to read along
        let (send, rest) = channel();
        std::thread::spawn(move || {
            let mut all = String::new();
            let _ = said.read_to_string(&mut all);
            let _ = send.send(all);
        });
        StandIn { child, port, rest }
    }

    /// Ends it, and gives what it saw.
    fn end(mut self) -> Log {
        std::thread::sleep(Duration::from_millis(300)); // the servo comes to rest
        assert!(Command::new("kill").arg("-TERM").arg(self.child.id().to_string()).status().unwrap().success());
        let text = self.rest.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| {
            let _ = self.child.kill();
            panic!("the stand-in never ended")
        });
        let _ = self.child.wait();
        Log::read(text)
    }
}

// a test that fails on the way must not leave it running
impl Drop for StandIn {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A place the servo was sent to, when, and where it was at that moment.
struct Goal {
    t: f64,
    goal: f64,
    at: f64,
}

/// What the stand-in printed.
struct Log {
    text: String,
    /// the time on the clock of its first packet, which is 0 for every other time here
    clock: f64,
    goals: Vec<Goal>,
    quiet: Option<f64>,
    bad: Option<f64>,
    ended_at: f64,
    power: bool,
    answers: usize,
    refused: usize,
}

impl Log {
    fn read(text: String) -> Log {
        let mut log = Log { clock: 0.0, goals: vec![], quiet: None, bad: None, ended_at: 0.0, power: false, answers: 0, refused: 0, text: String::new() };
        let number = |s: &str| s.trim_matches(|c: char| !c.is_ascii_digit() && c != '.' && c != '-').parse::<f64>().unwrap_or_else(|_| panic!("`{s}` in\n{text}"));
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words[..] {
                [_, "the", "first", "packet,", "at", clock, ..] => log.clock = number(clock),
                [t, "servo", "1", "goal", goal, "(it", "is", "at", at] => log.goals.push(Goal { t: number(t), goal: number(goal), at: number(at) }),
                [t, "quiet", ..] => log.quiet = Some(number(t)),
                [t, "spoiled", "answers", ..] => log.bad = Some(number(t)),
                ["servo", "1", "ended", "at", at, "goal", _, "power", power, answers, "answers"] => {
                    log.ended_at = number(at);
                    log.power = power == "on,";
                    log.answers = number(answers) as usize;
                }
                ["refused", n, "packets"] => log.refused = number(n) as usize,
                _ => {}
            }
        }
        log.text = text;
        log
    }
}

/// What tests/drivers/probe.c printed.
struct Probe {
    text: String,
    /// was there a reading at the first call
    first: bool,
    /// every reading: the time on the clock, and the angle in radians
    angles: Vec<(f64, f64)>,
    /// when the call that stopped the motor came back, on the clock, and how long it took
    stopped: Option<(f64, f64)>,
    /// the longest call that asked for the angle, in seconds
    longest: f64,
}

fn probe(f: &Family, port: &str, args: &[&str]) -> Probe {
    let o = Command::new(built(f).join("probe")).args(args).env(format!("{}_PORT", f.name.to_uppercase()), port).output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(o.status.success() && o.stderr.is_empty(), "the probe said\n{text}{}", String::from_utf8_lossy(&o.stderr));
    let mut p = Probe { first: false, angles: vec![], stopped: None, longest: 0.0, text: String::new() };
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            ["first", what, ..] => p.first = what == "angle",
            [clock, "angle", angle] => p.angles.push((clock.parse().unwrap(), angle.parse().unwrap())),
            [clock, "stopped,", "which", "took", ms, "ms"] => p.stopped = Some((clock.parse().unwrap(), ms.parse::<f64>().unwrap() / 1e3)),
            ["the", "longest", "look", "took", ms, "ms"] => p.longest = ms.parse::<f64>().unwrap() / 1e3,
            _ => {}
        }
    }
    p.text = text;
    p
}

/// These tests run by the real clock, next to whatever else the machine does.
/// One that fails gets a second try before it counts.
fn twice(what: &str, try_it: impl Fn() -> Result<(), String>) {
    if let Err(first) = try_it() {
        println!("{what}, a second try, because {first}");
        if let Err(second) = try_it() {
            panic!("{what}: {second}");
        }
    }
}

macro_rules! check {
    ($ok:expr, $($why:tt)*) => {
        if !$ok {
            return Err(format!($($why)*));
        }
    };
}

/// Steps a second that the servo was sent on with, between two moments.
fn rate(log: &Log, from: f64, to: f64) -> Option<f64> {
    let first = log.goals.iter().find(|g| g.t >= from)?;
    let last = log.goals.iter().rev().find(|g| g.t <= to)?;
    (last.t > first.t).then(|| (last.goal - first.goal) / (last.t - first.t))
}

/// The servo comes to rest at the last place it was sent, and that was ahead
/// of where it was by no more than the lead.
fn comes_to_rest(f: &Family, log: &Log) -> Result<(), String> {
    check!(log.goals.len() > 10, "it was hardly sent anywhere:\n{}", log.text);
    at_last_goal(f, log)
}

fn at_last_goal(f: &Family, log: &Log) -> Result<(), String> {
    let last = log.goals.last().ok_or("it was not sent anywhere")?;
    check!((0.0..LEAD * f.per_rad + 1.0).contains(&(last.goal - last.at)), "the last place is not a little ahead of the servo:\n{}", log.text);
    check!((log.ended_at - last.goal).abs() < 1.5, "the servo ended somewhere else:\n{}", log.text);
    Ok(())
}

/// A place is read, every reading is given once, and nothing is sent to a
/// servo that is only asked.
fn reads(f: &Family) {
    let Some(python) = python() else { return };
    twice("reads", || {
        let at = f.middle + (0.4 * f.per_rad).round();
        let s = StandIn::start(f, python, &["--at", &at.to_string()]);
        let p = probe(f, &s.port, &["look", "0.4"]);
        let log = s.end();
        let want = (at - f.middle) / f.per_rad;
        check!(p.first, "no reading at the first call:\n{}", p.text);
        check!(p.angles.len() >= 15, "few readings:\n{}", p.text);
        check!(p.angles.iter().all(|(_, a)| (a - want).abs() < 1e-4), "not {want} rad:\n{}", p.text);
        check!(p.angles.len() <= log.answers, "{} readings from {} answers", p.angles.len(), log.answers);
        check!(p.longest < 0.005, "a call took {} s", p.longest);
        check!(log.goals.is_empty() && !log.power && log.refused == 0, "the stand-in saw\n{}", log.text);
        Ok(())
    });
}

/// A speed moves the place the servo is sent to at that rate, and the `off`
/// value stops that.
fn turns(f: &Family, standin: &[&str]) {
    let Some(python) = python() else { return };
    for attempt in 0..=4 {
        let s = StandIn::start(f, python, standin);
        let p = probe(f, &s.port, &["turn", "0.5", "0.7"]);
        let log = s.end();
        assert!(log.refused == 0 && log.power, "the stand-in saw\n{}", log.text);
        // once the call that stops it has come back, the place doesn't move any more
        let (stopped, took) = p.stopped.expect("the probe didn't stop it");
        assert!(took < STOP + 0.01, "the stop took {took} s");
        let after = log.goals.iter().filter(|g| g.t > stopped - log.clock + 0.002).count();
        assert!(after == 0, "sent on {after} times after the stop:\n{}\n{}", p.text, log.text);
        assert!(p.longest < 0.005, "a call took {} s", p.longest);
        at_last_goal(f, &log).unwrap();
        let (first, last) = (p.angles.first().expect("no readings"), p.angles.last().unwrap());
        assert!(first.1.abs() < 1e-4, "the readings:\n{}", p.text);

        // The bus counts at most 50 ms towards a turn in one round. A longer
        // gap on the stand-in's clock spoils the measurement of the speed.
        let gap = log.goals.windows(2).any(|g| g[0].t < 0.6 && g[1].t > 0.1 && g[1].t - g[0].t > OLD);
        // Sometimes even the last reading came well before the stop.
        if attempt < 4 && gap && stopped - last.0 > OLD {
            continue;
        }
        // the readings follow the servo, and the last ones say where it stays
        assert!((last.1 - (log.ended_at - f.middle) / f.per_rad).abs() < 0.01, "the readings:\n{}", p.text);
        if attempt < 4 && gap {
            continue;
        }
        assert!(log.goals.len() > 10, "it was hardly sent anywhere:\n{}", log.text);
        assert!(p.angles.len() > 20, "few readings:\n{}", p.text);
        let rate = rate(&log, 0.1, 0.6).expect("it was not sent anywhere");
        assert!((rate / f.per_rad - 0.5).abs() < 0.03, "{} rad/s and not 0.5:\n{}", rate / f.per_rad, log.text);
        break;
    }
}

/// A servo that stands a little past the first step of its turn reads as
/// that, and is never sent to a step that there is not.
fn past_the_end(f: &Family) {
    let Some(python) = python() else { return };
    twice("past the end", || {
        let s = StandIn::start(f, python, &["--at=-5"]);
        let p = probe(f, &s.port, &["turn", "-0.5", "0.2"]);
        let log = s.end();
        let want = (-5.0 - f.middle) / f.per_rad;
        check!(p.first && (p.angles[0].1 - want).abs() < 1e-4, "not {want} rad at first:\n{}", p.text);
        check!(log.refused == 0 && log.power && !log.goals.is_empty(), "the stand-in saw\n{}", log.text);
        check!(log.goals.iter().all(|g| g.goal == 0.0) && log.ended_at.abs() < 1.5, "it was sent past the first step:\n{}", log.text);
        Ok(())
    });
}

/// A servo that stops answering, or answers with a wrong checksum: no reading
/// from then on, and it is sent no further than the lead.
fn goes_quiet(f: &Family, how: &str) {
    let Some(python) = python() else { return };
    twice(how, || {
        let s = StandIn::start(f, python, &[how, "0.3"]);
        let p = probe(f, &s.port, &["turn", "0.5", "0.8"]);
        let log = s.end();
        let since = log.quiet.or(log.bad).ok_or("the stand-in went on answering")?;
        let before = p.angles.iter().filter(|(t, _)| t - log.clock < since).count();
        check!(before >= 10, "few readings before:\n{}", p.text);
        let late = p.angles.iter().map(|(t, _)| t - log.clock - since).fold(f64::MIN, f64::max);
        check!(late < OLD + 0.01, "a reading {late} s after the servo's last answer:\n{}", p.text);
        let was_at = log.goals.iter().rev().find(|g| g.t <= since).ok_or("it never turned")?.at;
        check!(log.ended_at - was_at < LEAD * f.per_rad + 2.0, "it went on from {was_at} to {}:\n{}", log.ended_at, log.text);
        check!(log.refused == 0, "the stand-in saw\n{}", log.text);
        Ok(())
    });
}

/// A program that asks seldom gets no reading that has waited for it since
/// the servo went quiet.
fn old_news(f: &Family) {
    let Some(python) = python() else { return };
    twice("old news", || {
        for (standin, want) in [(&["--quiet-after", "0.1"][..], "late none"), (&[], "late angle")] {
            let s = StandIn::start(f, python, standin);
            let p = probe(f, &s.port, &["late", "0.5"]);
            let log = s.end();
            check!(p.first && p.text.lines().any(|l| l == want), "not `{want}`:\n{}\n{}", p.text, log.text);
        }
        Ok(())
    });
}

/// A servo that something holds is not sent further than the lead, and when
/// it is stopped it is told to stay where it is.
fn held(f: &Family) {
    let Some(python) = python() else { return };
    twice("held", || {
        let s = StandIn::start(f, python, &["--stuck"]);
        let p = probe(f, &s.port, &["turn", "-0.5", "0.6"]);
        let log = s.end();
        let furthest = log.goals.iter().map(|g| f.middle - g.goal).fold(0.0, f64::max);
        check!((furthest - LEAD * f.per_rad).abs() < 1.5, "sent {furthest} steps from where it is held:\n{}", log.text);
        check!(log.goals.last().is_some_and(|g| g.goal == f.middle), "not told to stay where it is:\n{}", log.text);
        check!(p.angles.len() > 20 && log.refused == 0, "{}\n{}", p.text, log.text);
        Ok(())
    });
}

/// A servo that is set to something else than going to a place counts as not there.
fn other_mode(f: &Family) {
    let Some(python) = python() else { return };
    twice("other mode", || {
        let s = StandIn::start(f, python, &["--mode", f.other_mode]);
        let p = probe(f, &s.port, &["turn", "0.5", "0.3"]);
        let log = s.end();
        check!(!p.first && p.angles.is_empty(), "a reading:\n{}", p.text);
        check!(log.goals.is_empty() && !log.power && log.refused == 0, "the stand-in saw\n{}", log.text);
        Ok(())
    });
}

/// tests/drivers/joint.dy while it runs, and the lines it has printed.
struct Joint {
    child: Child,
    lines: Receiver<String>,
}

impl Joint {
    fn start(f: &Family, port: &str) -> Joint {
        let mut child = Command::new(built(f).join("joint")).env(format!("{}_PORT", f.name.to_uppercase()), port).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (send, lines) = channel();
        let from = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in from.lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Joint { child, lines }
    }

    fn line(&mut self) -> String {
        self.lines.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| {
            let _ = self.child.kill();
            "nothing for 20 s".into()
        })
    }

    /// How it ended: the exit code or the signal, and what it said on stderr.
    fn end(mut self) -> (Option<i32>, Option<i32>, String) {
        let status = self.child.wait().unwrap();
        let mut err = String::new();
        self.child.stderr.take().unwrap().read_to_string(&mut err).unwrap();
        (status.code(), status.signal(), err)
    }
}

impl Drop for Joint {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Ctrl+C in the middle of a move. The servo comes to rest no further than the
/// lead from where it was. One that pushes against something is told to stay
/// where it is, and that reaches it before the process is gone.
fn ctrl_c(f: &Family) {
    let Some(python) = python() else { return };
    twice("ctrl+c", || {
        for held in [false, true] {
            let s = StandIn::start(f, python, if held { &["--stuck"] } else { &[] });
            let mut p = Joint::start(f, &s.port);
            let lines = [p.line(), p.line()];
            check!(lines == ["at 0.0", "on"], "it said {lines:?}");
            std::thread::sleep(Duration::from_millis(400));
            assert!(Command::new("kill").arg("-INT").arg(p.child.id().to_string()).status().unwrap().success());
            let (code, signal, err) = p.end();
            let log = s.end();
            check!((code, signal, err.as_str()) == (None, Some(2), ""), "it ended with {code:?} {signal:?} {err}");
            check!(log.refused == 0, "the stand-in saw\n{}", log.text);
            if held {
                let furthest = log.goals.iter().map(|g| g.goal - f.middle).fold(0.0, f64::max);
                check!((furthest - LEAD * f.per_rad).abs() < 1.5, "sent {furthest} steps from where it is held:\n{}", log.text);
                check!(log.goals.last().is_some_and(|g| g.goal == f.middle), "not told to stay where it is:\n{}", log.text);
            } else {
                comes_to_rest(f, &log)?;
            }
        }
        Ok(())
    });
}

/// The rule of the program stops the joint at 1.2 rad. It ends up a little
/// further, by what the age of a reading allows, and no more.
fn end_stop(f: &Family) {
    let Some(python) = python() else { return };
    twice("end stop", || {
        let s = StandIn::start(f, python, &["--at", &(f.middle + (1.0 * f.per_rad).round()).to_string()]);
        let mut p = Joint::start(f, &s.port);
        let lines = [p.line(), p.line(), p.line()];
        let (code, _, err) = p.end();
        let log = s.end();
        check!(lines[1] == "on" && lines[2].starts_with("stopped at 1.2") && code == Some(0) && err.is_empty(), "it said {lines:?} {err}");
        let ended = (log.ended_at - f.middle) / f.per_rad;
        // 0.5 rad/s for the 100 ms of `fresh` and the 50 ms a reading may wait, and the lead
        check!((1.2..1.2 + 0.5 * (0.1 + OLD) + LEAD).contains(&ended), "it ended at {ended} rad:\n{}", log.text);
        comes_to_rest(f, &log)
    });
}

/// The servo goes quiet in the middle of a move, and the rule stops the motor.
fn blind(f: &Family) {
    let Some(python) = python() else { return };
    twice("blind", || {
        let s = StandIn::start(f, python, &["--quiet-after", "0.3"]);
        let mut p = Joint::start(f, &s.port);
        let lines = [p.line(), p.line(), p.line()];
        let (code, _, err) = p.end();
        let log = s.end();
        check!(lines == ["at 0.0", "on", "stopped without a reading"] && code == Some(0) && err.is_empty(), "it said {lines:?} {err}");
        let was_at = log.goals.iter().rev().find(|g| g.t <= log.quiet.unwrap_or(0.0)).ok_or("it never turned")?.at;
        check!(log.ended_at - was_at < LEAD * f.per_rad + 2.0, "it went on from {was_at} to {}:\n{}", log.ended_at, log.text);
        Ok(())
    });
}

/// Without a port there is one line on stderr, no reading, and the program
/// comes to its end by itself.
fn no_port(f: &Family) {
    if python().is_none() {
        return;
    }
    let p = Joint::start(f, "/dev/no-such-port");
    let (code, _, err) = p.end();
    assert_eq!(code, Some(0), "{err}");
    assert!(err.starts_with(&format!("{}: can't open /dev/no-such-port", f.name)) && err.lines().count() == 1, "{err}");
    let o = Command::new(built(f).join("joint")).env_remove(format!("{}_PORT", f.name.to_uppercase())).output().unwrap();
    let (out, err) = (String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert_eq!((o.status.code(), &*out), (Some(0), "no reading\n"), "{err}");
    assert!(err.starts_with(&format!("{}: no port", f.name)) && err.lines().count() == 1, "{err}");
}

/// examples/arm2: its tests, a run against two made-up servos, and that run
/// played back from its recording.
#[test]
fn arm2() {
    let Some(python) = python() else { return };
    let here = root().join("examples/arm2");
    let dyno = |args: &[&std::ffi::OsStr]| {
        let o = Command::new(env!("CARGO_BIN_EXE_dyno")).args(args).output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string())
    };
    let program = here.join("arm2.dy");
    for command in ["test", "fmt"] {
        let (code, out, err) = dyno(&[command.as_ref(), if command == "fmt" { "--check" } else { "--direct" }.as_ref(), program.as_ref()]);
        assert_eq!(code, Some(0), "dyno {command}:\n{out}{err}");
    }
    let dir = std::env::temp_dir().join(format!("dyno-drivers-arm2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (exe, recording) = (dir.join("arm2"), dir.join("arm2.rec"));
    let (code, _, err) = dyno(&["build".as_ref(), program.as_ref(), here.join("hw.c").as_ref(), root().join("drivers/sts.c").as_ref(), "--record".as_ref(), "-o".as_ref(), exe.as_ref()]);
    assert_eq!(code, Some(0), "{err}");
    // each move: how it has to end, and between which angles
    let moves = [("shoulder up: There", 0.86, 0.94), ("elbow bent: There", 0.76, 0.84), ("shoulder down: Refused", 0.52, 0.72), ("elbow straight: There", -0.04, 0.04), ("shoulder down: There", -0.04, 0.04)];
    twice("arm2", || {
        let s = StandIn::start(&STS, python, &["--ids", "1,2"]);
        let o = Command::new(&exe).env("STS_PORT", &s.port).env("DYNO_RECORD", &recording).output().unwrap();
        let log = s.end();
        let (out, err) = (String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        let lines: Vec<&str> = out.lines().collect();
        // stderr has the name of the recording and nothing else
        check!(o.status.code() == Some(0) && err.lines().count() == 1 && lines.len() == 6 && lines[0] == "start: shoulder 0.0 rad, elbow 0.0 rad", "it said\n{out}{err}");
        for (line, (want, low, high)) in lines[1..].iter().zip(moves) {
            let at = line.strip_prefix(want).and_then(|l| l.strip_prefix(" at ")).and_then(|l| l.strip_suffix(" rad")).and_then(|l| l.parse::<f64>().ok());
            check!(at.is_some_and(|at| low <= at && at <= high), "`{line}` and not `{want}` between {low} and {high} rad:\n{out}");
        }
        // both joints are back where they started, and no packet was wrong
        for id in [1, 2] {
            let ended = log.text.lines().find_map(|l| l.strip_prefix(&format!("servo {id} ended at ")));
            let at = ended.and_then(|l| l.split(',').next()?.parse::<f64>().ok());
            check!(at.is_some_and(|at| (at - STS.middle).abs() < 0.04 * STS.per_rad), "servo {id}:\n{}", log.text);
        }
        check!(log.refused == 0, "the stand-in saw\n{}", log.text);
        // the recording gives the same run, without the driver and without the stand-in
        let (code, again, err) = dyno(&["replay".as_ref(), program.as_ref(), recording.as_ref()]);
        check!(code == Some(0) && again.trim_end() == lines.join("\n") && err.starts_with("the same run again"), "the replay said\n{again}{err}");
        Ok(())
    });
    let _ = std::fs::remove_dir_all(&dir);
}

macro_rules! family {
    ($name:ident, $family:expr) => {
        mod $name {
            use super::*;

            #[test]
            fn reads() {
                super::reads(&$family)
            }
            #[test]
            fn turns() {
                super::turns(&$family, &[])
            }
            /// The bus echoes, an answer comes in pieces, and a spoiled one stands before it.
            #[test]
            fn turns_on_a_bad_line() {
                super::turns(&$family, &["--echo", "--pieces", "--noise"])
            }
            #[test]
            fn goes_quiet() {
                super::goes_quiet(&$family, "--quiet-after")
            }
            #[test]
            fn bad_checksum() {
                super::goes_quiet(&$family, "--bad-after")
            }
            #[test]
            fn old_news() {
                super::old_news(&$family)
            }
            #[test]
            fn held() {
                super::held(&$family)
            }
            #[test]
            fn past_the_end() {
                super::past_the_end(&$family)
            }
            #[test]
            fn other_mode() {
                super::other_mode(&$family)
            }
            #[test]
            fn ctrl_c() {
                super::ctrl_c(&$family)
            }
            #[test]
            fn end_stop() {
                super::end_stop(&$family)
            }
            #[test]
            fn blind() {
                super::blind(&$family)
            }
            #[test]
            fn no_port() {
                super::no_port(&$family)
            }
        }
    };
}

family!(sts, STS);
family!(dxl, DXL);
family!(lx, LX);
