//! Runs examples/pincer1 against the stand-in for the robot that comes with it.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn dyno() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyno"))
}

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/pincer1")
}

fn python() -> Option<&'static str> {
    // the C side uses sockets the way Unix has them
    if cfg!(windows) || std::env::var("CC").unwrap_or_default().contains("mingw") {
        return None;
    }
    let works = |p: &&str| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success());
    let found = ["python3", "python"].into_iter().find(works);
    if found.is_none() {
        println!("no Python, so the example was not run");
    }
    found
}

fn tests_pass(rules: &str) {
    let o = dyno().arg("test").arg(here().join(rules)).output().unwrap();
    assert!(o.status.success(), "{rules}:\n{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}

fn built(program: &str, c: &str, dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let exe = dir.join("program");
    let o = dyno().arg("build").arg(here().join(program)).arg(here().join(c)).arg("-o").arg(&exe).output().unwrap();
    assert!(o.status.success(), "{program} doesn't build:\n{}", String::from_utf8_lossy(&o.stderr));
    exe
}

struct Run {
    code: Option<i32>,
    /// what the program said about each move
    ends: Vec<String>,
    all: String,
    robot: String,
}

impl Run {
    /// The count at which the stand-in says a servo ended.
    fn servo(&self, id: u32) -> Option<i32> {
        let start = format!("servo {id}: ended at ");
        self.robot.lines().find_map(|l| l.strip_prefix(&start)).and_then(|l| l.split(' ').next()?.parse().ok())
    }

    fn ended_like(&self, want: &[&str]) -> bool {
        self.ends.len() == want.len() && self.ends.iter().zip(want).all(|(e, w)| w.split(" or ").any(|w| w == e))
    }
}

/// One run of a built program against a stand-in that was started with `robot_args`.
fn run(python: &str, exe: &Path, robot_args: &[&str]) -> Run {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut robot = Command::new(python).arg(here().join("standin.py")).args(["--port", &port.to_string()]).args(robot_args).stdout(Stdio::piped()).spawn().unwrap();
    let mut said = BufReader::new(robot.stdout.take().unwrap());
    let mut line = String::new();
    said.read_line(&mut line).unwrap(); // it prints one when it listens
    let o = Command::new(exe).env("PINCER_URL", format!("ws://127.0.0.1:{port}")).env("PINCER_QUIET", "1").output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    let mut rest = String::new();
    said.read_to_string(&mut rest).unwrap();
    let _ = robot.wait();
    Run {
        code: o.status.code(),
        ends: out.lines().skip(1).map(|l| l.split(':').next().unwrap().to_string()).collect(),
        all: format!("with {robot_args:?} the program said\n{out}{}\nand the stand-in\n{rest}", String::from_utf8_lossy(&o.stderr)),
        robot: rest,
    }
}

/// On a machine that stands still for a third of a second a servo looks
/// blocked, so a run that goes wrong gets a second try.
fn twice(python: &str, exe: &Path, robot_args: &[&str], good: impl Fn(&Run) -> bool) {
    for tries in 1..=2 {
        let r = run(python, exe, robot_args);
        if r.code == Some(0) && good(&r) {
            return;
        }
        assert!(tries < 2, "{}", r.all);
        println!("a second try, because {}", r.all);
    }
}

#[test]
fn pincer1() {
    let Some(python) = python() else { return };
    tests_pass("pincer1.dy");
    tests_pass("ros2/pan.dy");
    let dir = std::env::temp_dir().join(format!("dyno-pincer1-{}", std::process::id()));
    let exe = built("pincer1.dy", "pincer1_hw.c", &dir);

    // what the stand-in is told, what the program says about each goal, and
    // between which counts the servo has to end
    let runs: [(&[&str], &[&str], (i32, i32)); 3] = [
        (&[], &["There", "There", "There"], (485, 515)),
        // something is in the way at 530 counts
        (&["--wall", "530"], &["Refused"], (500, 530)),
        // The board stops answering in the middle of the second move. Which rule
        // stops the motor first depends on a few milliseconds. Until then it
        // turns on, with nothing but its last reading, up to 0.18 rad of it.
        (&["--quiet-after", "2.5"], &["There", "Refused or Blind"], (400, 560)),
    ];
    for (robot_args, want, (low, high)) in runs {
        twice(python, &exe, robot_args, |r| r.ended_like(want) && r.servo(19).is_some_and(|c| low <= c && c <= high));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn arm() {
    let Some(python) = python() else { return };
    tests_pass("arm.dy");
    let dir = std::env::temp_dir().join(format!("dyno-pincer1-arm-{}", std::process::id()));
    let exe = built("arm.dy", "arm_hw.c", &dir);

    // the four servos: where each rests, and the counts the driver never sends it past
    let servos = [(19, 500, 370, 630), (20, 500, 440, 560), (21, 125, 110, 215), (22, 600, 520, 680)];
    twice(python, &exe, &[], |r| r.ended_like(&["There"; 4]) && servos.iter().all(|&(id, rest, _, _)| r.servo(id).is_some_and(|c| (c - rest).abs() <= 15)));
    // something is in the way of the pan joint, and then of the tilt joint:
    // one joint that is held ends the move of all four
    twice(python, &exe, &["--wall", "530"], |r| r.ended_like(&["Refused"]) && r.servo(19).is_some_and(|c| (500..=530).contains(&c)));
    twice(python, &exe, &["--servo", "22", "--wall", "575"], |r| r.ended_like(&["Refused"]) && r.servo(22).is_some_and(|c| (575..=600).contains(&c)));
    // The board stops answering while the arm moves. However far the program
    // got by then, that move is its last, and no servo is past its limits.
    twice(python, &exe, &["--quiet-after", "2.5"], |r| {
        let Some((last, before)) = r.ends.split_last() else { return false };
        (last == "Refused" || last == "Blind") && before.iter().all(|e| e == "There") && servos.iter().all(|&(id, _, low, high)| r.servo(id).is_some_and(|c| low <= c && c <= high))
    });
    let _ = std::fs::remove_dir_all(&dir);
}
