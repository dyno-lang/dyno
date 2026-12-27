mod ast;
mod check;
mod diag;
mod family;
mod fmt;
mod gen;
mod hir;
mod lexer;
mod lsp;
mod machine;
mod mcp;
mod parser;
mod run;
mod safety;
mod settings;
mod starter;
mod tape;
mod units;

use ast::Program;
use diag::*;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const RUNTIME: &str = include_str!("../runtime/dyno.h");
const GUIDE: &str = include_str!("../docs/guide.md");

const HELP: &str = "\
dyno 0.5.0

  dyno run file.dy            build a program and run it. Its settings come
                              after `--`: dyno run file.dy -- speed=0.2m/s
  dyno build file.dy          build a program
  dyno test file.dy           run the tests in a file
  dyno check file.dy          look for mistakes without building
  dyno safety file.dy         every motor with its rules, and what is left of
                              them while a sensor is quiet
  dyno replay file.dy run.rec play a recorded run again, without the robot
  dyno emit file.dy           print the C code
  dyno hw file.dy             write a C file to start from, file_hw.c, with a
                              function for every motor and sensor
  dyno lib file.dy            build a library for C and C++ from its `export fn`
  dyno mcu file.dy            write C code for a microcontroller: file.c and file.h
  dyno ros2 file.dy           write a ROS 2 package with the program as a node
  dyno sim file.dy            build the program for a simulator: a Python module
                              that takes its motors, sensors and clock from Python
  dyno fmt file.dy            put a file into the standard layout
  dyno lsp                    for an editor: mistakes as you type, types, declarations
  dyno mcp                    for an AI agent: check, test, faults, safety, fmt,
                              replay and guide
  dyno guide                  print the whole language on one page

C files, objects and libraries after the program are linked into it, for
`extern fn`.

options
  -o name      name of the program that `build` writes, of the library, of
               the files for a microcontroller, or of the ROS 2 package
  --release    optimise, and stop checking whole numbers for overflow
  --native     use every instruction this computer has; the last digit
               of a float can then differ from other computers
  --sanitize   build with the address and undefined behaviour sanitizers
  --record     let `run` and `build` make a program that writes its run to a
               file: the one that DYNO_RECORD names, or run-DATE-TIME.rec
  --host-clock take the time from `double dyno_now(void)` and
               `void dyno_sleep(double seconds)` in the linked C code
  --faults     let `test` run every test again with one sensor gone wrong:
               quiet, frozen or jumping, from the moment a motor is first on
  --built      let `test` build the tests into a program first, as it does
               by itself when they need C code
  --direct     let `test` run the tests without building, or say why it can't
  --tests      let `emit` print the test program
  --lib        let `emit` print the library
  --mcu        let `emit` print the code for a microcontroller
  --shared     let `lib` build a shared library, with the C files after the
               program in it
  --python     the same, and a Python module that calls it
  --sim        let `emit` print the program as `sim` builds it
  --json       print mistakes as JSON, one per line
  --check      let `fmt` change nothing, and say which files it would change
";

fn load(path: &Path, src: &mut Sources, units: &mut parser::Units, out: &mut Program, seen: &mut HashSet<PathBuf>) -> Result<(), String> {
    // WASI can't say what the full name of a file is
    #[cfg(target_family = "wasm")]
    let key = path.to_path_buf();
    #[cfg(not(target_family = "wasm"))]
    let key = path.canonicalize().map_err(|e| format!("can't read {}: {e}", path.display()))?;
    if !seen.insert(key) {
        return Ok(());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    if text.len() > u32::MAX as usize / 2 {
        return Err(format!("{} is too large", path.display()));
    }
    let id = src.files.len() as u32;
    src.files.push((path.display().to_string(), text.clone()));
    // imports come first, so that their units are known here
    for line in text.lines() {
        if let Some(n) = line.strip_prefix("use ") {
            let n = n.split("//").next().unwrap().trim();
            if !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                load(&path.with_file_name(format!("{n}.dy")), src, units, out, seen)?;
            }
        }
    }
    let r = parser::Parser::new(&text, id, units).and_then(|mut p| p.program(out));
    r.map_err(|d| if JSON.get().copied().unwrap_or(false) { src.json(&d) } else { src.render(&d) })
}

static JSON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Copies a C file into the one folder of a package, and with it every file
/// that it includes by a path from its own folder, such as
/// `#include "../drivers/sts.h"`. In the package they stand side by side, so
/// those lines get the bare name.
fn bring(from: &Path, src: &Path, own: &[String], there: &mut HashMap<String, PathBuf>) {
    let cant = |e: std::io::Error| -> ! { fail(&format!("can't read {}: {e}", from.display())) };
    let name = from.file_name().unwrap_or_else(|| fail(&format!("{} is not a file", from.display()))).to_string_lossy().into_owned();
    let full = from.canonicalize().unwrap_or_else(|e| cant(e));
    match there.get(&name) {
        Some(other) if *other == full => return,
        Some(other) => fail(&format!("a package keeps its C files in one folder, and two of these are called {name}: {} and {}", other.display(), full.display())),
        None => {}
    }
    there.insert(name.clone(), full);
    let bytes = std::fs::read(from).unwrap_or_else(|e| cant(e));
    let mut out = String::new();
    for line in std::str::from_utf8(&bytes).unwrap_or("").split_inclusive('\n') {
        let rest = line.trim_start().strip_prefix('#').and_then(|l| l.trim_start().strip_prefix("include")).and_then(|l| l.trim_start().strip_prefix('"'));
        if let Some((path, _)) = rest.and_then(|r| r.split_once('"')) {
            let file = from.parent().unwrap_or(Path::new("")).join(path);
            let bare = Path::new(path).file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
            if own.contains(&bare) || file.is_file() {
                if !own.contains(&bare) {
                    bring(&file, src, own, there);
                }
                out.push_str(&line.replacen(&format!("\"{path}\""), &format!("\"{bare}\""), 1));
                continue;
            }
        }
        out.push_str(line);
    }
    // a file that is no text is copied as it is
    let to = src.join(&name);
    let done = if out.is_empty() { std::fs::write(&to, &bytes) } else { std::fs::write(&to, out) };
    done.unwrap_or_else(|e| fail(&format!("can't write {}: {e}", to.display())));
}

