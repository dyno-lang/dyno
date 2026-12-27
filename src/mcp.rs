//! `dyno mcp` gives the compiler to an AI agent as tools, in the Model Context
//! Protocol: one JSON message on each line of stdin, and one on each line of
//! stdout. A tool starts this same `dyno` again with the command it stands
//! for, so a program that never ends, or one that breaks the compiler, costs
//! one answer and not the server. No tool runs a program: a program can read
//! files and open sockets.
use crate::lsp::{map, parse, text, J};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{exit, Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The versions of the protocol that this server speaks, the newest last.
const VERSIONS: [&str; 3] = ["2024-11-05", "2025-03-26", "2025-06-18"];

const TOOLS: [&str; 7] = ["check", "test", "faults", "safety", "fmt", "guide", "replay"];

/// The name a program gets in the folder of its call when it came as text.
const SOURCE: &str = "source.dy";

/// The most that a tool gives back of what `dyno` printed.
const KEEP: usize = 60_000;

/// A `dyno` that has printed this much is in a loop, and is stopped.
const MOST: u64 = 4 << 20;

// ---- what the tools are ----

fn tool(name: &str, about: &str, takes: &[(&str, &str)], needs: &[&str]) -> J {
    let takes = takes.iter().map(|(k, about)| (k.to_string(), map([("type", text("string")), ("description", text(about))]))).collect();
    let mut schema = vec![("type".to_string(), text("object")), ("properties".to_string(), J::Map(takes))];
    if !needs.is_empty() {
        schema.push(("required".to_string(), J::List(needs.iter().map(|n| text(n)).collect())));
    }
    map([("name", text(name)), ("description", text(about)), ("inputSchema", J::Map(schema))])
}

/// The list that a client shows to its model. The model may never have seen
/// Dyno, so each tool says what Dyno is and when the tool is the one to call.
fn tools() -> J {
    let path = "A `.dy` file, by its full path or from the folder the server was started in. What it brings in with `use` is read from the folder it is in.";
    let source = "The program as text, in place of `path`. It stands alone: a `use` line finds no file.";
    let names: Vec<&str> = sections().iter().map(|s| s.0).collect();
    let section = format!("The name of one section, case ignored: {}. Without it the answer is the whole guide. With a name that is not in this list the answer is the list.", names.join("; "));
    let long = crate::GUIDE.lines().count() / 100 * 100;
    J::List(vec![
        tool(
            "check",
            "Looks for mistakes in a program written in Dyno, a programming language for robots with units and limits in its types. \
             Call it after every change to Dyno code. It builds nothing and runs nothing. Give `path` or `source`. \
             The answer has one line of JSON for each mistake, with `code`, `message`, `file`, `line`, `col` and `fix`, or it says that there are none.",
            &[("path", path), ("source", source)],
            &[],
        ),
        tool(
            "test",
            "Runs the tests of a program written in Dyno, a programming language for robots with units and limits in its types. \
             A test is a `test \"name\" { ... }` block in the file of the program. Tests touch no disk, no network and no robot: \
             the clock is not the real one, and a test says itself what a sensor reads. Call it when `check` finds no mistakes. Give `path` or `source`. \
             The answer is what `dyno test` printed: `ok` or `FAIL` for each test, the line and both sides of an `assert` that failed, \
             and a last line with the exit code, 0 when every test passed and 1 when one failed or the program has mistakes. \
             Tests that are not done after 60 seconds are stopped.",
            &[("path", path), ("source", source)],
            &[],
        ),
        tool(
            "faults",
            "Runs the tests of a program written in Dyno, a programming language for robots with units and limits in its types, \
             and then every test again with one sensor gone wrong: quiet, frozen at its last reading, or jumping between far too high and far too low, \
             from the moment a motor is first on. Call it when the tests pass, to see what the motors do when a sensor fails. Give `path` or `source`. \
             The answer is what `dyno test --faults` printed: for each test and each fault one line that says when the motors were off, \
             and a `<-` on the lines to look at: a motor that was still on, a test that never came to its end, or a panic. \
             A marked line is no mistake by itself. It is a question: should the program have noticed? A run is stopped after 60 seconds.",
            &[("path", path), ("source", source)],
            &[],
        ),
        tool(
            "safety",
            "Lists every motor of a program written in Dyno, a programming language for robots with units and limits in its types: \
             its range, its `off` value, each of its rules, the sensors each rule asks, and what is left of a rule while one of those sensors has no reading. \
             Call it when you have written or changed a `motor fn` or a `sensor fn`, and read `worth_a_look`. It runs nothing. Give `path` or `source`. \
             The answer is one JSON object with `motors`, `sensors`, `off_order` and `worth_a_look`, or the mistakes of a program that has some. \
             It is read off the declarations: it doesn't say that the rules are the right ones for the robot.",
            &[("path", path), ("source", source)],
            &[],
        ),
        tool(
            "fmt",
            "Puts a program written in Dyno, a programming language for robots with units and limits in its types, into the standard layout, as `dyno fmt` does. \
             Call it before you save Dyno code or show it. It changes spaces, indents and blank lines, and never what the program means. \
             The answer is the whole program in that layout, or the mistake that keeps it from being laid out, such as a text that is never closed.",
            &[("source", "The program as text.")],
            &["source"],
        ),
        tool(
            "guide",
            &format!(
                "Gives the guide to Dyno, a programming language for robots with units and limits in its types: the whole language on one page, with examples. \
                 Read it before you write or change Dyno code. The whole guide has about {long} lines, so ask for one `section` where that is enough."
            ),
            &[("section", &section)],
            &[],
        ),
        tool(
            "replay",
            "Plays a recorded run of a program again without the robot, as `dyno replay` does. Dyno is a programming language for robots, \
             and a program that was built with `--record` writes everything that reaches it from outside to a file. \
             Call it to see what a program did in a run that went wrong, or whether a changed program still does the same with the same readings. \
             The answer is what the program printed, a line that says whether this was the same run and how it ended, \
             and a last line with the exit code, 0 for the same run and 1 when the program does something else now. \
             A replay opens no file and no socket, and the C code of the robot doesn't run in it. It needs a C compiler, and is stopped after 60 seconds.",
            &[("path", "The program, a `.dy` file."), ("recording", "The file that the run was written to, such as `run-20261225-140312.rec`.")],
            &["path", "recording"],
        ),
    ])
}

// ---- starting dyno again ----

/// A `dyno` that a tool started, when it is over.
struct Ran {
    /// what it printed, stdout and stderr in the order they came
    said: String,
    /// its exit code, if it came to its end by itself
    code: Option<i32>,
    /// how it ended, in words that go after its name
    end: String,
}

impl Ran {
    /// What it printed, and under it how it ended.
    fn told(&self, cmd: &str) -> String {
        format!("{}{}`dyno {cmd}` {}", self.said, if self.said.is_empty() { "" } else { "\n" }, self.end)
    }
}

/// A new folder for one call, made like the one that `scratch` in main.rs
/// makes: a name that can't be guessed, never a folder that is there already,
/// and only this user can open it. Here a folder that can't be made costs the
/// call and not the server.
fn folder() -> Result<PathBuf, String> {
    use std::hash::{BuildHasher, Hasher};
    // TMPDIR can be a path from the folder the server is in, and `dyno` is not always started there
    let temp = std::env::current_dir().map_or_else(|_| std::env::temp_dir(), |here| here.join(std::env::temp_dir()));
    for _ in 0..100 {
        let n = std::collections::hash_map::RandomState::new().build_hasher().finish();
        let dir = temp.join(format!("dyno-mcp-{n:016x}"));
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut new = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
        match new.create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("can't write to {}: {e}", dir.display())),
        }
    }
    Err(format!("can't make a folder in {}", temp.display()))
}

