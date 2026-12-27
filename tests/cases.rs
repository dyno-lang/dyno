//! Runs every case in tests/cases. A case is a program and what it should do:
//!
//!   === name
//!   fn main() { print(1) }
//!   --- out
//!   1
//!
//! The other endings are `--- error CODE text`, `--- panic text`, `--- exit
//! text`, `--- tests` and `--- fails text`. Programs run twice: with the
//! sanitizers and a leak check, and as an optimised build. Those that print or
//! fail run a third time as the code for a microcontroller, with tests/mcu/desk.c
//! as the firmware.
//!
//! All programs are linked into one file per build, because macOS scans every
//! new program the first time it starts.

use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

struct Case {
    name: String,
    code: String,
    kind: String,
    want: String,
}

const BUILDS: [(&str, &[&str]); 3] = [("checked", &["-O1", "-g"]), ("release", &["-O2"]), ("bare", &["-O1", "-g"])];

/// The C compiler for Windows has no sanitizers.
fn sanitizers(name: &str) -> &'static [&'static str] {
    if name != "release" && !windows() { &["-fsanitize=address,undefined", "-fno-sanitize-recover=undefined"] } else { &[] }
}

/// What a microcontroller does in another way: no process can end there, and a
/// motor function that gets stuck inside the interrupt stays there.
const NOT_BARE: [&str; 5] = ["C code that ends the program", "a stuck one goes last", "io: files:", "io: net:", "io: serial:"];

/// The firmware for the tests is written for Unix.
fn bare(c: &Case) -> bool {
    !windows() && matches!(split(&c.kind).0, "out" | "panic" | "exit") && !NOT_BARE.iter().any(|n| c.name.contains(n) || c.kind.contains(n))
}

/// Runs a program that may never end, and gives it a minute.
fn run_for_a_minute(c: &mut Command, dir: &Path, id: &str) -> (i32, String, String) {
    let file = |end: &str| dir.join(format!("{id}.{end}"));
    let mut child = c.stdout(std::fs::File::create(file("out")).unwrap()).stderr(std::fs::File::create(file("err")).unwrap()).spawn().unwrap();
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait().unwrap() {
            Some(s) => break s.code().unwrap_or(-1),
            None if start.elapsed().as_secs() >= 60 => {
                let _ = child.kill();
                let _ = child.wait();
                break -2;
            }
            None => std::thread::sleep(std::time::Duration::from_millis(5)),
        }
    };
    let s = |end: &str| String::from_utf8_lossy(&std::fs::read(file(end)).unwrap()).trim_end().to_string();
    (status, s("out"), s("err"))
}

/// `CC=x86_64-w64-mingw32-gcc RUN=wine64 cargo test` tests Windows from Linux.
fn windows() -> bool {
    cfg!(windows) || cc().contains("mingw")
}

fn read(dir: &Path) -> Vec<Case> {
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    let mut out = vec![];
    for f in files.iter().filter(|f| f.extension().map_or(false, |e| e == "txt")) {
        let text = std::fs::read_to_string(f).unwrap();
        for part in text.split("=== ").skip(1) {
            let (name, rest) = part.split_once('\n').unwrap();
            let (code, end) = rest.split_once("--- ").unwrap_or_else(|| panic!("{name}: no ending"));
            let (kind, want) = end.split_once('\n').unwrap_or((end, ""));
            out.push(Case {
                name: format!("{}: {name}", f.file_stem().unwrap().to_str().unwrap()),
                code: code.into(),
                kind: kind.trim().into(),
                want: want.trim_end().into(),
            });
        }
    }
    out
}

/// `CC=clang cargo test` uses another C compiler.
fn cc() -> String {
    std::env::var("CC").unwrap_or_else(|_| if cfg!(windows) { "gcc" } else { "cc" }.into())
}

fn run(c: &mut Command) -> (i32, String, String) {
    let o = c.output().unwrap();
    let s = |b: &[u8]| String::from_utf8_lossy(b).trim_end().to_string();
    (o.status.code().unwrap_or(-1), s(&o.stdout), s(&o.stderr))
}