/// Stops before anything is written over a file that is not from here. `arm.c`
/// is what `dyno mcu arm.dy` writes, and often also the C code of the robot.
fn only_own(files: &[PathBuf]) {
    for f in files {
        let Ok(had) = std::fs::read(f) else { continue };
        let had = String::from_utf8_lossy(&had);
        let signs = ["Made by `dyno ", "Written by `dyno ", RUNTIME.lines().next().unwrap_or_default()];
        if !had.trim().is_empty() && !signs.iter().any(|s| had.contains(s)) {
            fail(&format!("{} is there already, and it was not made by dyno, so nothing was written\n  = fix: give the new files another name with `-o`, or move that one", f.display()));
        }
    }
}

/// Writes the package: the program as C, the node around it, and what colcon
/// needs to build them.
#[allow(clippy::too_many_arguments)]
fn ros2(at: &Path, name: &str, file: &str, linked: &[String], release: bool, code: &str, header: &str, node: &gen::Node) {
    let write = |to: PathBuf, text: &str| std::fs::write(&to, text).unwrap_or_else(|e| fail(&format!("can't write {}: {e}", to.display())));
    let src = at.join("src");
    std::fs::create_dir_all(&src).unwrap_or_else(|e| fail(&format!("can't make the folder {}: {e}", src.display())));
    let mut sources = format!("src/{name}_node.cpp src/{name}.dy.c");
    let own = [format!("{name}.dy.c"), format!("{name}_node.cpp"), format!("{name}.h")];
    let mut there = HashMap::new();
    for l in linked {
        let to = Path::new(l).file_name().unwrap_or_else(|| fail(&format!("{l} is not a file")));
        if own.iter().any(|taken| to.to_string_lossy() == *taken) {
            fail(&format!("the package has a {} of its own. Give {l} another name", to.to_string_lossy()));
        }
        bring(Path::new(l), &src, &own, &mut there);
        write!(sources, " src/{}", to.to_string_lossy()).unwrap();
    }
    let from = Path::new(file).file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
    let mut packages: Vec<&str> = node.topics.iter().filter_map(|t| t[2].split('/').next()).collect();
    packages.sort();
    packages.dedup();
    let find: String = packages.iter().map(|p| format!("find_package({p} REQUIRED)\n")).collect();
    let targets: String = packages.iter().map(|p| format!(" ${{{p}_TARGETS}}")).collect();
    write(src.join(format!("{name}.dy.c")), code);
    write(src.join(format!("{name}.h")), header);
    write(src.join(format!("{name}_node.cpp")), &node.cpp);
    write(
        at.join("CMakeLists.txt"),
        &format!(
            "# Written by `dyno ros2 {from}`. Change {from} and run it again.
cmake_minimum_required(VERSION 3.8)
project({name} C CXX)

if(NOT CMAKE_CXX_STANDARD)
  set(CMAKE_CXX_STANDARD 17)
endif()
set(CMAKE_C_STANDARD 11)

find_package(ament_cmake REQUIRED)
find_package(rclcpp REQUIRED)
{find}find_package(Threads REQUIRED)

add_executable({name}_node {sources})
# {name}.dy.c is the program as C. Dyno has checked it, and it counts on these flags.
set_source_files_properties(src/{name}.dy.c PROPERTIES COMPILE_OPTIONS \"-w;-fwrapv;-fno-strict-aliasing;-ffp-contract=off{}\")
target_link_libraries({name}_node m Threads::Threads rclcpp::rclcpp{targets})

install(TARGETS {name}_node DESTINATION lib/${{PROJECT_NAME}})

ament_package()
",
            if release { ";-O3" } else { "" }
        ),
    );
    // this one is yours: who looks after the package, and its licence
    let package = at.join("package.xml");
    if !package.exists() {
        let depends: String = packages.iter().map(|p| format!("  <depend>{p}</depend>\n")).collect();
        write(
            package,
            &format!(
                "<?xml version=\"1.0\"?>
<package format=\"3\">
  <name>{name}</name>
  <version>0.0.0</version>
  <description>{from} as a ROS 2 node</description>
  <maintainer email=\"you@example.com\">you</maintainer>
  <license>TODO</license>

  <buildtool_depend>ament_cmake</buildtool_depend>

  <depend>rclcpp</depend>
{depends}
  <export>
    <build_type>ament_cmake</build_type>
  </export>
</package>
"
            ),
        );
    }
    println!("{} is a ROS 2 package now. Its node is `{name}_node`, with these topics:", at.display());
    let wide = node.topics.iter().map(|t| t[1].len()).max().unwrap_or(0);
    // several motors or sensors can be in one message
    let mut said: Vec<&[String]> = vec![];
    for t in &node.topics {
        if !said.contains(&&t[..3]) {
            println!("  {:<3}  {:<wide$}  {}", t[0], t[1], t[2]);
            said.push(&t[..3]);
        }
    }
    if !node.params.is_empty() {
        println!("and these parameters:");
        let wide = node.params.iter().map(|p| p[0].len()).max().unwrap_or(0);
        for p in &node.params {
            println!("  {:<wide$}  {}", p[0], p[2]);
        }
    }
}

/// Whether `dyno test` runs the tests itself when nothing in them needs C.
/// With `false` it builds them every time, and `--direct` asks for this way.
const TESTS_RUN_DIRECTLY: bool = true;

/// Is the program built for Windows? Also when it is built somewhere else,
/// with CC=x86_64-w64-mingw32-gcc.
fn for_windows() -> bool {
    cfg!(windows) || std::env::var("CC").is_ok_and(|c| c.contains("mingw"))
}

fn main() {
    // A program that runs in here and calls itself deeply needs a deep stack.
    #[cfg(not(target_family = "wasm"))]
    let direct = std::env::args().any(|a| a == "test" || a == "--direct");
    // Every other command goes down a program that is nested, and the stack that
    // a system gives by itself can be as small as a megabyte.
    #[cfg(not(target_family = "wasm"))]
    if !direct {
        if let Ok(t) = std::thread::Builder::new().stack_size(64 << 20).spawn(start) {
            exit(if t.join().is_ok() { 0 } else { 101 });
        }
    }
    #[cfg(not(target_family = "wasm"))]
    if direct {
        for mb in [1024, 256, 64] {
            run::STACK.store(mb << 20, std::sync::atomic::Ordering::Relaxed);
            if let Ok(t) = std::thread::Builder::new().stack_size(mb << 20).spawn(start) {
                exit(if t.join().is_ok() { 0 } else { 101 });
            }
        }
        run::STACK.store(0, std::sync::atomic::Ordering::Relaxed);
    }
    // WebAssembly has no threads. Its one stack starts at the address it was
    // linked with and ends at zero, so a place on it says how much there is.
    // A program gets 1 MB of it to call itself in: the browser keeps a stack
    // of its own next to this one, and that one must not be the first to fill.
    #[cfg(target_family = "wasm")]
    {
        let here = 0u8;
        run::STACK.store((&here as *const u8 as usize).min(1 << 20), std::sync::atomic::Ordering::Relaxed);
    }
    start()
}

fn start() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "fmt") {
        fmt::main(&args[1..]);
    }
    let mut flags = HashSet::new();
    let mut rest = vec![];
    let mut output = None;
    // what comes after `--` is for the program: its settings, as `name=value`
    let mut given: Option<Vec<String>> = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--" => {
                given = Some(it.by_ref().collect());
            }
            "-o" => output = it.next(),
            "--release" | "--native" | "--sanitize" | "--json" | "--tests" | "--host-clock" | "--lib" | "--mcu" | "--sim" | "--shared" | "--python" | "--record" | "--built" | "--direct" | "--faults" => {
                flags.insert(a);
            }
            "-h" | "--help" => {
                print!("{HELP}");
                return;
            }
            "-V" | "--version" => {
                println!("{}", HELP.lines().next().unwrap_or_default());
                return;
            }
            _ if a.starts_with('-') => fail(&format!("unknown option {a}\n\n{HELP}")),
            _ => rest.push(a),
        }
    }
    if rest.len() == 1 && rest[0] == "lsp" {
        lsp::serve();
    }
    if rest.len() == 1 && rest[0] == "mcp" {
        mcp::serve();
    }
    if rest.len() == 1 && rest[0] == "guide" {
        print!("{GUIDE}");
        return;
    }
    if rest.first().is_some_and(|c| c == "help") {
        print!("{HELP}");
        return;
    }
    let commands = ["run", "build", "test", "check", "safety", "emit", "hw", "lib", "mcu", "ros2", "sim", "replay"];
    if let Some(cmd) = rest.first().filter(|c| !commands.contains(&c.as_str())) {
        let near = commands.iter().chain(&["fmt", "guide"]).find(|c| check::close(c, cmd));
        let near = near.map_or(String::new(), |c| format!("\n  = fix: did you mean `dyno {c}`?"));
        fail(&format!("there is no command `{cmd}`{near}\n`dyno help` lists them"));
    }
    let [cmd, file, linked @ ..] = rest.as_slice() else {
        if let Some(cmd) = rest.first() {
            fail(&format!("`dyno {cmd}` needs a file: `dyno {cmd} file.dy`"));
        }
        fail(HELP);
    };
    if given.is_some() && cmd != "run" {
        fail("what comes after `--` is given to the program that `dyno run` starts. A built program takes it itself: `./program name=value`");
    }
    let given = given.unwrap_or_default();
    let faults = flags.contains("--faults");
    if faults && (cmd != "test" || flags.contains("--built")) {
        fail("`--faults` goes with `dyno test`, and runs the tests inside `dyno`: it can't go with `--built`");
    }
    // a replay has the recording where the C code would be, and needs none
    let replay = cmd == "replay";
    let (recording, linked) = match (replay, linked) {
        (true, [r]) => (Some(r.clone()), &[][..]),
        (true, _) => fail("`dyno replay` takes the program and one recording: `dyno replay file.dy run.rec`"),
        _ => (None, linked),
    };
    let tape = match (replay, flags.contains("--record")) {
        (true, _) => gen::Tape::Replay,
        (_, true) => gen::Tape::Record,
        _ => gen::Tape::No,
    };
    if tape != gen::Tape::No && flags.contains("--host-clock") {
        fail("a recording has the time of the computer's own clock in it, so it can't be made or played with `--host-clock`");
    }
    // against a simulator the motors, the sensors and the clock come from Python
    let sim = cmd == "sim" || (cmd == "emit" && flags.contains("--sim"));
    if tape == gen::Tape::Record && sim {
        fail("a recording has the time of the computer's own clock in it, and a program that is built for a simulator has the simulator's. `--record` goes with `run` and `build`");
    }
    if tape == gen::Tape::Record && !matches!(cmd.as_str(), "run" | "build") {
        fail("`--record` goes with `run` and `build`");
    }
    JSON.set(flags.contains("--json")).unwrap();
    let path = Path::new(file);
    let mut src = Sources::default();
    let mut program = Program::default();
    if let Err(e) = load(path, &mut src, &mut parser::Units::default(), &mut program, &mut HashSet::new()) {
        fail(&e);
    }
    if let Err(d) = family::expand(&mut program) {
        fail(&if flags.contains("--json") { src.json(&d) } else { src.render(&d) });
    }
    let mut ck = check::Checker::new();
    let testing = cmd == "test" || (cmd == "emit" && flags.contains("--tests"));
    ck.files = src.files.iter().map(|f| f.0.clone()).collect();
    ck.program(&program);
    if testing && ck.errors.is_empty() {
        // the recordings that tests give to the sensors
        for (at, span) in ck.recordings.clone() {
            match tape::read(&at) {
                Ok(r) => {
                    // the test starts with what that run was started with
                    for (name, value) in &r.settings {
                        let no = match ck.settings.iter().position(|s| s.name == *name) {
                            Some(k) => settings::read(&ck, k, value).err().map(|w| settings::why(&ck, &src, k, &w)),
                            None => Some("the program has no such setting now".to_string()),
                        };
                        if let Some(no) = no {
                            ck.errors.push(*diag("D064", span, format!("{at} was made with `{name}={value}`, and the program doesn't take that: {no}")));
                        }
                    }
                    ck.tapes.push(r)
                }
                Err(e) => ck.errors.push(*diag("D064", span, e)),
            }
        }
    }
    let mcu = cmd == "mcu" || (cmd == "emit" && flags.contains("--mcu"));
    let ros = cmd == "ros2";
    if mcu && ck.errors.is_empty() {
        ck.errors = ck.needs_system();
    }
    if matches!(cmd.as_str(), "run" | "build" | "lib" | "sim") && for_windows() && ck.errors.is_empty() {
        ck.errors = ck.needs_unix();
    }
    if ck.errors.is_empty() && (mcu || sim || matches!(cmd.as_str(), "run" | "build" | "ros2" | "replay")) {
        match program.funcs.iter().find(|f| f.name == "main") {
            None if mcu || ros || sim => {}
            None => fail(&format!("{file} has no `fn main()`")),
            Some(f) if !f.params.is_empty() || !f.generics.is_empty() => {
                ck.errors.push(*diag("D018", f.span, "`main` takes no values"));
            }
            _ => {}
        }
    }
    if !ck.errors.is_empty() {
        let mut v: Vec<String> = vec![];
        for e in &mut ck.errors {
            for n in &mut e.notes {
                *n = src.places(n, e.span);
            }
            v.push(if flags.contains("--json") { src.json(e) } else { src.render(e) });
        }
        if !flags.contains("--json") {
            let n = v.len();
            v.push(format!("{n} mistake{}", if n == 1 { "" } else { "s" }));
        }
        fail(&v.join("\n"));
    }
    if cmd == "check" {
        return;
    }
    if cmd == "safety" {
        print!("{}", safety::report(&program, &ck, &src, flags.contains("--json")));
        return;
    }
    if cmd == "hw" {
        let stem = path.file_stem().unwrap().to_string_lossy();
        let at = PathBuf::from(output.unwrap_or_else(|| format!("{stem}_hw.c")));
        let own = at.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let program_name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let made = gen::generate(&mut ck, &src, false, false, Some("hw"), gen::For::C, gen::Tape::No);
        let Some(text) = starter::file(&program_name, &own, &made.header, &program.funcs, MATH) else {
            fail(&format!("{file} has no motor, no sensor and no `extern fn`, so it needs no C file"));
        };
        // somebody may have filled one in already
        let new = std::fs::OpenOptions::new().write(true).create_new(true).open(&at);
        match new.and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes())) {
            Ok(()) => println!("{} has a function for every motor and sensor. Fill it in, and run it with\n  dyno run {file} {}", at.display(), at.display()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => fail(&format!("{} is there already, and stays as it is\n  = fix: name another file with `-o`", at.display())),
            Err(e) => fail(&format!("can't write {}: {e}", at.display())),
        }
        return;
    }
    let as_lib = mcu || ros || sim || cmd == "lib" || (cmd == "emit" && flags.contains("--lib"));
    // `-o out/arm` writes out/arm.h and out/libarm.a
    let lib_at = PathBuf::from(output.clone().unwrap_or_else(|| path.file_stem().unwrap().to_string_lossy().into_owned()));
    let lib_name = lib_at.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    if as_lib {
        let mut exported = program.funcs.iter().filter(|f| f.role == ast::Role::Export).peekable();
        let main = program.funcs.iter().any(|f| f.name == "main");
        if exported.peek().is_none() && !((mcu || ros || sim) && main) {
            if mcu || ros || sim {
                fail(&format!("{file} has no `fn main()` and exports nothing. {} needs one of them to call", if mcu { "The firmware" } else if ros { "The node" } else { "Python" }));
            }
            fail(&format!("{file} exports nothing. Write `export fn` before the functions that C may call"));
        }
        if mcu && !linked.is_empty() {
            fail("`dyno mcu` takes the program alone. Its C code is built with your firmware");
        }
        // every library has these
        let taken = ["dyno_look", "dyno_stop", "dyno_failed", "dyno_now", "dyno_sleep", "dyno_tick", "dyno_stack", "dyno_write", "dyno_halt"];
        let exported: Vec<_> = exported.collect();
        if let Some(f) = exported.iter().find(|f| taken.contains(&format!("{}_{}", gen::c_word(&lib_name), f.name).as_str())) {
            fail(&format!("`{}` would get a name that every library has. Give this one another name with `-o`", f.name));
        }
        // in C a library has `name_dyno_look` and two more like it
        if let Some(f) = exported.iter().find(|f| taken[..3].contains(&f.name.as_str())) {
            fail(&format!("`{}` is a name that every library has. Give the function another one", f.name));
        }
        // and one for a simulator has four more, for Python
        if let Some(f) = exported.iter().find(|f| sim && ["dyno_give", "dyno_how", "dyno_said", "dyno_lost"].contains(&f.name.as_str())) {
            fail(&format!("`{}` is a name that every library for a simulator has. Give the function another one", f.name));
        }
    }
    let next = |end: &str| lib_at.with_file_name(format!("{lib_name}.{end}"));
    match cmd.as_str() {
        "mcu" => only_own(&[next("c"), next("h")]),
        "lib" if flags.contains("--python") => only_own(&[next("h"), next("py")]),
        "lib" => only_own(&[next("h")]),
        "sim" => only_own(&[next("py")]),
        "ros2" => only_own(&[lib_at.join("CMakeLists.txt"), lib_at.join(format!("src/{lib_name}_node.cpp")), lib_at.join(format!("src/{lib_name}.h")), lib_at.join(format!("src/{lib_name}.dy.c"))]),
        _ => {}
    }
    // a shared library is complete, so the C code of the motors and sensors is in it
    let shared = cmd == "sim" || (cmd == "lib" && (flags.contains("--shared") || flags.contains("--python")));
    if cmd == "lib" && !shared && !linked.is_empty() {
        fail("`dyno lib` takes the program alone. Its C code is linked where the library is used, or goes into the library with `--shared`");
    }
    if ros {
        // the name of a ROS 2 package
        if !lib_name.starts_with(|c: char| c.is_ascii_lowercase()) || !lib_name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            fail(&format!("`{lib_name}` can't be the name of a ROS 2 package: small letters, digits and `_`, and a letter first. Give it another one with `-o`"));
        }
        if let Some(l) = linked.iter().find(|l| ![".c", ".cc", ".cpp"].iter().any(|end| l.ends_with(end))) {
            fail(&format!("{l} is not C or C++ code. What comes after the program is built with the package"));
        }
        // an `extern fn` that is no motor and no sensor isn't a topic
        if let (true, Some(f)) = (linked.is_empty(), program.funcs.iter().find(|f| f.ext && f.role == ast::Role::Plain)) {
            fail(&format!("`{}` is an `extern fn`, and the node has no C code for it. Put the C file after the program: `dyno ros2 {file} hw.c`", f.name));
        }
    }
    if matches!(cmd.as_str(), "lib" | "mcu" | "sim") {
        if let Some(dir) = lib_at.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).unwrap_or_else(|e| fail(&format!("can't make the folder {}: {e}", dir.display())));
        }
    }
    if testing && program.tests.is_empty() {
        println!("{file} has no tests");
        return;
    }
    // Tests run right here when nothing in them needs C. `--built` builds them
    // as a program, and `--direct` says why when a file has to be built.
    // As WebAssembly `dyno` has no C compiler to call, so `run` and `test` are
    // always the direct way there.
    let direct = flags.contains("--direct") || (cfg!(target_family = "wasm") && matches!(cmd.as_str(), "run" | "test") && !flags.contains("--built"));
    if (direct && cmd != "test" && cmd != "run") || (flags.contains("--built") && cmd != "test") {
        fail("`--built` and `--direct` go with `test`");
    }
    let direct = direct || faults;
    if direct && flags.contains("--built") {
        fail("`--built` and `--direct` are the two ways to run tests, so only one of them goes with `test`");
    }
    if direct || (cmd == "test" && TESTS_RUN_DIRECTLY && !flags.contains("--built")) {
        let able = if !linked.is_empty() {
            Err("C code is linked into it".to_string())
        } else if let Some(f) = flags.iter().find(|f| !["--direct", "--json", "--faults"].contains(&f.as_str())) {
            Err(format!("`{f}` is about the built program"))
        } else {
            run::able(&ck, testing)
        };
        match able {
            Ok(()) => exit(if testing { run::tests(&mut ck, &src, faults) } else { run::main(&mut ck, &src, &given) }),
            Err(why) if direct => {
                eprintln!("{file} is not run directly: {why}");
                exit(4)
            }
            Err(_) => {}
        }
    }
    let release = flags.contains("--release");
    let use_ = if mcu { gen::For::Mcu } else if ros { gen::For::Ros2 } else if sim { gen::For::Sim } else { gen::For::C };
    let gen::Made { tape: has, wrong, settings, body, header, python, node, .. } = gen::generate(&mut ck, &src, testing, release, as_lib.then_some(lib_name.as_str()), use_, tape);
    if let Some(r) = &recording {
        same_program(r, file, &has);
    }
    if !wrong.is_empty() {
        fail(&wrong.join("\n"));
    }
    let settings = format!("{settings}{}{}", if flags.contains("--host-clock") || sim { "#define DY_HOST_CLOCK\n" } else { "" }, if mcu { "#define DY_BARE\n" } else { "" });
    let code = format!("{settings}{}{RUNTIME}\n{body}", if release { "" } else { "#define DY_CHECKED\n" });
    if cmd == "emit" {
        print!("{code}");
        return;
    }
    if let Some(node) = node {
        let node = node.unwrap_or_else(|wrong| fail(&format!("{}\n{file} can't be a ROS 2 node as it is", wrong.join("\n"))));
        ros2(&lib_at, &lib_name, file, linked, release, &code, &header, &node);
        return;
    }
    if mcu {
        for (end, text) in [("c", &code), ("h", &header)] {
            let at = lib_at.with_file_name(format!("{lib_name}.{end}"));
            std::fs::write(&at, text).unwrap_or_else(|e| fail(&format!("can't write {}: {e}", at.display())));
        }
        return;
    }
    if cfg!(target_family = "wasm") {
        fail(&format!("`dyno {cmd}` gives the program to a C compiler, and as WebAssembly `dyno` can't start one. `dyno run` and `dyno test` run a program without it here, and `dyno emit` prints the C code"));
    }
    let dir = scratch();
    let c = dir.join("main.c");
    std::fs::write(&c, code).unwrap_or_else(|e| fail(&format!("can't write {}: {e}", c.display())));
    let cc = std::env::var("CC").unwrap_or_else(|_| if cfg!(windows) { "gcc" } else { "cc" }.into());
    let windows = for_windows();
    let exe = match (cmd.as_str(), output) {
        ("lib" | "sim", _) if windows => lib_at.with_file_name(format!("{lib_name}.dll")),
        ("lib" | "sim", _) => lib_at.with_file_name(format!("lib{lib_name}.{}", if cfg!(target_os = "macos") { "dylib" } else { "so" })),
        ("build", Some(o)) => PathBuf::from(o),
        ("build", None) => PathBuf::from(format!("{}{}", path.file_stem().unwrap().to_string_lossy(), if windows { ".exe" } else { "" })),
        _ => dir.join(if windows { "main.exe" } else { "main" }),
    };
    let mut k = Command::new(&cc);
    k.args(["-std=gnu11", "-w", "-fwrapv", "-fno-strict-aliasing"]).arg(if release { "-O3" } else { "-O0" });
    let write = |name: String, text: &str| {
        let at = lib_at.with_file_name(name);
        if let Err(e) = std::fs::write(&at, text) {
            eprintln!("can't write {}: {e}", at.display());
            let _ = std::fs::remove_dir_all(&dir);
            exit(2)
        }
    };
    if cmd == "lib" && !shared {
        let clean = |code: i32| -> ! {
            let _ = std::fs::remove_dir_all(&dir);
            exit(code)
        };
        let object = dir.join(format!("{lib_name}.o"));
        let archive = lib_at.with_file_name(format!("lib{lib_name}.a"));
        if flags.contains("--sanitize") {
            k.args(["-g", "-fsanitize=address,undefined", "-fno-sanitize-recover=undefined"]);
        }
        if !windows {
            k.arg("-fPIC"); // so that it can also go into a shared library
        }
        match k.args(["-pthread", "-c"]).arg(&c).arg("-o").arg(&object).output() {
            Err(e) => {
                eprintln!("can't run the C compiler `{cc}`: {e}");
                clean(2)
            }
            Ok(r) if !r.status.success() => {
                eprintln!("the C compiler rejected the generated code. This is a bug in dyno:\n{}", String::from_utf8_lossy(&r.stderr));
                clean(3)
            }
            _ => {}
        }
        // `x86_64-w64-mingw32-gcc` comes with `x86_64-w64-mingw32-ar`
        let ar = std::env::var("AR").unwrap_or_else(|_| match cc.strip_suffix("gcc") {
            Some(tools) if tools.ends_with('-') => format!("{tools}ar"),
            _ => "ar".into(),
        });
        let _ = std::fs::remove_file(&archive);
        match Command::new(&ar).arg("rcs").arg(&archive).arg(&object).output() {
            Err(e) => {
                eprintln!("can't run `{ar}` to make the library: {e}");
                clean(2)
            }
            Ok(r) if !r.status.success() => {
                eprintln!("can't write {}:\n{}", archive.display(), String::from_utf8_lossy(&r.stderr));
                clean(2)
            }
            _ => {}
        }
        write(format!("{lib_name}.h"), &header);
        clean(0)
    }
    if flags.contains("--native") {
        k.arg(if cfg!(target_arch = "aarch64") { "-mcpu=native" } else { "-march=native" });
    } else {
        // `a * b + c` is rounded once on some chips and twice on others, unless
        // the compiler is told to leave it as two steps
        k.arg("-ffp-contract=off");
    }
    if flags.contains("--sanitize") {
        k.args(["-g", "-fsanitize=address,undefined", "-fno-sanitize-recover=undefined"]);
    }
    if shared {
        k.arg("-shared");
        if !windows {
            k.arg("-fPIC");
        }
        if cfg!(target_os = "linux") && !windows {
            k.arg("-Wl,--no-undefined"); // a missing motor should show here, not when the library is loaded
            if sim {
                // A sensor may have the name of a function that Python has loaded
                // already, such as `time`. The program calls its own.
                k.arg("-Wl,-Bsymbolic");
            }
        }
    }
    k.arg(&c).args(linked).arg("-o").arg(&exe).args(["-lm", "-pthread"]);
    if windows {
        // nothing to install next to the program, and as much stack as elsewhere
        k.args(["-static", "-lwinmm", "-lws2_32"]);
        if !shared {
            k.arg("-Wl,--stack,8388608");
        }
    }
    let r = k.output();
    let clean = |code: i32| -> ! {
        let _ = std::fs::remove_dir_all(&dir);
        exit(code)
    };
    match r {
        Err(e) => {
            eprintln!("can't run the C compiler `{cc}`: {e}");
            clean(2)
        }
        Ok(r) if !r.status.success() => {
            if !linked.is_empty() || program.funcs.iter().any(|f| f.ext) {
                let said = String::from_utf8_lossy(&r.stderr);
                // the usual reason: the C file with the motors and sensors wasn't given
                let mut missing: Vec<&str> = program.funcs.iter().filter(|f| f.ext).filter_map(|f| f.name.split('\'').next()).collect();
                missing.sort();
                missing.dedup();
                // `"_name"` on a Mac, `name' with GNU ld, `symbol: name` with lld
                missing.retain(|n| {
                    ["\"_", "`", ": "].iter().any(|q| {
                        let at = format!("{q}{n}");
                        said.match_indices(&at).any(|(i, _)| !said[i + at.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
                    })
                });
                if !missing.is_empty() && said.contains("ndefined") {
                    let names: Vec<String> = missing.iter().map(|n| format!("`{n}`")).collect();
                    eprintln!("{} {} declared here, but no C code has {}", names.join(", "), if names.len() == 1 { "is" } else { "are" }, if names.len() == 1 { "it" } else { "them" });
                    let how = if shared && !sim { " --shared" } else { "" };
                    eprintln!("  = fix: put the C file after the program: `dyno {cmd} {file} hw.c{how}`. `dyno test` needs none, there `given` says what a sensor reads");
                    if linked.is_empty() {
                        eprintln!("  = fix: `dyno hw {file}` writes such a file to start from");
                    }
                    clean(3)
                }
                eprintln!("linking with the C code failed:\n{said}");
                clean(3)
            }
            eprintln!("the C compiler rejected the generated code. This is a bug in dyno:\n{}", String::from_utf8_lossy(&r.stderr));
            clean(3)
        }
        _ => {}
    }
    if !shared && !windows {
        let mut names: Vec<String> = program.funcs.iter().filter(|f| f.ext && f.role == ast::Role::Plain).map(|f| f.name.clone()).collect();
        names.retain(|n| !MATH.contains(&n.as_str()) && !n.strip_suffix('f').is_some_and(|n| MATH.contains(&n)));
        names.sort();
        names.dedup();
        let found = if names.is_empty() { Ok(vec![]) } else { from_the_system(&cc, &exe, linked, &names) };
        let said = match found {
            Ok(v) if v.is_empty() => None,
            Ok(v) => {
                let (list, one) = (v.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", "), v.len() == 1);
                Some(format!("{list} {} declared with `extern fn`, but no C code given here has {}: {} would come from the system\n  = fix: write the C function yourself, in a file after the program. An `extern fn` has no rules, so it has to be code that can be read. Only the math of the C library needs no file: `pow`, `fmod`, `hypot` and the like", if one { "is" } else { "are" }, if one { "it" } else { "them" }, if one { "it" } else { "they" }))
            }
            Err(e) => Some(e),
        };
        if let Some(said) = said {
            eprintln!("{said}");
            let _ = std::fs::remove_file(&exe);
            clean(3)
        }
    }
    if sim {
        write(format!("{lib_name}.py"), &python);
        clean(0)
    }
    if shared {
        write(format!("{lib_name}.h"), &header);
        if flags.contains("--python") {
            write(format!("{lib_name}.py"), &python);
        }
        clean(0)
    }
    if cmd == "build" {
        clean(0)
    }
    let mut run = Command::new(&exe);
    run.args(&given);
    if let Some(r) = &recording {
        run.env("DYNO_REPLAY", r);
    }
    match run.status() {
        Ok(s) => clean(s.code().unwrap_or_else(|| {
            eprintln!("the program was stopped by the system ({s})");
            134
        })),
        Err(e) => {
            eprintln!("can't start the program: {e}");
            clean(2)
        }
    }
}

