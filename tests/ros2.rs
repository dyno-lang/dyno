//! Tries the node that `dyno ros2` writes where there is no ROS. In tests/ros2
//! is a stand-in for rclcpp in which a topic is a line of text: what the test
//! writes to the node comes in on a topic, and what the node publishes is
//! printed. The real thing runs in the `ros2` job on GitHub.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn run(what: &str, c: &mut Command) {
    let out = c.output().unwrap_or_else(|e| panic!("can't {what}: {e}"));
    assert!(out.status.success(), "can't {what}:\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

/// Writes the package and builds its node against the stand-in.
fn build(name: &str, files: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-ros2-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    run("write the package", Command::new(env!("CARGO_BIN_EXE_dyno")).arg("ros2").args(files).arg("-o").arg(dir.join(name)));
    let src = dir.join(name).join("src");
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
    let mut objects = vec![];
    for f in std::fs::read_dir(&src).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "c")) {
        let o = f.with_extension("o");
        run("build the C code", Command::new(&cc).args(["-std=gnu11", "-w", "-fwrapv", "-fno-strict-aliasing", "-ffp-contract=off", "-c"]).arg(&f).arg("-o").arg(&o));
        objects.push(o);
    }
    let exe = dir.join("node");
    let cxx = std::env::var("CXX").unwrap_or_else(|_| "c++".into());
    run(
        "build the node",
        Command::new(cxx).args(["-std=c++17", "-Wall", "-Wextra", "-Werror", "-I", "tests/ros2", "-I"]).arg(&src).arg(src.join(format!("{name}_node.cpp"))).args(objects).arg("-o").arg(&exe).args(["-lm", "-pthread"]),
    );
    exe
}

struct Node {
    child: Child,
    to: ChildStdin,
    /// every line the node published, and when
    got: Arc<Mutex<Vec<(Instant, String)>>>,
    said: Arc<Mutex<String>>,
    /// when the node was last told something
    told: Instant,
    /// the test went a tenth of a second without looking
    gap: bool,
}

const LONG: Duration = Duration::from_secs(10);

impl Node {
    fn start(exe: &Path) -> Node {
        Node::start_with(exe, &[])
    }

