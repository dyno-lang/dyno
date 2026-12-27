//! `dyno test --faults` on a lift and a pump: every test again with one
//! sensor quiet, frozen or jumping.

use std::process::Command;

fn dyno(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_dyno")).args(args).output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n");
    (text(&out.stdout), text(&out.stderr), out.status.code().unwrap())
}

#[test]
fn report() {
    let (said, wrong, code) = dyno(&["test", "tests/faults/lift.dy", "--faults"]);
    assert_eq!((code, wrong.as_str()), (0, ""));
    assert_eq!(said, std::fs::read_to_string("tests/faults/lift.txt").unwrap().replace("\r\n", "\n"));
}

#[test]
fn tests_alone() {
    // without the option the tests say what they said before
    let (said, _, code) = dyno(&["test", "tests/faults/lift.dy"]);
    assert_eq!(code, 0);
    assert!(said.contains("5 passed, 0 failed") && !said.contains("faults"), "{said}");
}

#[test]
fn failing() {
    let dir = std::env::temp_dir().join(format!("dyno-faults-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("it.dy");
    let program = "type P = 0..=9\nsensor fn near() -> bool\nmotor fn pump(p: P)\n    when p == 0 || !near()\n    off 0\n\ntest \"wrong\" {\n    given near() = false\n    assert !pump(5)\n}\n\ntest \"index\" {\n    given near() = false\n    assert pump(5)\n    let all = [1, 2]\n    let k = if near() { 5 } else { 0 }\n    assert all[k] == 1\n}\n";
    std::fs::write(&file, program).unwrap();
    let (said, _, code) = dyno(&["test", file.to_str().unwrap(), "--faults"]);
    // a test that fails is not tried, and the exit code is the one of the tests
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("wrong\n  not tried: the test fails"), "{said}");
    // a sensor that jumps takes the program to an index that isn't there
    assert!(said.contains("near jumping") && said.contains("the program panicked at") && said.contains("index 5 is outside a list of 2   <-"), "{said}");
    assert!(said.contains("2 runs with a fault, 1 to look at"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The name of a sensor can be longer than its column.
#[test]
fn long_name() {
    let dir = std::env::temp_dir().join(format!("dyno-faults-long-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("it.dy");
    let program = "enum Joint { LeftShoulderPitch, Elbow }\nsensor fn angle(j: Joint) -> rad? fresh 100ms\nmotor fn turn(on: bool)\n    when !on || angle(Joint.LeftShoulderPitch) < 1rad\n    off false\n\ntest \"on\" {\n    given angle(Joint.LeftShoulderPitch) = 0rad\n    assert turn(true)\n}\n";
    std::fs::write(&file, program).unwrap();
    let (said, _, code) = dyno(&["test", file.to_str().unwrap(), "--faults"]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("angle(Joint.LeftShoulderPitch) quiet "), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refused() {
    let (_, wrong, code) = dyno(&["test", "tests/faults/lift.dy", "--faults", "--built"]);
    assert!(code != 0 && wrong.contains("`--faults` goes with `dyno test`"), "{wrong}");
    let (_, wrong, code) = dyno(&["check", "tests/faults/lift.dy", "--faults"]);
    assert!(code != 0 && wrong.contains("`--faults` goes with `dyno test`"), "{wrong}");
}