/// Played with a program that has a function from C differently, the numbers
/// of a recording would mean something else.
fn same_program(recording: &str, file: &str, has: &[String]) {
    let r = tape::read(recording).unwrap_or_else(|e| fail(&e));
    if let Some((then, now)) = tape::clash(&r.head, has) {
        fail(&format!("{recording} was made with another program: there it is `{then}`, and in {file} it is `{now}`"));
    }
}

/// A new folder for the C code and the program that is built from it. The
/// temporary folder can be everyone's, so the name can't be guessed, a folder
/// that is there already is never used, and only this user can open it.
fn scratch() -> PathBuf {
    use std::hash::{BuildHasher, Hasher};
    for _ in 0..100 {
        let n = std::collections::hash_map::RandomState::new().build_hasher().finish();
        let dir = std::env::temp_dir().join(format!("dyno-{n:016x}"));
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut new = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
        match new.create(&dir) {
            Ok(()) => return dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => fail(&format!("can't write to {}: {e}", dir.display())),
        }
    }
    fail(&format!("can't make a folder in {}", std::env::temp_dir().display()))
}

/// What a program may take from the C library without a C file of its own:
/// the math, which can do nothing but give a number back.
const MATH: &[&str] = &[
    "acos", "asin", "atan", "atan2", "cos", "sin", "tan", "acosh", "asinh", "atanh", "cosh", "sinh", "tanh", "exp", "exp2", "expm1", "ilogb", "ldexp", "log",
    "log10", "log1p", "log2", "logb", "scalbn", "scalbln", "cbrt", "fabs", "hypot", "pow", "sqrt", "erf", "erfc", "lgamma", "tgamma", "ceil", "floor",
    "nearbyint", "rint", "lrint", "llrint", "round", "lround", "llround", "trunc", "fmod", "remainder", "copysign", "nextafter", "fdim", "fmax", "fmin", "fma",
    "abs", "labs", "llabs",
];

