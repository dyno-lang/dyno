//! What `dyno` does around the C compiler: where an `extern fn` may come
//! from, and where the C code is put while it is built.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(c: &mut Command) -> (i32, String, String) {
    let o = c.output().unwrap();
    let s = |b: &[u8]| String::from_utf8_lossy(b).trim_end().to_string();
    (o.status.code().unwrap_or(-1), s(&o.stdout), s(&o.stderr))
}

fn dyno() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyno"))
}

fn room(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-link-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let f = dir.join(name);
    std::fs::write(&f, text).unwrap();
    f
}

const LEAVES: &str = "extern fn _exit(code: i32)\nextern fn alarm(seconds: u32) -> u32\nfn main() {\n    if alarm(0) > 5 { _exit(0) }\n    print(\"here\")\n}\n";

#[test]
fn from_the_system() {
    let dir = room("system");
    let p = file(&dir, "leaves.dy", LEAVES);
    let out = dir.join("leaves");
    let (code, _, said) = run(dyno().arg("build").arg(&p).arg("-o").arg(&out));
    assert_eq!(code, 3, "{said}");
    assert!(said.contains("`_exit`, `alarm` are declared with `extern fn`, but no C code given here has them"), "{said}");
    assert!(!out.exists());
    let (code, _, said) = run(dyno().arg("run").arg(&p));
    assert_eq!(code, 3, "{said}");
    // a test build is a program too
    let t = file(&dir, "tested.dy", "extern fn raise(sig: i32) -> i32\ntest \"t\" { assert raise(0) == 0 }\nfn main() {}\n");
    let (code, _, said) = run(dyno().arg("test").arg(&t));
    assert!(code == 3 && said.contains("`raise` is declared with `extern fn`, but no C code given here has it"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn written_by_someone() {
    let dir = room("own");
    // names that the system has too, as C code of the program's own
    let p = file(&dir, "own.dy", "extern fn alarm(seconds: u32) -> u32\nextern fn ualarm(a: u32, b: u32) -> u32\nfn main() {\n    if alarm(0) + ualarm(0, 0) == 0 { print(\"here\") }\n}\n");
    let c = file(&dir, "own.c", "#include <stdint.h>\nuint32_t alarm(uint32_t s) { return s; }\nuint32_t ualarm(uint32_t a, uint32_t b) { return a + b; }\n");
    let (code, out, said) = run(dyno().arg("run").arg(&p).arg(&c));
    assert!(code == 0 && out == "here", "{code} {out} {said}");
    // as an object and as an archive
    let cc = std::env::var("CC").unwrap_or("cc".into());
    let o = dir.join("own.o");
    assert!(Command::new(&cc).args(["-w", "-c"]).arg(&c).arg("-o").arg(&o).status().unwrap().success());
    let (code, out, said) = run(dyno().arg("run").arg(&p).arg(&o));
    assert!(code == 0 && out == "here", "{code} {out} {said}");
    let a = dir.join("libown.a");
    if Command::new("ar").arg("rcs").arg(&a).arg(&o).status().is_ok_and(|s| s.success()) {
        let (code, out, said) = run(dyno().arg("run").arg(&p).arg(&a));
        assert!(code == 0 && out == "here", "{code} {out} {said}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn math_needs_no_file() {
    let dir = room("math");
    let p = file(&dir, "math.dy", "extern fn pow(a: float, b: float) -> float\nextern fn fmax(a: m, b: m) -> m\nextern fn powf(a: f32, b: f32) -> f32\nfn main() { print(\"{pow(2.0, 10.0)} {fmax(3m, 40cm)}\") }\n");
    let (code, out, said) = run(dyno().arg("run").arg(&p));
    assert!(code == 0 && out == "1024.0 3 m", "{code} {out} {said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The folder with the C code has a name that can't be known before, is new
/// each time, and is closed to other users.
#[test]
fn scratch_folder() {
    let dir = room("scratch");
    let tmp = dir.join("tmp");
    std::fs::create_dir(&tmp).unwrap();
    // the program says what is in the temporary folder while it runs
    let p = file(&dir, "look.dy", "extern fn look()\nfn main() { look() }\n");
    let c = file(
        &dir,
        "look.c",
        "#include <dirent.h>\n#include <stdio.h>\n#include <stdlib.h>\nvoid look(void) {\n    DIR *d = opendir(getenv(\"TMPDIR\"));\n    for (struct dirent *e; d && (e = readdir(d));) if (e->d_name[0] != '.') puts(e->d_name);\n}\n",
    );
    let mut names = vec![];
    for _ in 0..3 {
        let mut k = dyno();
        k.env("TMPDIR", &tmp).arg("run").arg(&p).arg(&c);
        // the folder is looked at while the program is there, from the outside
        let mut child = k.stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut out = String::new();
        std::io::Read::read_to_string(child.stdout.as_mut().unwrap(), &mut out).unwrap();
        assert!(child.wait().unwrap().success());
        let name = out.trim().to_string();
        let rest = name.strip_prefix("dyno-").unwrap_or_else(|| panic!("{name}"));
        assert!(rest.len() == 16 && rest.bytes().all(|b| b.is_ascii_hexdigit()), "{name}");
        names.push(name);
        // and gone afterwards
        assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0);
    }
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 3, "{names:?}");

    // only this user can open it
    let c = file(
        &dir,
        "mode.c",
        "#include <dirent.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <sys/stat.h>\nvoid look(void) {\n    char path[4096];\n    struct stat s;\n    DIR *d = opendir(getenv(\"TMPDIR\"));\n    for (struct dirent *e; d && (e = readdir(d));) {\n        if (e->d_name[0] == '.') continue;\n        snprintf(path, sizeof path, \"%s/%s\", getenv(\"TMPDIR\"), e->d_name);\n        if (!stat(path, &s)) printf(\"%o\\n\", (unsigned)(s.st_mode & 0777));\n    }\n}\n",
    );
    let (code, out, said) = run(dyno().env("TMPDIR", &tmp).arg("run").arg(&p).arg(&c));
    assert!(code == 0 && out == "700", "{code} {out} {said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What `dyno` writes next to a program can have the name of a file that
/// somebody wrote by hand: `arm.c` is where the C code of a robot often is.
#[test]
fn files_of_others() {
    let dir = room("others");
    let p = file(&dir, "arm.dy", "type P = 0..=9\nmotor fn go(p: P)\n    when true\n    off 0\nexport fn start() { go(3) }\n");
    let hw = file(&dir, "hw.c", "#include <stdint.h>\nvoid go(int64_t p) { (void)p; }\n");
    let mine = "// my own\n";
    let (arm, hw, p) = (dir.join("arm"), hw.to_str().unwrap().to_string(), p.to_str().unwrap().to_string());
    let made: [(&[&str], &str); 5] = [(&["mcu", &p], "arm.c"), (&["mcu", &p], "arm.h"), (&["lib", &p], "arm.h"), (&["lib", &p, &hw, "--python"], "arm.py"), (&["sim", &p], "arm.py")];
    for (args, name) in made {
        for f in ["arm.c", "arm.h", "arm.py"] {
            let _ = std::fs::remove_file(dir.join(f));
        }
        let at = file(&dir, name, mine);
        let (code, _, said) = run(dyno().args(args).arg("-o").arg(&arm));
        assert!(code == 1 && said.contains("was not made by dyno"), "{args:?} over {name}: {code}\n{said}");
        assert_eq!(std::fs::read_to_string(&at).unwrap(), mine, "{args:?} wrote over {name}");
        // nothing else is left half done
        assert!(["arm.c", "arm.h", "arm.py"].iter().filter(|f| dir.join(f).exists()).count() == 1, "{args:?}");
        // and what it made itself it makes again, as often as it is asked
        std::fs::remove_file(&at).unwrap();
        for _ in 0..2 {
            let (code, _, said) = run(dyno().args(args).arg("-o").arg(&arm));
            assert_eq!(code, 0, "{args:?}: {said}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A folder that already has a package of somebody else.
#[test]
fn package_of_others() {
    let dir = room("package");
    let p = file(&dir, "arm.dy", "type P = 0..=9\nmotor fn go(p: P)\n    when true\n    off 0\nexport fn start() { go(3) }\n");
    std::fs::create_dir_all(dir.join("arm")).unwrap();
    let at = file(&dir.join("arm"), "CMakeLists.txt", "project(mine)\n");
    let (code, _, said) = run(dyno().arg("ros2").arg(&p).arg("-o").arg(dir.join("arm")));
    assert!(code == 1 && said.contains("was not made by dyno"), "{code}\n{said}");
    assert!(std::fs::read_to_string(&at).unwrap() == "project(mine)\n" && !dir.join("arm/src").exists());
    std::fs::remove_file(&at).unwrap();
    for _ in 0..2 {
        let (code, _, said) = run(dyno().arg("ros2").arg(&p).arg("-o").arg(dir.join("arm")));
        assert_eq!(code, 0, "{said}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