/// Stops a `dyno`, and with it the C compiler or the built program that it
/// may be waiting for.
fn stop(child: &mut Child) {
    // Windows finds what a program started from the program, so it goes last there
    #[cfg(windows)]
    let _ = Command::new("taskkill").args(["/F", "/T", "/PID", &child.id().to_string()]).output();
    let _ = child.kill();
    // It leads a group of its own, and what it started is in that group. The
    // number stays its own until `wait`, so this reaches no other group.
    #[cfg(unix)]
    let _ = Command::new("kill").args(["-s", "KILL", "--", &format!("-{}", child.id())]).output();
    let _ = child.wait();
}

/// What a `dyno` printed to a file. Of more than `KEEP` bytes only the start
/// and the end are read, so a program that printed in a loop costs no memory.
fn printed(at: &Path) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("\r\n", "\n").trim_end().to_string();
    let mut file = std::fs::File::open(at)?;
    let all = file.metadata()?.len();
    if all <= KEEP as u64 {
        let mut whole = vec![];
        file.read_to_end(&mut whole)?;
        return Ok(text(&whole));
    }
    let (mut head, mut tail) = (vec![0; KEEP / 2], vec![0; KEEP / 2]);
    file.read_exact(&mut head)?;
    file.seek(SeekFrom::End(-(KEEP as i64 / 2)))?;
    file.read_exact(&mut tail)?;
    // whole lines, where the lines are short enough for that
    let lo = head.iter().rposition(|b| *b == b'\n').filter(|at| head.len() - at < 1000).map_or(head.len(), |at| at + 1);
    let hi = tail.iter().position(|b| *b == b'\n').filter(|at| *at < 1000).map_or(0, |at| at + 1);
    Ok(format!("{}\n[{} bytes are left out here]\n{}", text(&head[..lo]), all - (lo + tail.len() - hi) as u64, text(&tail[hi..])))
}