fn split(kind: &str) -> (&str, &str) {
    kind.split_once(' ').unwrap_or((kind, ""))
}

/// Checks a case that must not build, or compiles it to an object file.
fn build(c: &Case, i: usize, dir: &Path) -> Result<bool, String> {
    let file = dir.join(format!("case{i}.dy"));
    std::fs::write(&file, &c.code).unwrap();
    let (kind, arg) = split(&c.kind);
    let dyno = || Command::new(env!("CARGO_BIN_EXE_dyno"));
    if kind == "error" {
        let (code, text) = split(arg);
        let (s, _, e) = run(dyno().arg("check").arg(&file));
        if s == 1 && e.contains(&format!("error[{code}]")) && e.contains(text) {
            return Ok(false);
        }
        return Err(format!("wanted error {code} `{text}`, got exit {s}\n{e}"));
    }
    for (name, flags) in BUILDS {
        if name == "bare" && !bare(c) {
            continue;
        }
        let mut d = dyno();
        d.arg("emit").arg(&file);
        if name == "release" {
            d.arg("--release");
        }
        if name == "bare" {
            d.arg("--mcu");
        }
        if matches!(kind, "tests" | "fails") {
            d.arg("--tests");
        }
        let (s, code, e) = run(&mut d);
        if s != 0 {
            return Err(format!("{name}: doesn't build\n{e}"));
        }
        let src = dir.join(format!("{name}{i}.c"));
        std::fs::write(&src, code).unwrap();
        let mut c = Command::new(cc());
        c.args(["-std=gnu11", "-w", "-fwrapv", "-fno-strict-aliasing", "-ffp-contract=off", "-c"]).args(flags).args(sanitizers(name));
        c.arg(format!("-Dmain=case{i}")).arg(&src).arg("-o").arg(src.with_extension("o"));
        // a program with a sensor from C has this one, and they all go into one file
        c.arg(format!("-Ddyno_taken=taken{i}"));
        if name == "bare" {
            // every program has these, and they all go into one file
            c.args(["look", "stop", "failed", "tick", "stack"].map(|f| format!("-Ddyno_{f}={f}{i}")));
            c.arg("-DDY_STACK_ROOM=262144"); // the sanitizers make every call larger
        }
        let (s, _, e) = run(&mut c);
        if s != 0 {
            return Err(format!("{name}: the C code is wrong\n{e}"));
        }
    }
    Ok(true)
}

