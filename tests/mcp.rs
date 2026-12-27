//! Talks to `dyno mcp` the way the client of an AI agent does: one JSON
//! message on a line, and one line back for each request.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

const GOOD: &str = "fn main() { print(\"hi\") }\n\ntest \"adds\" { assert 1 + 1 == 2 }\n";
const BAD: &str = "fn main() { let a: m = 3s }\n";

struct Client {
    child: Child,
    to: ChildStdin,
    from: Receiver<String>,
    id: u32,
    /// the temporary folder of the server, and of nothing else
    dir: PathBuf,
}

/// A text the way it is written in JSON.
fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

/// A text that was written in JSON, the way it was before.
fn plain(s: &str) -> String {
    let s = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or_else(|| panic!("no text: {s}"));
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next().unwrap() {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'u' => {
                let hex: String = it.by_ref().take(4).collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).unwrap()).unwrap());
            }
            c => out.push(c),
        }
    }
    out
}

impl Client {
    fn start(name: &str) -> Client {
        let dir = std::env::temp_dir().join(format!("dyno-agent-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut k = Command::new(env!("CARGO_BIN_EXE_dyno"));
        k.arg("mcp").env("TMPDIR", &dir).env("TMP", &dir).env("TEMP", &dir);
        let mut child = k.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        let (give, from) = channel();
        std::thread::spawn(move || {
            for line in out.lines() {
                if give.send(line.unwrap()).is_err() {
                    return;
                }
            }
        });
        let to = child.stdin.take().unwrap();
        Client { child, to, from, id: 0, dir }
    }

    fn line(&mut self, line: &str) {
        self.to.write_all(format!("{line}\n").as_bytes()).unwrap();
        self.to.flush().unwrap();
    }

    fn next(&mut self) -> String {
        self.from.recv_timeout(Duration::from_secs(30)).expect("no answer from dyno mcp")
    }

    /// Asks, and gives what comes after the id in the answer. The server says
    /// nothing by itself, so the next line is the answer.
    fn ask(&mut self, method: &str, params: &str) -> String {
        self.id += 1;
        self.line(&format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"method\":\"{method}\",\"params\":{params}}}", self.id));
        let head = format!("{{\"jsonrpc\":\"2.0\",\"id\":{},", self.id);
        let got = self.next();
        let rest = got.strip_prefix(&head).unwrap_or_else(|| panic!("asked {method} as {}, and got {got}", self.id));
        rest.strip_suffix('}').unwrap().to_string()
    }

    /// Calls a tool. Gives its text, and whether the tool says that it failed.
    fn call(&mut self, tool: &str, args: &str) -> (String, bool) {
        let got = self.ask("tools/call", &format!("{{\"name\":\"{tool}\",\"arguments\":{args}}}"));
        let rest = got.strip_prefix("\"result\":{\"content\":[{\"type\":\"text\",\"text\":").unwrap_or_else(|| panic!("{got}"));
        match rest.strip_suffix("}],\"isError\":false}") {
            Some(text) => (plain(text), false),
            None => (plain(rest.strip_suffix("}],\"isError\":true}").unwrap_or_else(|| panic!("{got}"))), true),
        }
    }

    fn source(&mut self, tool: &str, source: &str) -> (String, bool) {
        self.call(tool, &format!("{{\"source\":{}}}", quote(source)))
    }

    fn save(&self, name: &str, text: &str) -> PathBuf {
        let at = self.dir.join(name);
        std::fs::write(&at, text).unwrap();
        at
    }

    /// Closes the input, and gives the exit code. Every call has taken its
    /// folder away again by then.
    fn end(mut self) -> i32 {
        drop(self.to);
        let code = self.child.wait().unwrap().code().unwrap();
        let left: Vec<String> = std::fs::read_dir(&self.dir).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
        // on Windows a folder can stay for a moment after the program in it is gone
        assert!(cfg!(windows) || !left.iter().any(|f| f.starts_with("dyno-mcp-")), "{left:?}");
        let _ = std::fs::remove_dir_all(&self.dir);
        code
    }
}

fn path(at: &Path) -> String {
    quote(&at.to_string_lossy())
}

#[test]
fn hello() {
    let mut c = Client::start("hello");
    for (asked, version) in [("2024-11-05", "2024-11-05"), ("2025-03-26", "2025-03-26"), ("2025-06-18", "2025-06-18"), ("1999-01-01", "2025-06-18")] {
        let hello = c.ask("initialize", &format!("{{\"protocolVersion\":\"{asked}\",\"capabilities\":{{}},\"clientInfo\":{{\"name\":\"tests\",\"version\":\"0\"}}}}"));
        let info = format!("\"serverInfo\":{{\"name\":\"dyno\",\"version\":\"{}\"}}", env!("CARGO_PKG_VERSION"));
        assert_eq!(hello, format!("\"result\":{{\"protocolVersion\":\"{version}\",\"capabilities\":{{\"tools\":{{}}}},{info}}}"));
    }
    assert_eq!(c.ask("ping", "{}"), "\"result\":{}");
    let tools = c.ask("tools/list", "{}");
    let names: Vec<&str> = tools.split("{\"name\":\"").skip(1).map(|t| t.split('"').next().unwrap()).collect();
    // nothing in the list runs a program
    assert_eq!(names, ["check", "test", "faults", "safety", "fmt", "guide", "replay"]);
    assert_eq!(tools.matches("\"description\":\"").count(), 7 + 12, "{tools}");
    assert_eq!(tools.matches("\"inputSchema\":{\"type\":\"object\",\"properties\":{").count(), 7, "{tools}");
    assert!(tools.contains("\"required\":[\"source\"]") && tools.contains("\"required\":[\"path\",\"recording\"]"), "{tools}");
    // the headings of the guide are in it, so that a section can be asked for by name
    assert!(tools.contains(": Numbers and units; Limits; ") && tools.contains("; Tests; "), "{tools}");
    assert_eq!(c.end(), 0);
}

#[test]
fn faults() {
    let mut c = Client::start("faults");
    let pump = "type Power = 0..=100\n\nsensor fn level() -> cm? fresh 500ms\n\nmotor fn pump(p: Power)\n    when p == 0 || level() > 5cm\n    off 0\n\ntest \"it runs\" {\n    given level() = 9cm\n    assert pump(50)\n}\n";
    let (said, failed) = c.source("faults", pump);
    assert!(!failed && said.contains("1 passed, 0 failed") && said.contains("level quiet") && said.contains("motors off 500 ms later"), "{said}");
    assert!(said.ends_with("3 runs with a fault, 0 to look at\n`dyno test --faults` ended with exit code 0"), "{said}");
}

#[test]
fn safety() {
    let mut c = Client::start("safety");
    let pump = "type Power = 0..=100\n\nsensor fn level() -> cm? fresh 500ms\n\nmotor fn pump(p: Power)\n    when p == 0 || level() > 5cm\n    off 0\n";
    let (said, failed) = c.source("safety", pump);
    assert!(!failed && said.starts_with("{\"motors\":[{\"name\":\"pump\",") && said.contains("\"holds\":\"p == 0\""), "{said}");
    // a program with mistakes gets them, and no report
    let (said, failed) = c.source("safety", BAD);
    assert!(!failed && said.starts_with("{\"code\":\"D011\","), "{said}");
}

#[test]
fn check() {
    let mut c = Client::start("check");
    let (said, failed) = c.source("check", BAD);
    assert!(said.starts_with("{\"code\":\"D011\",") && said.contains("\"file\":\"source.dy\",\"line\":1,\"col\":24,"), "{said}");
    assert!(!failed && said.lines().count() == 1, "{said}");
    assert_eq!(c.source("check", GOOD), ("no mistakes".to_string(), false));
    let bad = c.save("bad.dy", BAD);
    let (said, failed) = c.call("check", &format!("{{\"path\":{}}}", path(&bad)));
    assert!(!failed && said.starts_with("{\"code\":\"D011\",") && said.contains("bad.dy\",\"line\":1,"), "{said}");
    let good = c.save("good.dy", GOOD);
    assert_eq!(c.call("check", &format!("{{\"path\":{}}}", path(&good))), ("no mistakes".to_string(), false));
    // a file that brings in another one finds it by `path`, and not as text
    c.save("limits.dy", "const TOP = 2m\n");
    let both = c.save("both.dy", "use limits\n\nfn main() { let a: s = TOP }\n");
    let (said, failed) = c.call("check", &format!("{{\"path\":{}}}", path(&both)));
    assert!(!failed && said.contains("\"code\":\"D011\"") && said.contains("\"line\":3,"), "{said}");
    let (said, failed) = c.source("check", "use limits\n\nfn main() { let a: s = TOP }\n");
    assert!(!failed && said.starts_with("can't read limits.dy"), "{said}");
    // what is no program gets no look at all
    for (args, why) in [
        (format!("{{\"path\":{}}}", path(&c.dir.join("none.dy"))), "can't read "),
        (format!("{{\"path\":{}}}", path(&c.save("notes.txt", BAD))), "`path` is a `.dy` file"),
        (format!("{{\"path\":{},\"source\":\"\"}}", path(&bad)), "`check` takes one of these two"),
        ("{}".to_string(), "`check` takes one of these two"),
        ("{\"source\":7}".to_string(), "`check` takes one of these two"),
    ] {
        let (said, failed) = c.call("check", &args);
        assert!(failed && said.starts_with(why), "{args}: {said}");
    }
    assert_eq!(c.end(), 0);
}

#[test]
fn test() {
    let mut c = Client::start("test");
    assert_eq!(c.source("test", GOOD), ("ok    adds\n\n1 passed, 0 failed\n`dyno test` ended with exit code 0".to_string(), false));
    let fails = format!("{GOOD}test \"wrong\" {{ assert 1 + 1 == 3 }}\n");
    let (said, failed) = c.source("test", &fails);
    assert!(!failed, "{said}");
    for part in ["ok    adds\n", "FAIL  wrong\n", "source.dy:4: assert 1 + 1 == 3\n", "left:  2\n", "\n1 passed, 1 failed\n"] {
        assert!(said.contains(part), "no {part:?} in {said}");
    }
    assert!(said.ends_with("\n`dyno test` ended with exit code 1"), "{said}");
    let at = c.save("fails.dy", &fails);
    let (said, failed) = c.call("test", &format!("{{\"path\":{}}}", path(&at)));
    assert!(!failed && said.contains("fails.dy:4: assert 1 + 1 == 3\n") && said.ends_with("exit code 1"), "{said}");
    // a program with a mistake has no tests to run
    let (said, failed) = c.source("test", BAD);
    assert!(!failed && said.starts_with("error[D011]") && said.ends_with("\n1 mistake\n`dyno test` ended with exit code 1"), "{said}");
    assert_eq!(c.end(), 0);
}

#[test]
fn stopped() {
    let mut c = Client::start("stopped");
    // a test that prints without end is not waited for
    let (said, failed) = c.source("test", "test \"loud\" {\n    while true { print(\"again and again and again and again and again\") }\n}\n");
    assert!(failed && said.starts_with("again and again") && said.ends_with("\n`dyno test` was stopped: it had printed more than 4 MB"), "{}", &said[said.len().saturating_sub(300)..]);
    assert!(said.len() < 70_000 && said.contains(" bytes are left out here]\n"), "{}", said.len());
    assert_eq!(c.source("check", GOOD), ("no mistakes".to_string(), false));
    // of a test that says a lot and ends, the start and the end come back
    let (said, failed) = c.source("test", "test \"long\" {\n    for i in 0..3000 { print(\"line {i} of a test that says a lot\") }\n}\n");
    assert!(!failed && said.starts_with("line 0 of a test that says a lot\nline 1 of") && said.ends_with("\nline 2999 of a test that says a lot\nok    long\n\n1 passed, 0 failed\n`dyno test` ended with exit code 0"), "{}", &said[said.len() - 300..]);
    let left: Vec<&str> = said.lines().filter(|l| !l.starts_with("line ") && !l.is_empty()).collect();
    assert!(left.len() == 4 && left[0].starts_with('[') && left[0].ends_with(" bytes are left out here]"), "{left:?}");
    assert!(said.len() > 50_000 && said.len() < 61_000, "{}", said.len());
    assert_eq!(c.end(), 0);
}

#[test]
fn fmt() {
    let mut c = Client::start("fmt");
    assert_eq!(c.source("fmt", "fn main(){let a=1\n      print(a)}\n"), ("fn main() { let a = 1\n    print(a) }\n".to_string(), false));
    assert_eq!(c.source("fmt", GOOD), (GOOD.to_string(), false));
    let (said, failed) = c.source("fmt", "fn main() { let s = \"abc }\n");
    assert!(failed && said.starts_with("error[D002]") && said.contains("--> source.dy:1:21\n"), "{said}");
    let (said, failed) = c.call("fmt", "{\"path\":\"a.dy\"}");
    assert!(failed && said.starts_with("`fmt` takes `source`"), "{said}");
    assert_eq!(c.end(), 0);
}

#[test]
fn guide() {
    let mut c = Client::start("guide");
    let whole = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/guide.md")).unwrap();
    let (said, failed) = c.call("guide", "{}");
    assert!(!failed && said == whole, "{}", said.len());
    let (said, failed) = c.call("guide", "{\"section\":\"tests\"}");
    assert!(!failed && said.starts_with("## Tests\n") && said.contains("`dyno test file.dy` runs them."), "{said}");
    assert_eq!(said.matches("\n## ").count(), 0, "{said}");
    for name in [" COMMANDS ", "## Commands"] {
        assert_eq!(c.call("guide", &format!("{{\"section\":\"{name}\"}}")).0.lines().next(), Some("## Commands"));
    }
    let (said, failed) = c.call("guide", "{\"section\":\"loops\"}");
    assert!(!failed && said.starts_with("the guide has no section `loops`. It has these:\nNumbers and units\nLimits\n") && said.contains("\nChoices and loops\n") && said.ends_with("\nCommands"), "{said}");
    assert_eq!(c.end(), 0);
}

#[test]
fn replay() {
    let mut c = Client::start("replay");
    let program = c.save("hello.dy", "fn main() {\n    let _ = now()\n    print(\"hi\")\n}\n");
    let exe = c.dir.join(if cfg!(windows) { "hello.exe" } else { "hello" });
    let built = Command::new(env!("CARGO_BIN_EXE_dyno")).arg("build").arg(&program).arg("--record").arg("-o").arg(&exe).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let recording = c.dir.join("hello.rec");
    // RUN names what a program for another machine is started with
    let mut run = if let Ok(r) = std::env::var("RUN") { Command::new(r) } else { Command::new(&exe) };
    if std::env::var("RUN").is_ok() {
        run.arg(&exe);
    }
    assert!(run.env("DYNO_RECORD", &recording).output().unwrap().status.success());
    let (said, failed) = c.call("replay", &format!("{{\"path\":{},\"recording\":{}}}", path(&program), path(&recording)));
    assert!(!failed && said.contains("hi\n") && said.contains("the same run again: ") && said.ends_with("\n`dyno replay` ended with exit code 0"), "{said}");
    // a file that is no recording is an answer of `dyno replay`, and one that is not there is none
    let (said, failed) = c.call("replay", &format!("{{\"path\":{},\"recording\":{}}}", path(&program), path(&program)));
    assert!(!failed && said.contains("is not a recording") && said.ends_with("exit code 1"), "{said}");
    let (said, failed) = c.call("replay", &format!("{{\"path\":{},\"recording\":{}}}", path(&program), path(&c.dir.join("none.rec"))));
    assert!(failed && said.starts_with("can't read "), "{said}");
    let (said, failed) = c.call("replay", &format!("{{\"path\":{}}}", path(&program)));
    assert!(failed && said.starts_with("`recording` is the path of a file"), "{said}");
    assert_eq!(c.end(), 0);
}

#[test]
fn unknown() {
    let mut c = Client::start("unknown");
    // a tool that runs a program is not there
    for tool in ["run", "build", ""] {
        let got = c.ask("tools/call", &format!("{{\"name\":\"{tool}\",\"arguments\":{{\"path\":\"a.dy\"}}}}"));
        assert_eq!(got, format!("\"error\":{{\"code\":-32602,\"message\":\"unknown tool `{tool}`. The tools are check, test, faults, safety, fmt, guide, replay\"}}"));
    }
    assert_eq!(c.ask("resources/list", "{}"), "\"error\":{\"code\":-32601,\"message\":\"this server has no method `resources/list`\"}");
    assert_eq!(c.ask("ping", "{}"), "\"result\":{}");
    assert_eq!(c.end(), 0);
}

#[test]
fn not_json() {
    let mut c = Client::start("not_json");
    for line in ["fn main() {}", "{\"jsonrpc\":\"2.0\",\"id\":1,", "{'id': 1}"] {
        c.line(line);
        assert_eq!(c.next(), "{\"jsonrpc\":\"2.0\",\"id\":null,\"error\":{\"code\":-32700,\"message\":\"this line is not JSON\"}}");
    }
    // JSON that asks for nothing
    c.line("{\"jsonrpc\":\"2.0\",\"id\":7}");
    assert_eq!(c.next(), "{\"jsonrpc\":\"2.0\",\"id\":7,\"error\":{\"code\":-32600,\"message\":\"this is not a request\"}}");
    assert_eq!(c.ask("ping", "{}"), "\"result\":{}");
    assert_eq!(c.end(), 0);
}

#[test]
fn quiet() {
    let mut c = Client::start("quiet");
    // without an id nothing is answered, and nothing is done either
    c.line("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}");
    c.line("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/cancelled\",\"params\":{\"requestId\":1}}");
    c.line("{\"jsonrpc\":\"2.0\",\"method\":\"tools/list\"}");
    c.line("{\"jsonrpc\":\"2.0\",\"method\":\"dyno/nothing\",\"params\":{}}");
    c.line("");
    c.line("{\"jsonrpc\":\"2.0\",\"id\":9,\"result\":{}}");
    assert_eq!(c.ask("ping", "{}"), "\"result\":{}");
    // several in one line: the answers come in one line too
    c.line("[{\"jsonrpc\":\"2.0\",\"id\":\"a\",\"method\":\"ping\"},{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"},{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"nothing\"}]");
    assert_eq!(c.next(), "[{\"jsonrpc\":\"2.0\",\"id\":\"a\",\"result\":{}},{\"jsonrpc\":\"2.0\",\"id\":5,\"error\":{\"code\":-32601,\"message\":\"this server has no method `nothing`\"}}]");
    c.line("[{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}]");
    assert_eq!(c.ask("ping", "{}"), "\"result\":{}");
    assert_eq!(c.end(), 0);
}

#[test]
fn end() {
    // the input ends before anything was asked
    assert_eq!(Client::start("end").end(), 0);
    // and it ends while the last answer is still on its way
    let mut c = Client::start("end_asked");
    c.line(&format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{{\"name\":\"test\",\"arguments\":{{\"source\":{}}}}}}}", quote(GOOD)));
    let Client { mut child, to, from, dir, .. } = c;
    drop(to);
    assert_eq!(child.wait().unwrap().code(), Some(0));
    assert!(from.recv_timeout(Duration::from_secs(30)).unwrap().contains("1 passed, 0 failed"));
    assert!(from.recv_timeout(Duration::from_secs(30)).is_err());
    let _ = std::fs::remove_dir_all(dir);
}
