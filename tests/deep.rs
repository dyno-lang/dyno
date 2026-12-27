//! Programs that are nested too deeply. The compiler says so, and doesn't fill
//! its own stack or that of the C compiler. What is a little less deep still runs.

use std::path::PathBuf;
use std::process::Command;

fn room(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-deep-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn dyno(cmd: &str, dir: &std::path::Path, program: &str) -> (Option<i32>, String, String) {
    let file = dir.join("it.dy");
    std::fs::write(&file, program).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_dyno")).arg(cmd).arg(&file).output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n");
    (o.status.code(), text(&o.stdout), text(&o.stderr))
}

/// Each way to nest, `n` times.
fn shapes(n: usize) -> Vec<(&'static str, String)> {
    let around = |a: &str, x: &str, b: &str| format!("fn main() {{ print({}{x}{}) }}\n", a.repeat(n), b.repeat(n));
    let body = |a: &str, b: &str| format!("fn main() {{\n    let a = true\n    {}print(1){}\n}}\n", a.repeat(n), b.repeat(n));
    vec![
        ("brackets", around("(", "1", ")")),
        ("lists", around("[", "1", "]")),
        ("not", around("!", "true", "")),
        ("a sum", around("", "1", " + 1")),
        ("a long rule", around("", "true", " && true")),
        ("sums in sums", around("(1 + 1 + 1 + 1 + ", "1", ")")),
        ("a text", around("", "\"a\"", " + \"a\"")),
        ("calls", format!("fn f(x: int) -> int {{ x }}\n{}", around("f(", "1", ")"))),
        ("blocks", body("{ ", " }")),
        ("ifs", body("if a { ", " }")),
        ("loops", body("while a { ", "\nbreak }")),
        ("else if", format!("fn main() {{\n    let a = 3\n    if a == 0 {{ print(0) }}{} else {{ print(1) }}\n}}\n", " else if a == 1 { print(2) }".repeat(n))),
        ("else", format!("fn f() -> int? {{ none }}\nfn main() {{ print({}1) }}\n", "f() else ".repeat(n))),
        ("functions", format!("fn main() {{ let f = {}1{} }}\n", "fn(x: int) { ".repeat(n), " }".repeat(n))),
        ("fields", around("", "a", ".b")),
        ("a type", format!("fn f(x: {}int{}) {{}}\nfn main() {{ print(1) }}\n", "[".repeat(n), "]".repeat(n))),
        ("a type with ?", format!("fn f(x: int{}) {{}}\nfn main() {{ print(1) }}\n", "?".repeat(n))),
        ("a pattern", format!("fn main() {{ match 1 {{ {}x{} => print(1) }} }}\n", "some(".repeat(n), ")".repeat(n))),
        ("texts in texts", around("\"{", "1", "}\"")),
    ]
}

#[test]
fn refused() {
    let dir = room("refused");
    for n in [3000, 60000] {
        for (what, program) in shapes(n) {
            // `test` runs the program in here, and `fmt` reads only its words
            for cmd in ["check", "test"] {
                let (code, _, err) = dyno(cmd, &dir, &program);
                assert!(code == Some(1) && (err.contains("error[D099]") || what == "texts in texts" && err.contains("error[D002]")), "{what}, {n} deep, `{cmd}`: {code:?}\n{}", err.chars().take(400).collect::<String>());
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn runs() {
    let dir = room("runs");
    // the last ones stop at a mistake of another kind, or sooner
    let whole = |s: &(&str, String)| !["fields", "a pattern", "texts in texts"].contains(&s.0);
    for (what, program) in shapes(100).into_iter().filter(whole).chain(shapes(25).into_iter().filter(|s| s.0 == "texts in texts")) {
        let (code, out, err) = dyno("run", &dir, &program);
        assert!(code == Some(0), "{what}: {code:?} {out}\n{}", err.chars().take(600).collect::<String>());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Without a C compiler, as `dyno test` and the browser run it.
#[test]
fn a_long_sum() {
    let dir = room("sum");
    let program = format!("test \"sum\" {{\n    assert {}1 == 600\n}}\n", "1 + ".repeat(599));
    let (code, out, err) = dyno("test", &dir, &program);
    assert!(code == Some(0), "{code:?} {out}\n{}", err.chars().take(600).collect::<String>());
    let _ = std::fs::remove_dir_all(&dir);
}