/// Starts this `dyno` again and waits until it is over, `limit` seconds at
/// most. What it prints goes to a file in `dir`, and what it builds on the
/// way goes there too, so nothing of it is left when `dir` is removed. With
/// `inside` it is started in `dir`.
fn run(args: &[&str], dir: &Path, inside: bool, limit: u64) -> Result<Ran, String> {
    let exe = std::env::current_exe().map_err(|e| format!("can't find the `dyno` that is running: {e}"))?;
    let at = dir.join("said");
    let cant = |e: std::io::Error| format!("can't write {}: {e}", at.display());
    let file = std::fs::File::create(&at).map_err(cant)?;
    let (again, mine) = (file.try_clone().map_err(cant)?, file.try_clone().map_err(cant)?);
    let mut k = Command::new(exe);
    // stdin is where the client talks, and only the server may read it
    k.args(args).stdin(Stdio::null()).stdout(file).stderr(again);
    k.env("TMPDIR", dir).env("TMP", dir).env("TEMP", dir);
    if inside {
        k.current_dir(dir);
    }
    // a group of its own, so that it can be stopped together with what it starts
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut k, 0);
    let mut child = k.spawn().map_err(|e| format!("can't start `dyno` again: {e}"))?;
    let until = Instant::now() + Duration::from_secs(limit);
    let mut nap = 1;
    let (code, end) = loop {
        let why = match child.try_wait() {
            Ok(Some(s)) => match s.code() {
                Some(code) => break (Some(code), format!("ended with exit code {code}")),
                None => break (None, format!("was stopped by the system ({s})")),
            },
            Err(e) => Some(format!("nothing says whether it is still running: {e}")),
            Ok(None) if mine.metadata().is_ok_and(|m| m.len() > MOST) => Some(format!("it had printed more than {} MB", MOST >> 20)),
            Ok(None) if Instant::now() >= until => Some(format!("it was not done after {limit} s")),
            Ok(None) => None,
        };
        if let Some(why) = why {
            stop(&mut child);
            break (None, format!("was stopped: {why}"));
        }
        std::thread::sleep(Duration::from_millis(nap));
        nap = (nap * 2).min(10);
    };
    let said = printed(&at).map_err(|e| format!("can't read {}: {e}", at.display()))?;
    Ok(Ran { said, code, end })
}

// ---- the tools ----