/// The names among `names` that the linked program takes from a shared
/// library that wasn't given: the system's. An `extern fn` has no rules, so
/// it has to be C code that somebody wrote and put after the program.
fn from_the_system(cc: &str, exe: &Path, linked: &[String], names: &[String]) -> Result<Vec<String>, String> {
    // the `nm` that belongs to the compiler, when it is one for another machine
    let mut tools = vec![];
    tools.extend(std::env::var("NM").ok());
    for end in ["gcc", "cc", "clang"] {
        if let Some(pre) = cc.strip_suffix(end).filter(|p| p.ends_with('-')) {
            tools.push(format!("{pre}nm"));
        }
    }
    tools.extend(["nm".to_string(), "llvm-nm".to_string()]);
    let symbols = |file: &Path, more: &[&str]| -> Option<Vec<(String, bool)>> {
        for t in &tools {
            let Ok(r) = Command::new(t).arg("-P").args(more).arg(file).output() else { continue };
            if !r.status.success() {
                continue;
            }
            let out = String::from_utf8_lossy(&r.stdout).into_owned();
            // `name U`, `_name T 1000 0`, and `name@GLIBC_2.29 U` from GNU nm
            return Some(out.lines().filter_map(|l| {
                let mut w = l.split_whitespace();
                let (n, kind) = (w.next()?, w.next()?);
                Some((n.split('@').next().unwrap().to_string(), kind != "U"))
            }).collect());
        }
        None
    };
    let Some(mine) = symbols(exe, &[]) else {
        return Err(format!("can't look into the program with `nm`, so nothing says where {} comes from. Set NM to the `nm` of your C compiler", names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")));
    };
    let has = |all: &[(String, bool)], n: &str, defined: bool| all.iter().any(|(s, d)| *d == defined && (s == n || s.strip_prefix('_') == Some(n)));
    let mut missing: Vec<String> = names.iter().filter(|n| has(&mine, n, false) && !has(&mine, n, true)).cloned().collect();
    // a shared library that was given has them too, and one named with `-l` can't be looked into
    if linked.iter().any(|l| l.starts_with('-')) {
        return Ok(vec![]);
    }
    for l in linked.iter().filter(|l| l.ends_with(".so") || l.ends_with(".dylib") || l.contains(".so.")) {
        for more in [&["-g"][..], &["-D"][..]] {
            if let Some(theirs) = symbols(Path::new(l), more) {
                missing.retain(|n| !has(&theirs, n, true));
            }
        }
    }
    Ok(missing)
}

fn fail(m: &str) -> ! {
    eprintln!("{}", m.trim_end());
    exit(1)
}