    /// With parameters, as `ros2 run` passes them on: `-p name:=value`.
    fn start_with(exe: &Path, params: &[&str]) -> Node {
        let params = params.iter().flat_map(|p| ["-p", p]);
        let mut child = Command::new(exe).arg("--ros-args").args(params).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (got, said) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(String::new())));
        let (out, got2) = (child.stdout.take().unwrap(), got.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                got2.lock().unwrap().push((Instant::now(), line));
            }
        });
        let (mut err, said2) = (child.stderr.take().unwrap(), said.clone());
        std::thread::spawn(move || {
            let mut buf = [0; 4096];
            while let Ok(n @ 1..) = err.read(&mut buf) {
                said2.lock().unwrap().push_str(&String::from_utf8_lossy(&buf[..n]));
            }
        });
        let to = child.stdin.take().unwrap();
        Node { child, to, got, said, told: Instant::now(), gap: false }
    }

    fn say(&mut self, line: &str) {
        self.told = Instant::now();
        // a node that has ended takes nothing
        let _ = writeln!(self.to, "{line}");
    }

    fn check_watcher(&self) -> Result<(), &'static str> {
        let stuck = "stuck for a tenth of a second";
        if self.said.lock().unwrap().contains(stuck) { Err(stuck) } else { Ok(()) }
    }

    fn wait_through(&mut self, feed: &[&str], mark: usize, want: &str) -> Result<Option<Instant>, &'static str> {
        let got = self.wait(LONG, feed, mark, want);
        self.check_watcher()?;
        Ok(got)
    }

    /// Waits until the node has said this, however slow the machine is.
    fn hears(&mut self, what: &str) {
        let end = Instant::now() + LONG;
        while !self.said.lock().unwrap().contains(what) {
            assert!(Instant::now() < end, "never said `{what}`: {}", self.said.lock().unwrap());
            self.pass(Duration::from_millis(20), &[]);
        }
    }

    fn mark(&self) -> usize {
        self.got.lock().unwrap().len()
    }

    fn since(&self, mark: usize) -> Vec<String> {
        self.got.lock().unwrap()[mark..].iter().map(|l| l.1.clone()).collect()
    }

    /// Lets time pass, with these lines every 50 ms. Ends early, with the time
    /// it came at, when the node publishes `want` after the mark.
    fn wait(&mut self, time: Duration, feed: &[&str], mark: usize, want: &str) -> Option<Instant> {
        let end = Instant::now() + time;
        let mut last = Instant::now();
        let mut next = last;
        while Instant::now() < end {
            let now = Instant::now();
            self.gap |= now - last >= Duration::from_millis(100);
            last = now;
            if now >= next {
                for line in feed {
                    self.say(line);
                }
                next += Duration::from_millis(50);
            }
            if let Some(l) = self.got.lock().unwrap()[mark..].iter().find(|l| l.1 == want) {
                return Some(l.0);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        None
    }

    fn pass(&mut self, time: Duration, feed: &[&str]) {
        let mark = self.mark();
        self.wait(time, feed, mark, "no such line");
    }

    /// The exit code, or minus the signal that ended it.
    fn ends(&mut self) -> i32 {
        let end = Instant::now() + LONG;
        loop {
            if let Some(s) = self.child.try_wait().unwrap() {
                std::thread::sleep(Duration::from_millis(100)); // for its last lines
                return s.code().unwrap_or_else(|| -s.signal().unwrap());
            }
            if Instant::now() > end {
                let _ = self.child.kill();
                panic!("the node didn't end. It published {:?} and said {:?}", self.since(0), self.said.lock().unwrap());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn ctrl_c(&self) {
        self.signal("INT");
    }

    fn signal(&self, name: &str) {
        run("send a signal", Command::new("kill").arg(format!("-{name}")).arg(self.child.id().to_string()));
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const FAR: &[&str] = &["range_ahead 2"];
const NEAR: &[&str] = &["range_ahead 0.2"];
const HALF: Duration = Duration::from_millis(500);

// Only the watcher or a gap on our own clock can ask for another run.
fn through(exe: &Path, test: impl Fn(&mut Node, bool) -> Result<(), &'static str>) {
    for _ in 0..4 {
        if test(&mut Node::start(exe), true).is_ok() {
            return;
        }
    }
    test(&mut Node::start(exe), false).unwrap();
}

/// The functions the program exports are topics.
#[test]
fn exports() {
    through(&build("base", &["examples/ros2/base.dy"]), try_exports);
}

fn try_exports(n: &mut Node, again: bool) -> Result<(), &'static str> {
    n.pass(HALF, FAR);

    // far from the wall, a command reaches the motor
    n.say("go 0.3");
    assert!(n.wait_through(FAR, 0, "drive 0.3")?.is_some(), "a command inside the rule didn't reach the motor: {:?}", n.since(0));

    // and nothing more is published while nothing changes
    let mark = n.mark();
    n.pass(HALF, FAR);
    n.check_watcher()?;
    assert_eq!(n.since(mark), [""; 0]);

    // somebody who starts to listen later is told what the motor has
    n.say("listeners 2");
    assert!(n.wait_through(FAR, mark, "drive 0.3")?.is_some());

    // the wall comes near, and nobody says stop
    let mark = n.mark();
    assert!(n.wait_through(NEAR, mark, "drive 0")?.is_some(), "the motor wasn't stopped near the wall");
    assert_eq!(n.since(mark), ["drive 0"]);

    // near the wall a command is refused
    let mark = n.mark();
    n.say("go 0.3");
    assert!(n.wait_through(NEAR, mark, "drive 0")?.is_some());
    n.pass(HALF, NEAR);
    assert!(!n.since(mark).contains(&"drive 0.3".to_string()));
    assert!(n.said.lock().unwrap().contains("`go` said no"));

    // the range topic goes quiet while the base drives
    n.pass(HALF, FAR);
    n.gap = false;
    let mark = n.mark();
    n.say("go 0.3");
    assert!(n.wait_through(FAR, mark, "drive 0.3")?.is_some());
    // From the last reading that was sent, and not from now: a machine that
    // stands still for a moment makes that reading old before this line.
    let last = n.told;
    let stopped = n.wait_through(&[], mark, "drive 0")?.expect("the motor kept running without readings");
    // `fresh 300ms` in base.dy
    let took = stopped - last;
    if again && n.gap && took < Duration::from_millis(280) {
        return Err("a gap while timing the last reading");
    }
    assert!(took >= Duration::from_millis(280), "stopped {took:?} after the last reading, and one is good for 300 ms");

    // Ctrl+C while the base drives
    n.pass(HALF, FAR);
    let mark = n.mark();
    n.say("go 0.3");
    assert!(n.wait_through(FAR, mark, "drive 0.3")?.is_some());
    let mark = n.mark();
    n.ctrl_c();
    let code = n.ends();
    n.check_watcher()?;
    assert_eq!(code, 0, "said {:?}", n.said.lock().unwrap());
    assert_eq!(n.since(mark), ["drive 0"]);
    Ok(())
}

/// examples/pincer1/arm.dy as a node: it waits for its topics, moves its
/// joints, and one joint that looks held ends the move of all four.
#[test]
fn pincer1_arm() {
    let mut n = Node::start(&build("arm", &["examples/pincer1/arm.dy"]));
    let angles = ["pan_angle 0", "shoulder_angle 0", "elbow_angle 0", "tilt_angle 0"];
    let behind = ["pan_behind 0", "shoulder_behind 0", "elbow_behind 0", "tilt_behind 0"];
    let moving = |l: &String| l.contains("_speed ") && !l.ends_with("_speed 0");

    // half of its topics are still quiet, and no motor is asked for anything
    n.pass(HALF, &angles);
    assert!(!n.since(0).iter().any(moving), "it moved without all of its readings: {:?}", n.since(0));

    // the first pose turns the pan joint one way and the tilt joint the other
    let all = [angles, behind].concat();
    assert!(n.wait(LONG, &all, 0, "pan_speed 0.3").is_some(), "{:?}", n.since(0));
    assert!(n.wait(LONG, &all, 0, "tilt_speed -0.3").is_some(), "{:?}", n.since(0));

    // the pan servo is far from where it was sent
    let mark = n.mark();
    let held = [&angles[..], &["pan_behind 0.3"], &behind[1..]].concat();
    assert!(n.wait(LONG, &held, mark, "pan_speed 0").is_some(), "the held joint wasn't stopped: {:?}", n.since(mark));
    assert!(n.wait(LONG, &held, mark, "tilt_speed 0").is_some(), "the other joints went on: {:?}", n.since(mark));
    assert_eq!(n.ends(), 0, "said {:?}", n.said.lock().unwrap());
    assert!(n.since(mark).iter().any(|l| l.starts_with("Refused:")), "{:?}", n.since(mark));
}

/// The settings of a program are the parameters of its node.
#[test]
fn settings() {
    let exe = build("pace", &["tests/ros2/pace.dy"]);
    let mut n = Node::start(&exe);
    assert!(n.wait(LONG, FAR, 0, "drive 0.2").is_some(), "{:?}", n.since(0));
    assert!(n.since(0).contains(&"base: 3 rounds at 0.2 m/s, dry false".to_string()), "{:?}", n.since(0));
    n.ctrl_c();
    assert_eq!(n.ends(), 0);

    let mut n = Node::start_with(&exe, &["pace:=0.35", "label:=left wheel", "rounds:=255", "dry:=false"]);
    assert!(n.wait(LONG, FAR, 0, "drive 0.35").is_some(), "{:?}", n.since(0));
    assert!(n.since(0).contains(&"left wheel: 255 rounds at 0.35 m/s, dry false".to_string()), "{:?}", n.since(0));
    n.ctrl_c();
    assert_eq!(n.ends(), 0);

    // a value outside its limits: the node says so and doesn't start
    for (param, says) in [("pace:=0.7", "is outside `Pace`, which goes from 0 m/s to 0.5 m/s"), ("rounds:=256", "`rounds` is a whole number from 0 to 255")] {
        let mut n = Node::start_with(&exe, &[param]);
        assert_eq!(n.ends(), 2);
        assert!(n.said.lock().unwrap().contains(says), "{:?}", n.said.lock().unwrap());
        assert!(!n.since(0).iter().any(|l| l.starts_with("drive")), "{:?}", n.since(0));
    }
}

/// `main` starts when every topic that a sensor reads has spoken, or when the
/// node has waited for as long as it was told.
#[test]
fn waits() {
    let exe = build("first", &["tests/ros2/first.dy"]);
    let mut n = Node::start(&exe);
    n.pass(HALF, &[]);
    assert!(n.since(0).is_empty(), "{:?}", n.since(0));
    assert!(n.wait(LONG, FAR, 0, "drive 0.3").is_some(), "{:?}", n.since(0));
    n.ctrl_c();
    assert_eq!(n.ends(), 0);

    let mut n = Node::start_with(&exe, &["wait_for_topics:=0.2"]);
    assert_eq!(n.ends(), 0);
    assert_eq!(n.since(0), ["blind at the start"]);
    assert!(n.said.lock().unwrap().contains("nothing came on `range_ahead` in 0.2 s"), "{:?}", n.said.lock().unwrap());

    // Ctrl+C while it waits
    let mut n = Node::start(&exe);
    n.pass(Duration::from_millis(200), &[]);
    n.ctrl_c();
    assert_eq!(n.ends(), 0);
    assert!(n.since(0).is_empty(), "{:?}", n.since(0));
}

/// Motors and sensors that say which message they are in: two motors in one
/// Twist, the joints of a group in one JointState, a Range with its stamp.
#[test]
fn messages() {
    let mut n = Node::start(&build("rover", &["tests/ros2/rover.dy"]));
    let near = ["scan/front 2", "joint_states pan:0.1:: tilt:0.2::"];
    assert!(n.wait(LONG, &near, 0, "cmd_vel 0.3 0 0 0 0 0.5").is_some(), "{:?}", n.since(0));
    assert!(n.wait(LONG, &near, 0, "mast/joints stamped pan::0.2: tilt::0.2:").is_some(), "{:?}", n.since(0));
    assert!(n.since(0).contains(&"lamps 0 0 7".to_string()), "{:?}", n.since(0));

    // a joint is found by its name, wherever it is in the message
    let mark = n.mark();
    let turned = ["scan/front 2", "joint_states tilt:1.5:: pan:0.1::"];
    assert!(n.wait(LONG, &turned, mark, "mast/joints stamped pan::0.2: tilt::0:").is_some(), "{:?}", n.since(mark));
    // and by its place in a message that names nothing
    let mark = n.mark();
    assert!(n.wait(LONG, &near, mark, "mast/joints stamped pan::0.2: tilt::0.2:").is_some(), "{:?}", n.since(mark));
    let mark = n.mark();
    let nameless = ["scan/front 2", "joint_states :1.5:: :0.2::"];
    assert!(n.wait(LONG, &nameless, mark, "mast/joints stamped pan::0: tilt::0.2:").is_some(), "{:?}", n.since(mark));

    // a range that was measured a second ago is no reading, however new the message
    let mark = n.mark();
    let old = ["scan/front 2 1", "joint_states pan:0.1:: tilt:0.2::"];
    assert!(n.wait(LONG, &old, mark, "cmd_vel 0 0 0 0 0 0").is_some(), "{:?}", n.since(mark));
    let mark = n.mark();
    n.pass(HALF, &old);
    assert!(n.since(mark).iter().all(|l| !l.starts_with("cmd_vel") || l == "cmd_vel 0 0 0 0 0 0"), "{:?}", n.since(mark));
    // and one from 0.1 s ago is
    let mark = n.mark();
    let newer = ["scan/front 2 0.1", "joint_states pan:0.1:: tilt:0.2::"];
    assert!(n.wait(LONG, &newer, mark, "cmd_vel 0.3 0 0 0 0 0.5").is_some(), "{:?}", n.since(mark));

    let mark = n.mark();
    n.ctrl_c();
    assert_eq!(n.ends(), 0, "said {:?}", n.said.lock().unwrap());
    let last = n.since(mark);
    assert!(last.contains(&"cmd_vel 0 0 0 0 0 0".to_string()) && last.contains(&"lamps 0 0 0".to_string()), "{last:?}");
}

/// Each one of a group is a topic of its own.
#[test]
fn group() {
    let mut n = Node::start(&build("joints", &["tests/ros2/joints.dy"]));
    let near = ["angle_pan 0", "angle_shoulder 0.2", "angle_elbow 0.4"];
    assert!(n.wait(LONG, &near, 0, "speed_elbow 0.2").is_some(), "{:?}", n.since(0));
    let moved = n.since(0);
    assert!(moved.contains(&"speed_pan 0.2".to_string()) && moved.contains(&"speed_shoulder 0.2".to_string()), "{moved:?}");

    // the shoulder is too far round: it stops, and the other two go on
    let mark = n.mark();
    let far = ["angle_pan 0", "angle_shoulder 1.7", "angle_elbow 0.4"];
    assert!(n.wait(LONG, &far, mark, "speed_shoulder 0").is_some(), "{:?}", n.since(mark));
    let mark = n.mark();
    n.pass(HALF, &far);
    let after = n.since(mark);
    assert!(after.contains(&"speed_pan 0.2".to_string()) && !after.iter().any(|l| l.starts_with("speed_shoulder 0.2")), "{after:?}");
    n.ctrl_c();
    assert_eq!(n.ends(), 0, "said {:?}", n.said.lock().unwrap());
}

/// A program with a `main` runs as it is, and asks its topics.
#[test]
fn main_runs() {
    let mut n = Node::start(&build("wall", &["tests/ros2/wall.dy"]));
    let both = &["range_ahead 2", "wanted 0.3"];
    assert!(n.wait(LONG, both, 0, "drive 0.3").is_some(), "{:?}", n.since(0));

    // nobody repeats the speed
    let mark = n.mark();
    assert!(n.wait(LONG, FAR, mark, "drive 0").is_some());

    // Ctrl+C: `main` never comes back, and the node ends all the same
    let mark = n.mark();
    assert!(n.wait(LONG, both, mark, "drive 0.3").is_some());
    let mark = n.mark();
    n.ctrl_c();
    assert_eq!(n.ends(), 0, "said {:?}", n.said.lock().unwrap());
    assert_eq!(n.since(mark), ["drive 0"]);
}

/// A terminal that closes, and the other signals that end a process, send the
/// `off` value before the node is gone.
#[test]
fn other_signals() {
    let exe = build("ended", &["tests/ros2/wall.dy"]);
    for s in ["HUP", "QUIT", "PIPE", "ALRM", "USR1", "USR2", "TERM"] {
        through(&exe, |n, _| {
            let both = &["range_ahead 2", "wanted 0.3"];
            assert!(n.wait_through(both, 0, "drive 0.3")?.is_some(), "{:?}", n.since(0));
            stop_by(n, s)
        });
    }
    // the same for a node without a `main`, which only answers
    let exe = build("answers", &["examples/ros2/base.dy"]);
    for s in ["HUP", "QUIT"] {
        through(&exe, |n, _| {
            n.pass(HALF, FAR);
            let mark = n.mark();
            n.say("go 0.3");
            assert!(n.wait_through(FAR, mark, "drive 0.3")?.is_some(), "{:?}", n.since(0));
            stop_by(n, s)
        });
    }
}

fn stop_by(n: &mut Node, s: &str) -> Result<(), &'static str> {
    let mark = n.mark();
    n.signal(s);
    n.ends();
    n.check_watcher()?;
    assert_eq!(n.since(mark), ["drive 0"], "after {s}, said {:?}", n.said.lock().unwrap());
    Ok(())
}

/// A driver may keep signals away from the thread of the program. Another
/// thread then does what a signal asks for, and the node still ends.
#[test]
fn deaf() {
    let exe = build("deaf", &["tests/ros2/deaf.dy", "tests/ros2/deaf.c"]);
    for s in ["HUP", "QUIT", "TERM"] {
        let mut n = Node::start(&exe);
        let both = &["range_ahead 2", "wanted 0.3"];
        assert!(n.wait(LONG, both, 0, "drive 0.3").is_some(), "{:?}", n.since(0));
        let mark = n.mark();
        n.signal(s);
        n.ends();
        assert_eq!(n.since(mark), ["drive 0"], "after {s}, said {:?}", n.said.lock().unwrap());
    }
}

/// When `main` comes back, the motors have their `off` values and the node ends.
#[test]
fn main_ends() {
    let mut n = Node::start(&build("blink", &["tests/ros2/blink.dy"]));
    assert_eq!(n.ends(), 0, "said {:?}", n.said.lock().unwrap());
    assert_eq!(n.since(0), ["lamp 1", "lamp 0"]);
}

/// However the program fails, the `off` value still goes out on the topic.
#[test]
fn failures() {
    let exe = build("trouble", &["tests/ros2/trouble.dy", "tests/ros2/trouble.c"]);
    let lid = &["lid_closed 1"];
    for (how, code, says) in [("hang", 101, "stuck"), ("give_up 7", 101, "gave up with 7"), ("crash", -11, "")] {
        let mut n = Node::start(&exe);
        n.pass(HALF, lid);
        n.say("give_up 3"); // not the number it gives up at
        n.say("start");
        assert!(n.wait(LONG, lid, 0, "fan 40").is_some(), "{how}: the fan didn't start: {:?}", n.since(0));
        let mark = n.mark();
        n.say(how);
        let code_was = n.ends();
        assert_eq!(n.since(mark), ["fan 0"], "{how}");
        // on a Mac the same crash is a bus error
        assert!(code_was == code || (code == -11 && code_was == -10), "{how}: ended with {code_was}");
        assert!(n.said.lock().unwrap().contains(says), "{how}: said {:?}", n.said.lock().unwrap());
    }

    // a point comes over its topic
    let mut n = Node::start(&exe);
    n.pass(HALF, &["lid_closed 1", "seen 0 0 0.253"]);
    n.say("follow");
    assert!(n.wait(LONG, &["lid_closed 1", "seen 0 0 0.253"], 0, "fan 25").is_some(), "{:?}", n.since(0));

    // and so does where the camera is: half a metre up, a quarter turn about x,
    // so what lies along the z of the camera is as high as the camera
    let mut n = Node::start(&exe);
    let all = &["lid_closed 1", "seen 0 0 0.253", "mount 0 0 0.5 0.7071067811865476 0 0 0.7071067811865476"];
    n.pass(HALF, all);
    n.say("follow_from_base");
    assert!(n.wait(LONG, all, 0, "fan 50").is_some(), "{:?}", n.since(0));

    // a message that nobody filled in is no reading
    let mut n = Node::start(&exe);
    let empty = &["lid_closed 1", "seen 0 0 0.253", "mount 0 0 0 0 0 0 0"];
    n.pass(HALF, empty);
    n.say("follow_from_base");
    n.pass(HALF, empty);
    assert_eq!(n.since(0), [""; 0]);
    assert!(n.said.lock().unwrap().contains("`follow_from_base` said no"));
}

/// What can't be a topic is said before anything is written.
#[test]
fn refused() {
    let dir = std::env::temp_dir().join(format!("dyno-ros2-{}-refused", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cases = [
        ("sensor fn range() -> m\nexport fn far() -> bool { range() > 1m }", "a topic can be quiet. Write `-> m?`"),
        ("sensor fn at(i: int) -> m? fresh 1s\nexport fn far() -> bool { (at(1) else 0m) > 1m }", "a topic can't be asked"),
        ("export fn add(a: int, b: int) {}", "takes 2 values, and a message brings one"),
        ("export fn twice(a: int) -> int { a * 2 }", "a topic has nowhere to put it yet"),
        ("export fn go() {}\nfn main() {}", "has a `main`, and the node runs that"),
        ("extern fn beep()\nexport fn go() { beep() }", "the node has no C code for it"),
        ("fn helper() {}", "has no `fn main()` and exports nothing"),
        ("sensor fn scan() -> m? fresh 1s\nsensor fn far() -> m? fresh 1s\n    topic \"scan\" sensor_msgs/Range.range\nfn main() { print(far() == scan()) }", "`scan` is the topic of `scan` already"),
        ("frame Base\nsensor fn seen() -> point in Base? fresh 1s\n    topic \"seen\" geometry_msgs/PointStamped.point\nfn main() { print(seen() == none) }", "only a number or a `bool` can be one field of a message"),
    ];
    for (program, want) in cases {
        let file = dir.join("it.dy");
        std::fs::write(&file, program).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_dyno")).arg("ros2").arg(&file).arg("-o").arg(dir.join("it")).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && said.contains(want), "{program}\nsaid: {said}");
        assert!(!dir.join("it").exists(), "{program}\nwrote a package all the same");
    }
    let out = Command::new(env!("CARGO_BIN_EXE_dyno")).args(["ros2", "examples/ros2/base.dy", "-o"]).arg(dir.join("Base")).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("can't be the name of a ROS 2 package"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slow_interrupt() {
    let exe = build("slow_interrupt", &["tests/ros2/wall.dy"]);
    let mut n = Node::start_with(&exe, &["slow_ms:=100"]);
    assert!(n.wait(LONG, &["range_ahead 2", "wanted 0.3"], 0, "publishing").is_some());
    n.ctrl_c();
    assert_eq!(n.ends(), 0);
    assert_eq!(n.since(1), ["drive 0.3", "drive 0"]);
}

#[test]
fn slow_crash() {
    let exe = build("slow_crash", &["tests/ros2/slow.dy", "tests/ros2/trouble.c"]);
    let mut n = Node::start_with(&exe, &["slow_ms:=300"]);
    let code = n.ends();
    assert!(code == -11 || code == -10, "{code}");
    assert_eq!(n.since(0), ["publishing", "drive 0.3", "drive 0"]);
}

#[test]
fn slow_hang() {
    let exe = build("slow_hang", &["tests/ros2/slow.dy", "tests/ros2/trouble.c"]);
    let mut n = Node::start_with(&exe, &["slow_ms:=300", "hang:=true", "slow_all:=true"]);
    assert_eq!(n.ends(), 101, "{:?}", n.said.lock().unwrap());
    assert_eq!(n.since(0), ["publishing", "drive 0.3", "drive 0"]);
    assert!(n.said.lock().unwrap().contains("stuck"));
}

#[test]
fn slow_hang_interrupt() {
    let exe = build("slow_hang_interrupt", &["tests/ros2/trouble.dy", "tests/ros2/trouble.c"]);
    let mut n = Node::start_with(&exe, &["slow_ms:=300"]);
    n.pass(HALF, &["lid_closed 1"]);
    n.say("start\nhang");
    assert!(n.wait(LONG, &[], 0, "publishing").is_some());
    n.ctrl_c();
    assert_eq!(n.ends(), 0);
    assert_eq!(n.since(1), ["fan 40", "fan 0"]);
}

#[test]
fn topic_names() {
    let mut n = Node::start(&build("names", &["tests/ros2/names.dy"]));
    for line in ["delete 0.1", "motors 0.2", "a/b 0.3", "a_b 0.4"] {
        assert!(n.wait(LONG, &["class 1"], 0, line).is_some(), "{:?}", n.since(0));
    }
    assert_eq!(n.ends(), 0);
}

#[test]
fn driver_trap() {
    let mut n = Node::start(&build("trap", &["tests/ros2/trouble.dy", "tests/ros2/trouble.c"]));
    n.pass(HALF, &["lid_closed 1"]);
    n.say("start");
    assert!(n.wait(LONG, &["lid_closed 1"], 0, "fan 40").is_some());
    let mark = n.mark();
    n.say("trap");
    assert!(n.ends() < 0);
    assert_eq!(n.since(mark), ["fan 0"]);
}

fn refused_stamp(name: &str, line: &str) {
    let mut n = Node::start(&build(name, &["tests/ros2/stamp.dy"]));
    n.say(line);
    n.say("go");
    n.hears("said no");
    assert!(!n.since(0).contains(&"drive 0.3".to_string()), "{:?}", n.since(0));
    n.say("range 2 0.1");
    n.say("go");
    assert!(n.wait(LONG, &[], 0, "drive 0.3").is_some());
    n.ctrl_c();
    assert_eq!(n.ends(), 0);
}

#[test]
fn stamp_future() {
    refused_stamp("future", "range 2 -10");
}

#[test]
fn stamp_a_little_ahead() {
    let mut n = Node::start(&build("ahead", &["tests/ros2/rover.dy"]));
    let feed = &["scan/front 2 -0.002", "joint_states pan:0.1:: tilt:0.2::"];
    assert!(n.wait(LONG, feed, 0, "cmd_vel 0.3 0 0 0 0 0.5").is_some(), "{:?}", n.since(0));
    assert!(n.said.lock().unwrap().is_empty());
}

#[test]
fn stamp_limit() {
    let exe = build("limit", &["tests/ros2/stamp.dy"]);
    let mut n = Node::start_with(&exe, &["freeze_clock:=true"]);
    n.pass(HALF, &["range 2 -0.101"]);
    n.say("go");
    n.hears("said no");
    assert!(!n.since(0).contains(&"drive 0.3".to_string()), "{:?}", n.since(0));
    let said = n.said.lock().unwrap().clone();
    assert_eq!(said.lines().filter(|l| l.contains("`range`") && l.contains("future")).count(), 1, "{said}");

    n.say("range 2 -0.1");
    n.say("go");
    assert!(n.wait(LONG, &[], 0, "drive 0.3").is_some(), "{:?}", n.since(0));
}

#[test]
fn stamp_old() {
    refused_stamp("old", "range 2 10800");
}

#[test]
fn stamp_frozen() {
    let exe = build("frozen", &["tests/ros2/rover.dy"]);
    let mut n = Node::start_with(&exe, &["freeze_clock:=true"]);
    let feed = &["scan/front 2", "joint_states pan:0.1:: tilt:0.2::"];
    assert!(n.wait(LONG, feed, 0, "cmd_vel 0.3 0 0 0 0 0.5").is_some());
    let mark = n.mark();
    n.pass(Duration::from_secs(1), feed);
    assert_eq!(n.since(mark).iter().rev().find(|s| s.starts_with("cmd_vel")).unwrap(), "cmd_vel 0 0 0 0 0 0");

    // Even after the reading ran out, a delayed message mustn't start the rover.
    let mark = n.mark();
    n.pass(HALF, &["scan/front 2 0.05"]);
    assert!(!n.since(mark).contains(&"cmd_vel 0.3 0 0 0 0 0.5".to_string()), "{:?}", n.since(mark));
}