/// A file that a tool got by its path, the way `dyno` takes it.
fn file(args: &J, key: &str) -> Result<String, String> {
    let Some(path) = args.get(key).str() else {
        return Err(format!("`{key}` is the path of a file, as text"));
    };
    std::fs::File::open(path).map_err(|e| format!("can't read {path}: {e}"))?;
    // so that a name with `-` in front is not taken for an option
    Ok(if path.starts_with('-') { format!("./{path}") } else { path.to_string() })
}

/// The program that a tool got by its path. Only a `.dy` file is one, so no
/// tool shows a line of a file that is something else.
fn program(args: &J) -> Result<String, String> {
    match args.get("path").str() {
        Some(path) if !path.ends_with(".dy") => Err(format!("`path` is a `.dy` file, and {path} is not one")),
        _ => file(args, "path"),
    }
}

/// The `## ` headings of the guide, and where the line of each one starts.
fn sections() -> Vec<(&'static str, usize)> {
    let (mut all, mut at, mut code) = (vec![], 0, false);
    for line in crate::GUIDE.split_inclusive('\n') {
        // a `## ` in an example is not a heading
        code ^= line.starts_with("```");
        if let (false, Some(name)) = (code, line.strip_prefix("## ")) {
            all.push((name.trim(), at));
        }
        at += line.len();
    }
    all
}

fn guide(section: &J) -> Result<String, String> {
    let want = match section {
        J::Null => "",
        J::Str(s) => s.trim_start_matches('#').trim(),
        _ => return Err("`section` is the name of a section, as text".into()),
    };
    if want.is_empty() {
        return Ok(crate::GUIDE.to_string());
    }
    let all = sections();
    Ok(match all.iter().position(|s| s.0.eq_ignore_ascii_case(want)) {
        Some(i) => crate::GUIDE[all[i].1..all.get(i + 1).map_or(crate::GUIDE.len(), |next| next.1)].trim_end().to_string(),
        None => format!("the guide has no section `{want}`. It has these:\n{}", all.iter().map(|s| s.0).collect::<Vec<_>>().join("\n")),
    })
}

/// A tool that starts `dyno`, with the folder of this call.
fn started(name: &str, args: &J, dir: &Path) -> Result<String, String> {
    if name == "fmt" {
        let Some(source) = args.get("source").str() else {
            return Err("`fmt` takes `source`: the program as text".into());
        };
        let at = dir.join(SOURCE);
        std::fs::write(&at, source).map_err(|e| format!("can't write {}: {e}", at.display()))?;
        let ran = run(&["fmt", SOURCE], dir, true, 20)?;
        return match ran.code {
            Some(0) => std::fs::read_to_string(&at).map_err(|e| format!("can't read {}: {e}", at.display())),
            // the program can't be laid out, and `dyno fmt` has said why
            Some(2) if !ran.said.is_empty() => Err(ran.said),
            _ => Err(ran.told("fmt")),
        };
    }
    if name == "replay" {
        let (program, recording) = (program(args)?, file(args, "recording")?);
        let ran = run(&["replay", &program, &recording], dir, false, 60)?;
        return if matches!(ran.code, Some(0 | 1)) { Ok(ran.told("replay")) } else { Err(ran.told("replay")) };
    }
    let (program, inside) = match (args.get("path"), args.get("source")) {
        (J::Str(_), J::Null) => (program(args)?, false),
        (J::Null, J::Str(source)) => {
            let at = dir.join(SOURCE);
            std::fs::write(&at, source).map_err(|e| format!("can't write {}: {e}", at.display()))?;
            (SOURCE.to_string(), true)
        }
        _ => return Err(format!("`{name}` takes one of these two: `path`, a `.dy` file, or `source`, the program as text")),
    };
    if name == "faults" {
        let ran = run(&["test", "--faults", &program], dir, inside, 60)?;
        return if matches!(ran.code, Some(0 | 1)) { Ok(ran.told("test --faults")) } else { Err(ran.told("test --faults")) };
    }
    if name == "test" {
        let ran = run(&["test", &program], dir, inside, 60)?;
        // a test that fails is an answer. A `dyno` that broke or was stopped is none
        return if matches!(ran.code, Some(0 | 1)) { Ok(ran.told("test")) } else { Err(ran.told("test")) };
    }
    if name == "safety" {
        let ran = run(&["safety", "--json", &program], dir, inside, 20)?;
        // a program with mistakes has no report, and `dyno` has said which they are
        return if matches!(ran.code, Some(0 | 1)) && !ran.said.is_empty() { Ok(ran.said) } else { Err(ran.told("safety")) };
    }
    let ran = run(&["check", "--json", &program], dir, inside, 20)?;
    match ran.code {
        Some(0) if ran.said.is_empty() => Ok("no mistakes".into()),
        Some(0 | 1) => Ok(ran.said),
        _ => Err(ran.told("check")),
    }
}

