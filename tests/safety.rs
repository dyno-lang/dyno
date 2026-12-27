//! `dyno safety` on a program with every kind of rule. The program has tests
//! of its own for what the report says a quiet sensor leaves of a rule.

use std::process::Command;

fn dyno(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_dyno")).args(args).output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n");
    (text(&out.stdout), text(&out.stderr), out.status.code().unwrap())
}

fn kept(name: &str) -> String {
    std::fs::read_to_string(format!("tests/safety/{name}")).unwrap().replace("\r\n", "\n")
}

#[test]
fn report() {
    let (said, _, code) = dyno(&["safety", "tests/safety/plant.dy"]);
    assert_eq!(code, 0);
    assert_eq!(said, kept("plant.txt"));
}

#[test]
fn json() {
    let (said, _, code) = dyno(&["safety", "tests/safety/plant.dy", "--json"]);
    assert_eq!(code, 0);
    assert_eq!(said, kept("plant.json"));
}

#[test]
fn holds() {
    let (said, wrong, code) = dyno(&["test", "tests/safety/plant.dy"]);
    assert_eq!(code, 0, "{said}{wrong}");
    assert!(said.contains("4 passed, 0 failed"), "{said}");
}

#[test]
fn mistakes() {
    let dir = std::env::temp_dir().join(format!("dyno-safety-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("it.dy");
    std::fs::write(&file, "fn main() { let a: m = 3s }\n").unwrap();
    let (said, wrong, code) = dyno(&["safety", file.to_str().unwrap()]);
    assert_eq!((code, said.as_str()), (1, ""));
    assert!(wrong.contains("D011"), "{wrong}");
    std::fs::write(&file, "fn main() { print(1) }\n").unwrap();
    let (said, _, code) = dyno(&["safety", file.to_str().unwrap()]);
    assert_eq!((code, said.as_str()), (0, "this program has no motors\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A command that isn't there is said in two lines, and not under a page of help.
#[test]
fn commands() {
    let (_, wrong, code) = dyno(&["tests", "tests/safety/plant.dy"]);
    assert_eq!((code, wrong.trim_end()), (1, "there is no command `tests`\n  = fix: did you mean `dyno test`?\n`dyno help` lists them"));
    let (_, wrong, code) = dyno(&["safety"]);
    assert_eq!((code, wrong.trim_end()), (1, "`dyno safety` needs a file: `dyno safety file.dy`"));
    let (said, _, code) = dyno(&["help"]);
    assert!(code == 0 && said.contains("dyno safety file.dy"), "{said}");
}

#[test]
fn negated_group() {
    for json in [false, true] {
        let mut args = vec!["safety", "tests/safety/guard.dy"];
        if json { args.push("--json"); }
        let (said, err, code) = dyno(&args);
        assert_eq!(code, 0, "{err}");
        assert!(said.contains("v == 0.0 || !guard_open() || !person_near() || !key_out()"), "{said}");
    }
}
