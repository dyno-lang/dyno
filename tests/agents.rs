// The files for coding agents in `agents` carry one text, and every command
// that text names is one `dyno` has.

use std::process::Command;

fn body(path: &str) -> String {
    let text = std::fs::read_to_string(path).unwrap();
    match text.strip_prefix("---\n") {
        Some(rest) => rest.split_once("\n---\n").unwrap().1.trim_start().to_string(),
        None => text,
    }
}

#[test]
fn one_text() {
    let plain = body("agents/AGENTS.md");
    assert_eq!(plain, body("agents/claude/SKILL.md"));
    assert_eq!(plain, body("agents/cursor/dyno.mdc"));
}

#[test]
fn commands_are_there() {
    let out = Command::new(env!("CARGO_BIN_EXE_dyno")).output().unwrap();
    let help = String::from_utf8_lossy(&out.stderr).to_string() + &String::from_utf8_lossy(&out.stdout);
    let text = body("agents/AGENTS.md");
    let mut seen = 0;
    for part in text.split("`dyno ").skip(1) {
        let word: String = part.chars().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect();
        assert!(help.contains(&format!("  dyno {word}")), "`dyno {word}` is not in the help");
        seen += 1;
    }
    assert!(seen > 5);
    for flag in ["--json", "--faults"] {
        assert!(text.contains(flag) && help.contains(flag), "{flag}");
    }
}