fn link(dir: &Path, name: &str, flags: &[&str], ids: &[usize]) {
    let mut c = String::from("#include <stdio.h>\n#include <stdlib.h>\n");
    let mut more = vec![];
    if name == "bare" {
        // the second value says whether the firmware has the timer interrupt
        c += "void desk_start(void (*tick)(void));\nvoid *desk_stack(void);\n";
        for i in ids {
            c += &format!("void case{i}_main(void);\nvoid tick{i}(void);\nvoid stack{i}(void *);\n");
        }
        c += "int main(int n, char **a) {\n    switch (atoi(a[1])) {\n";
        for i in ids {
            c += &format!("    case {i}: stack{i}(desk_stack()); desk_start(atoi(a[2]) ? tick{i} : NULL); case{i}_main(); break;\n");
        }
        c += "    default: return 98;\n    }\n    fflush(stdout);\n    return 0;\n}\n";
        more.push(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mcu/desk.c"));
    } else {
        for i in ids {
            c += &format!("int case{i}(int, char **);\n");
        }
        c += "int main(int n, char **a) {\n    switch (atoi(a[1])) {\n";
        for i in ids {
            c += &format!("    case {i}: return case{i}(1, a);\n");
        }
        c += "    }\n    return 98;\n}\n";
    }
    let src = dir.join(format!("{name}.c"));
    std::fs::write(&src, c).unwrap();
    // The names of all the object files are longer than a command may be on
    // Windows, so they go into a file that the compiler reads.
    let objects: String = ids.iter().map(|i| format!("\"{}\"\n", dir.join(format!("{name}{i}.o")).display().to_string().replace('\\', "/"))).collect();
    let list = dir.join(format!("{name}.objects"));
    std::fs::write(&list, objects).unwrap();
    let (s, _, e) = run(Command::new(cc()).args(flags).args(sanitizers(name)).arg(&src).arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/hw.c")).args(more).arg(format!("@{}", list.display())).args(["-lm", "-pthread"]).args(if windows() { &["-static", "-lwinmm", "-lws2_32", "-Wl,--stack,8388608"][..] } else { &[] }).arg("-o").arg(dir.join(name).with_extension(if windows() { "exe" } else { "" })));
    assert!(s == 0, "linking failed\n{e}");
}

/// Runs a case without the C compiler, as `dyno test` does when it can. The
/// result is what the built program gave, or why the case can only be built.
fn direct(c: &Case, i: usize, dir: &Path, built: &(i32, String, String)) -> Result<Option<String>, String> {
    let mut d = Command::new(env!("CARGO_BIN_EXE_dyno"));
    d.arg(if matches!(split(&c.kind).0, "tests" | "fails") { "test" } else { "run" }).arg(dir.join(format!("case{i}.dy"))).arg("--direct");
    let got = run_for_a_minute(&mut d, dir, &format!("{i}-direct"));
    if got.0 == 4 {
        let why = got.2.split_once(" is not run directly: ").map_or(got.2.as_str(), |w| w.1);
        return Ok(Some(why.to_string()));
    }
    // how many calls fit on the stack is up to the C compiler, so a program
    // that fills it ends somewhere else here, or not at all. It still ends by
    // itself: well, or the way the built one did
    if got != *built && built.2.contains("the stack is full") && (got.0 == 0 || got.0 == built.0) {
        // Another function may be the one that notices. But a function looks
        // at the stack in one place: the same name from two lines is wrong,
        // and so are two names from one line. (Two anonymous functions with
        // the same parameters have one name: give them different ones.)
        let said = |e: &str| {
            let l = e.lines().find(|l| l.contains("called itself too deeply"))?;
            let (at, rest) = l.split_once('`')?;
            Some((at.to_string(), rest.split('`').next()?.to_string()))
        };
        match (said(&built.2), said(&got.2)) {
            (Some(a), Some(b)) if (a.0 == b.0) != (a.1 == b.1) => {}
            _ => return Ok(Some("the stack is full at another depth".into())),
        }
    }
    if got != *built {
        return Err(format!("run directly it does something else than built
built: exit {}
{}
{}
directly: exit {}
{}
{}", built.0, built.1, built.2, got.0, got.1, got.2));
    }
    Ok(None)
}

fn start(c: &Case, i: usize, dir: &Path) -> Result<Option<String>, String> {
    let (kind, arg) = split(&c.kind);
    let mut only_built = None;
    for (name, tick) in [("checked", ""), ("release", ""), ("bare", "1"), ("bare", "0")] {
        // without the interrupt nothing notices a program that is stuck
        if name == "bare" && (!bare(c) || (tick == "0" && arg.contains("stopped: a motor was on"))) {
            continue;
        }
        // DYNO_LEAKS counts what is left at a normal end. The sanitizer on Linux
        // would also count after a panic, where nothing is freed on purpose.
        let exe = dir.join(name).with_extension(if windows() { "exe" } else { "" });
        let mut p = if let Ok(r) = std::env::var("RUN") { Command::new(r) } else { Command::new(&exe) };
        if std::env::var("RUN").is_ok() {
            p.arg(&exe);
        }
        p.arg(i.to_string()).env("DYNO_LEAKS", "1").env("ASAN_OPTIONS", "detect_leaks=0");
        if name == "bare" {
            p.arg(tick);
        }
        let (s, o, e) = if name == "bare" { run_for_a_minute(&mut p, dir, &format!("{i}-{tick}")) } else { run(&mut p) };
        // a microcontroller has one way out for text, and one way to end badly
        let good = match kind {
            "panic" | "exit" if name == "bare" => s == 101 && o.contains(arg) && o.starts_with(&c.want),
            "out" => s == 0 && o == c.want,
            "tests" => s == 0 && (c.want.is_empty() || o.replace(&format!("case{i}.dy"), "case.dy") == c.want),
            "fails" | "exit" => s == 1 && e.contains(arg),
            "panic" => s == 101 && e.contains(arg) && (c.want.is_empty() || o == c.want),
            k => panic!("{}: unknown ending `{k}`", c.name),
        };
        if !good {
            return Err(format!("{name}: exit {s}\nwanted {kind} {arg}\n{}\ngot\n{o}\n{e}", c.want));
        }
        if name == "checked" {
            only_built = direct(c, i, dir, &(s, o, e))?;
        }
    }
    Ok(only_built)
}

/// Why a case was only built, without the names that differ from case to case.
fn reason(why: &str) -> String {
    let mut out = String::new();
    for (k, part) in why.split('`').enumerate() {
        out += if k % 2 == 0 { part } else { "`..`" };
    }
    out
}

fn each<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(vec![]);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    return;
                }
                let r = f(i);
                out.lock().unwrap().push((i, r));
            });
        }
    });
    let mut v = out.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