/// One call of a tool: `Ok` with its answer, or `Err` with why it has none.
fn call(name: &str, args: &J) -> Result<String, String> {
    if name == "guide" {
        return guide(args.get("section"));
    }
    let dir = folder()?;
    let said = started(name, args, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    said
}

// ---- the messages ----

fn wrong(id: &J, code: i32, why: &str) -> J {
    map([("jsonrpc", text("2.0")), ("id", id.clone()), ("error", map([("code", J::Num(code as f64)), ("message", text(why))]))])
}

/// The answer to one message, or `None` where there is none to give.
fn answer(m: &J) -> Option<J> {
    let id = m.get("id");
    let Some(method) = m.get("method").str() else {
        // an answer to something that this server never asked
        if matches!(m, J::Map(all) if all.iter().any(|x| x.0 == "result" || x.0 == "error")) {
            return None;
        }
        return Some(wrong(id, -32600, "this is not a request"));
    };
    // without an id nobody waits for an answer
    if *id == J::Null {
        return None;
    }
    let params = m.get("params");
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").str().unwrap_or("");
            let version = VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[2]);
            Ok(map([("protocolVersion", text(version)), ("capabilities", map([("tools", map([]))])), ("serverInfo", map([("name", text("dyno")), ("version", text(env!("CARGO_PKG_VERSION")))]))]))
        }
        "ping" => Ok(map([])),
        "tools/list" => Ok(map([("tools", tools())])),
        "tools/call" => match params.get("name").str() {
            Some(name) if TOOLS.contains(&name) => {
                let (said, failed) = match call(name, params.get("arguments")) {
                    Ok(said) => (said, false),
                    Err(why) => (why, true),
                };
                Ok(map([("content", J::List(vec![map([("type", text("text")), ("text", J::Str(said))])])), ("isError", J::Bool(failed))]))
            }
            name => Err((-32602, format!("unknown tool `{}`. The tools are {}", name.unwrap_or(""), TOOLS.join(", ")))),
        },
        _ => Err((-32601, format!("this server has no method `{method}`"))),
    };
    Some(match result {
        Ok(result) => map([("jsonrpc", text("2.0")), ("id", id.clone()), ("result", result)]),
        Err((code, why)) => wrong(id, code, &why),
    })
}

pub fn serve() -> ! {
    // every tool starts `dyno` again, and nothing can be started from in there
    if cfg!(target_family = "wasm") {
        eprintln!("`dyno mcp` is not available as WebAssembly: its tools start `dyno` again, and that can't be done from in there");
        exit(2)
    }
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let mut out = std::io::stdout();
    loop {
        let mut line = vec![];
        // the end of the input is how a client says that it is done
        if !input.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            exit(0)
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let said = match parse(&line) {
            None => Some(wrong(&J::Null, -32700, "this line is not JSON")),
            // several messages in one line, which a client of 2025-03-26 may send
            Some(J::List(all)) if !all.is_empty() => {
                let answers: Vec<J> = all.iter().filter_map(answer).collect();
                (!answers.is_empty()).then_some(J::List(answers))
            }
            Some(m) => answer(&m),
        };
        if let Some(said) = said {
            let mut s = String::new();
            said.write(&mut s);
            s.push('\n');
            // a client that has closed the pipe is gone, and the next read ends the server
            let _ = out.write_all(s.as_bytes());
            let _ = out.flush();
        }
    }
}
