//! Runs examples/pincer1 against the stand-in for the robot that comes with it.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};

fn dyno() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyno"))
}

#[test]
fn pincer1() {
    // pincer1_hw.c uses sockets the way Unix has them
    if cfg!(windows) || std::env::var("CC").unwrap_or_default().contains("mingw") {
        return;
    }
    let works = |p: &&str| Command::new(p).arg("--version").output().is_ok_and(|o| o.status.success());
    let Some(python) = ["python3", "python"].into_iter().find(works) else {
        println!("no Python, so the example was not run");
        return;
    };
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/pincer1");
    for rules in ["pincer1.dy", "ros2/pan.dy"] {
        let o = dyno().arg("test").arg(here.join(rules)).output().unwrap();
        assert!(o.status.success(), "{rules}:\n{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    }
    let dir = std::env::temp_dir().join(format!("dyno-pincer1-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("pincer1");
    let o = dyno().arg("build").arg(here.join("pincer1.dy")).arg(here.join("pincer1_hw.c")).arg("-o").arg(&exe).output().unwrap();
    assert!(o.status.success(), "the example doesn't build:\n{}", String::from_utf8_lossy(&o.stderr));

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
        // On a machine that stands still for a third of a second the servo looks
        // blocked, so a run that goes wrong gets a second try.
        for tries in 1..=2 {
            let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
            let mut robot = Command::new(python).arg(here.join("standin.py")).args(["--port", &port.to_string()]).args(robot_args).stdout(Stdio::piped()).spawn().unwrap();
            let mut said = BufReader::new(robot.stdout.take().unwrap());
            let mut line = String::new();
            said.read_line(&mut line).unwrap(); // it prints one when it listens
            let o = Command::new(&exe).env("PINCER_URL", format!("ws://127.0.0.1:{port}")).env("PINCER_QUIET", "1").output().unwrap();
            let out = String::from_utf8_lossy(&o.stdout);
            let mut rest = String::new();
            said.read_to_string(&mut rest).unwrap();
            let _ = robot.wait();
            let ends: Vec<&str> = out.lines().skip(1).map(|l| l.split(':').next().unwrap()).collect();
            let as_wanted = ends.len() == want.len() && ends.iter().zip(want).all(|(e, w)| w.split(" or ").any(|w| w == *e));
            let at = rest.lines().find_map(|l| l.strip_prefix("the servo ended at ")).and_then(|l| l.split(' ').next()?.parse::<i32>().ok());
            if o.status.code() == Some(0) && as_wanted && at.is_some_and(|c| low <= c && c <= high) {
                break;
            }
            let all = format!("with {robot_args:?} the program said\n{out}{}\nand the stand-in\n{rest}", String::from_utf8_lossy(&o.stderr));
            assert!(tries < 2, "{all}");
            println!("a second try, because {all}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