#[test]
fn cases() {
    let all = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases"));
    let only = std::env::var("ONLY").unwrap_or_default();
    let all: Vec<Case> = all.into_iter().filter(|c| c.name.contains(&only)).collect();
    let dir = std::env::temp_dir().join(format!("dyno-cases-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut results = each(all.len(), |i| build(&all[i], i, &dir));
    let ids: Vec<usize> = (0..all.len()).filter(|&i| matches!(results[i], Ok(true))).collect();
    let on_chip: Vec<usize> = ids.iter().copied().filter(|&i| bare(&all[i])).collect();
    each(BUILDS.len(), |b| match BUILDS[b].0 {
        "bare" if on_chip.is_empty() => {}
        "bare" => link(&dir, "bare", BUILDS[b].1, &on_chip),
        name => link(&dir, name, BUILDS[b].1, &ids),
    });
    // how many cases of each file also ran without C, and why the others did not
    let mut ways: std::collections::BTreeMap<String, (usize, std::collections::BTreeMap<String, usize>)> = Default::default();
    for (k, r) in each(ids.len(), |k| start(&all[ids[k]], ids[k], &dir)).into_iter().enumerate() {
        let group = ways.entry(all[ids[k]].name.split(':').next().unwrap().to_string()).or_default();
        match &r {
            Ok(None) => group.0 += 1,
            Ok(Some(why)) => *group.1.entry(reason(why)).or_default() += 1,
            Err(_) => {}
        }
        results[ids[k]] = r.map(|_| true);
    }
    for (file, (both, built)) in &ways {
        let why: Vec<String> = built.iter().map(|(w, n)| format!("{n} {w}")).collect();
        println!("{file}: {both} ran both ways{}{}", if why.is_empty() { "" } else { ", built only: " }, why.join(", "));
    }
    let _ = std::fs::remove_dir_all(&dir);
    let bad: Vec<String> = results.iter().zip(&all).filter_map(|(r, c)| r.as_ref().err().map(|e| format!("--- {}\n{e}\n", c.name))).collect();
    println!("{} cases, {} failed", all.len(), bad.len());
    assert!(bad.is_empty(), "\n{}\n{} of {} cases failed", bad.join("\n"), bad.len(), all.len());
}

/// The tests inside the examples give the same lines run directly and built.
#[test]
fn examples() {
    let mut files = vec![];
    let mut dirs = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("examples")];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|e| e == "dy") && std::fs::read_to_string(&p).unwrap().contains("\ntest \"") {
                files.push(p);
            }
        }
    }
    files.sort();
    let mut both = 0;
    for f in &files {
        let way = |flag: &str| run(Command::new(env!("CARGO_BIN_EXE_dyno")).arg("test").arg(f).arg(flag));
        let direct = way("--direct");
        if direct.0 == 4 {
            println!("built only: {}", direct.2);
            continue;
        }
        assert_eq!(direct, way("--built"), "{}", f.display());
        both += 1;
    }
    println!("{both} of {} examples with tests ran both ways", files.len());
    assert!(both > 0);
}
