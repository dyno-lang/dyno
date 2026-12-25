//! Files that are really there: the programs in tests/io run in a folder of
//! their own, built and directly, and both have to do the same. A recorded run
//! is played again where the files are gone.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(c: &mut Command) -> (i32, String, String) {
    let o = c.output().unwrap();
    let s = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n").trim_end().to_string();
    (o.status.code().unwrap_or(-1), s(&o.stdout), s(&o.stderr))
}

fn dyno() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dyno"))
}

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/io")
}

fn room(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dyno-io-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn program(dir: &Path, name: &str, text: &str) -> PathBuf {
    let at = dir.join(name);
    std::fs::write(&at, text).unwrap();
    at
}

/// Runs a program in `dir`, built and directly. Both have to give the same.
fn both(program: &Path, dir: &Path, between: impl Fn()) -> (i32, String, String) {
    let built = run(dyno().arg("run").arg(program).current_dir(dir));
    between();
    let direct = run(dyno().arg("run").arg(program).arg("--direct").current_dir(dir));
    assert_eq!(built, direct, "built and directly");
    built
}

#[test]
fn real_files() {
    let dir = room("real");
    let fresh = || {
        let _ = std::fs::remove_dir_all(dir.join("in"));
        std::fs::create_dir_all(dir.join("in/sub")).unwrap();
    };
    fresh();
    let (code, out, err) = both(&here().join("files.dy"), &dir.join("in"), fresh);
    assert_eq!(code, 0, "{err}");
    let want = "false
true
[\"one\", \"two\"]
[111, 110, 101, 10, 116, 119, 111, 13, 10]
0
0
true
bytes as a text: can't read frame.bin: not text
größe 40
true
false
a folder: can't read sub: is a folder
a folder: can't write sub: is a folder
a folder: can't write sub: is a folder
in
no such file: can't read sub/none.txt: no such file
no such folder: can't read none/a.txt: no such file
no such folder: can't write none/a.txt: no such folder
below a file: can't read notes.txt/a.txt: no such file
below a file: can't write notes.txt/a.txt: no such folder
false";
    assert_eq!(out, want);
    // on the disk is what the program wrote, byte for byte
    let read = |name: &str| std::fs::read(dir.join("in").join(name)).unwrap();
    assert_eq!(read("notes.txt"), b"three\n");
    assert_eq!(read("new.txt"), b"made by append\n");
    assert_eq!(read("frame.bin"), [0, 1, 13, 10, 26, 128, 255]);
    assert_eq!(read("grüße.txt"), "größe 40\n".as_bytes());
    assert_eq!(read("sub/inside.txt"), b"in\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file that may not be read, and a folder that may not be written to.
#[cfg(unix)]
#[test]
fn not_allowed() {
    use std::os::unix::fs::PermissionsExt;
    let dir = room("locked");
    std::fs::write(dir.join("secret.txt"), "x").unwrap();
    std::fs::create_dir(dir.join("locked")).unwrap();
    let mode = |name: &str, m: u32| std::fs::set_permissions(dir.join(name), std::fs::Permissions::from_mode(m)).unwrap();
    mode("secret.txt", 0o000);
    mode("locked", 0o555);
    // whoever may do everything is stopped by none of this
    if std::fs::read(dir.join("secret.txt")).is_err() {
        let p = program(
            &dir,
            "locked.dy",
            "fn main() {
    match read_file(\"secret.txt\") {
        ok(t) => print(t)
        err(e) => print(e)
    }
    match write_file(\"secret.txt\", \"y\") {
        ok(_) => print(\"written\")
        err(e) => print(e)
    }
    match write_file(\"locked/a.txt\", \"y\") {
        ok(_) => print(\"written\")
        err(e) => print(e)
    }
    print(file_exists(\"secret.txt\"))
}
",
        );
        let (code, out, err) = both(&p, &dir, || {});
        assert_eq!(code, 0, "{err}");
        assert_eq!(out, "can't read secret.txt: not allowed\ncan't write secret.txt: not allowed\ncan't write locked/a.txt: not allowed\ntrue");
    }
    mode("secret.txt", 0o644);
    mode("locked", 0o755);
    let _ = std::fs::remove_dir_all(&dir);
}

fn build(dir: &Path, from: &Path, name: &str) -> PathBuf {
    let exe = dir.join(if cfg!(windows) { format!("{name}.exe") } else { name.to_string() });
    let (code, _, err) = run(dyno().arg("build").arg(from).arg("--record").arg("-o").arg(&exe));
    assert_eq!(code, 0, "{err}");
    exe
}

fn replay(program: &Path, recording: &Path, dir: &Path) -> (i32, String, String) {
    run(dyno().arg("replay").arg(program).arg(recording).current_dir(dir))
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn recorded() {
    let dir = room("recorded");
    let (was, empty) = (dir.join("was"), dir.join("empty"));
    std::fs::create_dir_all(&was).unwrap();
    std::fs::create_dir_all(&empty).unwrap();
    let keep = here().join("keep.dy");
    let exe = build(&dir, &keep, "keep");
    std::fs::write(was.join("limits.txt"), "min 2\n max 40 \n").unwrap();
    let rec = dir.join("run.rec");
    let (code, out, err) = run(Command::new(&exe).env("DYNO_RECORD", &rec).current_dir(&was));
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "at most 40\n[1, 2, 255, 0, 92, 10]\n4\ncan't read other.txt: no such file");
    assert_eq!(std::fs::read(was.join("log.txt")).unwrap(), b"a new log\nstep 0 of 40\nstep 1 of 40\nstep 2 of 40\n");
    let tape = std::fs::read_to_string(&rec).unwrap();
    for line in [
        "f read_file 10 0 = 0 15\nbytes limits.txt\nbytes min 2\\n max 40 \\n\n",
        "f file_exists 7 0 = 0 0\nbytes log.txt\n",
        "f write_file 7 10 = 0 0\nbytes log.txt\nbytes a new log\\n\n",
        "f append_file 7 13 = 0 0\nbytes log.txt\nbytes step 2 of 40\\n\n",
        "f write_bytes 8 6 = 0 0\nbytes last.bin\nbytes \\x01\\x02\\xff\\x00\\\\\\n\n",
        "f read_bytes 8 0 = 0 6\nbytes last.bin\nbytes \\x01\\x02\\xff\\x00\\\\\\n\n",
        "f read_file 9 0 = 1 34\nbytes other.txt\nbytes can't read other.txt: no such file\n",
    ] {
        assert!(tape.contains(line), "{line}\nis not in\n{tape}");
    }

    // played where none of the files are: the same run, and no file is made
    let (code, again, said) = replay(&keep, &rec, &empty);
    assert_eq!((code, again.as_str()), (0, out.as_str()), "{said}");
    assert!(said.contains("the same run again: 10 steps of the recording") && said.ends_with("the program came to its end"), "{said}");
    assert!(files_in(&empty).is_empty(), "{:?}", files_in(&empty));

    // a program that does something else with its files is not the same run
    let text = std::fs::read_to_string(&keep).unwrap();
    let changed = |name: &str, from: &str, to: &str| {
        assert!(text.contains(from));
        program(&dir, name, &text.replace(from, to))
    };
    let (code, _, said) = replay(&changed("path.dy", "read_file(\"limits.txt\")", "read_file(\"limit.txt\")"), &rec, &empty);
    assert_eq!(code, 1);
    assert!(said.contains("not the same run: ") && said.ends_with("the recorded run asked `read_file` with \"limits.txt\", and this program asks it with \"limit.txt\""), "{said}");
    let (code, _, said) = replay(&changed("line.dy", "\"step {step} of {most}\\n\"", "\"step {step + 1} of {most}\\n\""), &rec, &empty);
    assert_eq!(code, 1);
    assert!(said.ends_with("the recorded run gave `append_file` \"step 0 of 40\\n\", and this program gives it \"step 1 of 40\\n\""), "{said}");
    let (code, _, said) = replay(&changed("bytes.dy", "[1, 2, 255, 0, 92, 10]", "[1, 2, 255]"), &rec, &empty);
    assert_eq!(code, 1);
    assert!(said.ends_with("the recorded run gave `write_bytes` \"\\x01\\x02\\xff\\x00\\\\\\n\", and this program gives it \"\\x01\\x02\\xff\""), "{said}");
    let (code, _, said) = replay(&changed("other.dy", "if !file_exists(\"log.txt\") {", "if (read_file(\"log.txt\") else \"\") == \"\" {"), &rec, &empty);
    assert_eq!(code, 1);
    assert!(said.ends_with("the recorded run called `file_exists`, and this program calls `read_file`"), "{said}");
    let (code, _, said) = replay(&changed("less.dy", "    write_bytes(\"last.bin\", [1, 2, 255, 0, 92, 10])?\n", ""), &rec, &empty);
    assert_eq!(code, 1);
    assert!(said.ends_with("the recorded run called `write_bytes`, and this program calls `read_bytes`"), "{said}");
    // one that only prints more is
    let (code, more, said) = replay(&changed("says.dy", "let most = limit()?", "let most = limit()?\n    print(\"read\")"), &rec, &empty);
    assert!(code == 0 && more.starts_with("read\nat most 40") && said.contains("the same run again"), "{said}");
    assert!(files_in(&empty).is_empty(), "{:?}", files_in(&empty));

    // a recording that ends in the middle of a step, as after a power cut
    let cut = tape.find("bytes step 1 of 40").unwrap();
    std::fs::write(dir.join("cut.rec"), &tape[..cut]).unwrap();
    let (code, part, said) = replay(&keep, &dir.join("cut.rec"), &empty);
    assert!(code == 0 && part == "at most 40" && said.ends_with("The recording was cut off there"), "{part}\n{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file that is larger than what the recorder holds in memory at a time.
#[test]
fn recorded_large() {
    let dir = room("large");
    let (was, empty) = (dir.join("was"), dir.join("empty"));
    std::fs::create_dir_all(&was).unwrap();
    std::fs::create_dir_all(&empty).unwrap();
    let p = program(
        &dir,
        "large.dy",
        "fn main() ! str {
    let all = read_bytes(\"large.bin\")?
    var sum = 0
    for b in all {
        sum += int(b)
    }
    print(\"{all.len} {sum}\")
    write_bytes(\"copy.bin\", all)?
    print(read_file(\"words.txt\")?.lines().len)
}
",
    );
    let mut seed = 7u32;
    let bytes: Vec<u8> = (0..300_000)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 24) as u8
        })
        .collect();
    std::fs::write(was.join("large.bin"), &bytes).unwrap();
    std::fs::write(was.join("words.txt"), "a line of words\n".repeat(9000)).unwrap();
    let exe = build(&dir, &p, "large");
    let rec = dir.join("large.rec");
    let (code, out, err) = run(Command::new(&exe).env("DYNO_RECORD", &rec).current_dir(&was));
    assert_eq!(code, 0, "{err}");
    let sum: u64 = bytes.iter().map(|b| *b as u64).sum();
    assert_eq!(out, format!("300000 {sum}\n9000"));
    assert_eq!(std::fs::read(was.join("copy.bin")).unwrap(), bytes);
    let (code, again, said) = replay(&p, &rec, &empty);
    assert_eq!((code, again.as_str()), (0, out.as_str()), "{said}");
    assert!(said.contains("the same run again: 3 steps"), "{said}");
    assert!(files_in(&empty).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A microcontroller has no files. The helpers of a text are there.
#[test]
fn on_a_chip() {
    let dir = room("chip");
    let p = program(&dir, "reads.dy", "fn limit() -> int {\n    (read_file(\"limit.txt\") else \"50\").trim().to_int() else 50\n}\n\nexport fn most() -> int { limit() }\n");
    for command in [vec!["mcu"], vec!["emit", "--mcu"]] {
        let (code, _, said) = run(dyno().args(&command).arg(&p).arg("-o").arg(dir.join("out")));
        assert_eq!(code, 1, "{said}");
        assert!(said.contains("error[D089]: `read_file` needs a file system, and a microcontroller has none") && said.contains("= fix: keep the values in the program"), "{said}");
    }
    assert!(!dir.join("out.c").exists());
    // the same program is fine as a library for a computer
    let (code, _, said) = run(dyno().arg("emit").arg("--lib").arg(&p));
    assert_eq!(code, 0, "{said}");
    let p = program(&dir, "words.dy", "export fn most(n: int) -> int {\n    let line = \" max {n}.5 \"\n    let parts = line.trim().split(\" \")\n    if parts.len < 2 { return 0 }\n    parts[1].to_int() else int(parts[1].to_float() else 0.0)\n}\n");
    let (code, _, said) = run(dyno().arg("mcu").arg(&p).arg("-o").arg(dir.join("words")));
    assert_eq!(code, 0, "{said}");
    assert!(dir.join("words.c").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `to_float` in a built program against the one of Rust, which is exact.
#[test]
fn floats() {
    let dir = room("floats");
    let mut seed = 11u64;
    let mut next = |below: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % below
    };
    let mut texts = vec![];
    for round in 0..4000 {
        let digits = |n: u64, next: &mut dyn FnMut(u64) -> u64| (0..n).map(|_| (b'0' + next(10) as u8) as char).collect::<String>();
        let text = match round % 8 {
            0 => digits(1 + next(24), &mut next),
            1 => format!("{}.{}", digits(1 + next(9), &mut next), digits(1 + next(30), &mut next)),
            2 => format!("{}{}.{}e{}", ["", "-", "+"][next(3) as usize], next(10), digits(17, &mut next), next(642) as i64 - 330),
            // a float, and the text of its bits a little off
            3 => {
                let f = f64::from_bits((next(1 << 31) << 32 | next(1 << 31)) & (u64::MAX >> 1));
                let text = format!("{:e}", if f.is_finite() { f } else { 1.5 });
                let (digits, exp) = text.split_once('e').unwrap();
                format!("{digits}{}{}e{exp}", if digits.contains('.') { "" } else { "." }, ["", "1", "0000000000000000000001", "9"][next(4) as usize])
            }
            // the smallest ones, where a float holds fewer digits
            4 => format!("{}.{}e-{}", next(10), digits(1 + next(20), &mut next), 300 + next(30)),
            // more digits than a float holds, with the point anywhere
            5 => format!("{}.{}e{}", digits(next(500), &mut next), digits(300 + next(700), &mut next), next(800) as i64 - 500),
            6 => format!("0.{}{}e{}", "0".repeat(next(400) as usize), 1 + next(1 << 40), next(470) as i64 - 50),
            _ => ["", ".", "+", "1e", "1e+", "e5", "1.2.3", "1_000", " 1", "1 ", "inf", "nan", "infinity", "0x1p3", "1e5.0", "+-1", "1f", "-0", "5.", ".5", "1e99999999999999999999", "1e-99999999999999999999", "0e99999999999999999999", "1.8e308", "2.4703282292062327e-324", "2.4703282292062328e-324"][next(26) as usize].to_string(),
        };
        texts.push(text);
    }
    // the middle between two floats, to the last digit, and a little beside it
    for bits in [1u64, 2, 0x000f_ffff_ffff_ffff, 0x0010_0000_0000_0000, 0x3ff0_0000_0000_0000, 0x4340_0000_0000_0000, 0x7fef_ffff_ffff_fffe, 0x0123_4567_89ab_cdef, 0x3fb9_9999_9999_9999] {
        let middle = middle(bits);
        texts.push(format!("{middle}{}0000000001", if middle.contains('.') { "" } else { "." }));
        // with digits behind the point, the last one is a 5
        if let Some(start) = middle.strip_suffix('5').filter(|m| m.contains('.')) {
            texts.push(format!("{start}49999999"));
        }
        texts.push(middle);
    }
    std::fs::write(dir.join("floats.txt"), texts.join("\n") + "\n").unwrap();
    let p = program(
        &dir,
        "floats.dy",
        "fn main() ! str {
    for line in read_file(\"floats.txt\")?.lines() {
        match line.to_float() {
            some(v) => print(v)
            none => print(\"none\")
        }
    }
}
",
    );
    let (code, out, err) = both(&p, &dir, || {});
    assert_eq!(code, 0, "{err}");
    let got: Vec<&str> = out.lines().collect();
    assert_eq!(got.len(), texts.len());
    let (mut numbers, mut wrong) = (0, vec![]);
    for (text, got) in texts.iter().zip(got) {
        let plain = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b)) && text.bytes().any(|b| b.is_ascii_digit()) && !text.starts_with(['e', 'E']);
        let want = text.parse::<f64>().ok().filter(|v| plain && v.is_finite());
        numbers += want.is_some() as usize;
        let same = match (want, got.parse::<f64>()) {
            (Some(w), Ok(g)) => w.to_bits() == g.to_bits(),
            (None, _) => got == "none",
            _ => false,
        };
        if !same {
            wrong.push(format!("{text} gave {got}, and is {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(numbers > 3000, "{numbers}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The exact digits of the middle between the float with these bits and the next one.
fn middle(bits: u64) -> String {
    let (exp, part) = ((bits >> 52) as i64, bits & ((1 << 52) - 1));
    // the float is `m` times two to the `e`, so the middle is `2m + 1` times two to the `e - 1`
    let (m, e) = if exp == 0 { (part, -1074) } else { (part | 1 << 52, exp - 1075) };
    let mut digits = vec![0u8]; // the lowest first
    let times = |by: u32, add: u32, digits: &mut Vec<u8>| {
        let mut carry = add;
        for d in digits.iter_mut() {
            let v = *d as u32 * by + carry;
            *d = (v % 10) as u8;
            carry = v / 10;
        }
        while carry > 0 {
            digits.push((carry % 10) as u8);
            carry /= 10;
        }
    };
    for bit in (0..54).rev() {
        times(2, ((2 * m + 1) >> bit & 1) as u32, &mut digits);
    }
    // times two to the `e - 1`: up by doubling, down by halving, which is times five and the point one to the left
    let down = (1 - e).max(0) as usize;
    for _ in 0..(e - 1).max(0) {
        times(2, 0, &mut digits);
    }
    for _ in 0..down {
        times(5, 0, &mut digits);
    }
    while digits.len() <= down {
        digits.push(0);
    }
    let text: String = digits.iter().rev().map(|d| (b'0' + d) as char).collect();
    let (whole, part) = text.split_at(text.len() - down);
    if down == 0 { whole.to_string() } else { format!("{whole}.{part}") }
}

// ---- the network ----

use std::io::{Read, Write};
use std::net::{TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A peer on this computer for as long as `f` runs: a thread that gets every
/// TCP caller and every UDP packet of the ports it opened.
fn with_peer<T>(on_tcp: impl Fn(std::net::TcpStream) + Send + 'static, f: impl FnOnce(u16, u16) -> T) -> T {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let echo = UdpSocket::bind("127.0.0.1:0").unwrap();
    let (tcp, udp) = (server.local_addr().unwrap().port(), echo.local_addr().unwrap().port());
    server.set_nonblocking(true).unwrap();
    echo.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
    let over = Arc::new(AtomicBool::new(false));
    let done = over.clone();
    let peer = std::thread::spawn(move || {
        let mut buf = [0u8; 2048];
        while !done.load(Ordering::Relaxed) {
            if let Ok((s, _)) = server.accept() {
                s.set_nonblocking(false).unwrap();
                on_tcp(s);
            }
            // a packet comes back with a mark in front, and "quiet" gets no answer
            if let Ok((n, from)) = echo.recv_from(&mut buf) {
                if &buf[..n] != b"quiet" {
                    let _ = echo.send_to(&[b"re:", &buf[..n]].concat(), from);
                }
            }
        }
    });
    let r = f(tcp, udp);
    over.store(true, Ordering::Relaxed);
    peer.join().unwrap();
    r
}

const TALK: &str = "fn main() ! str {
    let sock = udp_open(0)?
    sock.send(\"127.0.0.1:UDP\", \"one\")?
    sock.send(\"127.0.0.1:UDP\", \"quiet\")?
    sock.send(\"127.0.0.1:UDP\", [0, 255, 10])?
    for i in 0..3 {
        if let p = sock.receive(3s) {
            print(\"{p.from == \"127.0.0.1:UDP\"} {p.data}\")
        } else {
            print(\"no packet\")
        }
    }
    let conn = tcp_connect(\"127.0.0.1:TCP\", 3s)?
    conn.send(\"status\\n\")?
    var line = \"\"
    while !line.ends_with(\"\\n\") {
        let part = conn.receive(4, 3s)?
        if part.len == 0 {
            fail \"the answer stopped at {line}\"
        }
        line = line + (part.text() else \"?\")
    }
    print(line.trim())
    conn.send([1, 2, 3])?
    match conn.receive(16, 3s) {
        ok(b) => print(\"more: {b}\")
        err(e) => print(e)
    }
}
";

/// It reads a line, answers it, reads three bytes and closes.
fn answers(mut s: std::net::TcpStream) {
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut line = vec![];
    let mut b = [0u8; 1];
    while !line.ends_with(b"\n") && s.read(&mut b).is_ok_and(|n| n == 1) {
        line.push(b[0]);
    }
    let _ = s.write_all(&[b"ready after ", &line[..]].concat());
    let mut three = [0u8; 3];
    let _ = s.read_exact(&mut three);
}

#[test]
fn a_peer_on_this_computer() {
    let dir = room("peer");
    let want = "true [114, 101, 58, 111, 110, 101]\ntrue [114, 101, 58, 0, 255, 10]\nno packet\nready after status\ncan't receive: the other side closed";
    with_peer(answers, |tcp, udp| {
        let p = program(&dir, "talk.dy", &TALK.replace("TCP", &tcp.to_string()).replace("UDP", &udp.to_string()).replace("receive(3s)", "receive(1s)"));
        let (code, out, err) = both(&p, &dir, || {});
        assert_eq!((code, out.as_str()), (0, want), "{err}");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// Nobody reads on the other side: `send` doesn't wait, it is an error.
#[test]
fn a_peer_that_does_not_read() {
    let dir = room("deaf");
    let held = Arc::new(std::sync::Mutex::new(vec![]));
    let keep = held.clone();
    with_peer(
        move |s| keep.lock().unwrap().push(s),
        |tcp, _| {
            let text = "fn main() ! str {
    let conn = tcp_connect(\"127.0.0.1:TCP\", 3s)?
    let block: [u8] = [7; 65536]
    let t0 = now()
    for i in 0..4000 {
        match conn.send(block) {
            ok(_) => {}
            err(e) => {
                print(e)
                print(now() - t0 < 20s)
                return
            }
        }
    }
    print(\"all of it went out\")
}
";
            let p = program(&dir, "deaf.dy", &text.replace("TCP", &tcp.to_string()));
            let (code, out, err) = both(&p, &dir, || {});
            assert_eq!((code, out.as_str()), (0, "can't send: the other side is not reading\ntrue"), "{err}");
        },
    );
    drop(held);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Nobody listens. Linux and macOS say so at once. Windows asks three times
/// first, so a short wait is over before it says so.
#[test]
fn nobody_there() {
    let dir = room("nobody");
    // a port that was free a moment ago
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let text = "fn ask(wait: s) {
    let t0 = now()
    match tcp_connect(\"127.0.0.1:PORT\", wait) {
        ok(_) => print(\"connected\")
        err(e) => print(\"{e}, {if now() - t0 < 1s { \"at once\" } else { \"later\" }}\")
    }
}
fn main() {
    ask(300ms)
    ask(20s)
    match tcp_connect(\"no-such-host.invalid:80\", 20s) {
        ok(_) => print(\"connected\")
        err(e) => print(e)
    }
}
";
    let p = program(&dir, "nobody.dy", &text.replace("PORT", &port.to_string()));
    let started = Instant::now();
    let (code, out, err) = both(&p, &dir, || {});
    let to = format!("can't connect to 127.0.0.1:{port}: ");
    let want = if cfg!(windows) {
        format!("{to}no answer in time, at once\n{to}refused, later\ncan't connect to no-such-host.invalid:80: no such host")
    } else {
        format!("{to}refused, at once\n{to}refused, at once\ncan't connect to no-such-host.invalid:80: no such host")
    };
    assert_eq!((code, out.as_str()), (0, want.as_str()), "{err}");
    assert!(started.elapsed() < Duration::from_secs(90));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A program that listens is started again and again: it gets its port back
/// each time, with a caller of the run before only just gone.
#[test]
fn a_listener_again() {
    let dir = room("again");
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let text = "fn main() ! str {
    let server = tcp_listen(PORT)?
    let conn = tcp_connect(\"127.0.0.1:PORT\", 5s)?
    if let c = server.accept(5s) {
        c.send(\"x\")?
        print(conn.receive(1, 5s)?)
    }
}
";
    let p = program(&dir, "again.dy", &text.replace("PORT", &port.to_string()));
    for _ in 0..3 {
        let (code, out, err) = both(&p, &dir, || {});
        assert_eq!((code, out.as_str()), (0, "[120]"), "{err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A recorded run has what came from the network in it. Played again, nothing
/// is sent and nobody has to be there.
#[test]
fn recorded_network() {
    let dir = room("recnet");
    let rec = dir.join("run.rec");
    let (p, out) = with_peer(answers, |tcp, udp| {
        let p = program(&dir, "talk.dy", &TALK.replace("TCP", &tcp.to_string()).replace("UDP", &udp.to_string()));
        let exe = build(&dir, &p, "talk");
        let (code, out, err) = run(Command::new(&exe).env("DYNO_RECORD", &rec).current_dir(&dir));
        assert_eq!(code, 0, "{err}");
        (p, out)
    });
    assert!(out.ends_with("no packet\nready after status\ncan't receive: the other side closed"), "{out}");
    let tape = std::fs::read_to_string(&rec).unwrap();
    for line in ["f udp_open 1 0 = 0 ", "bytes quiet\n", "f tcp_connect 15 0 = 0 0\n", "f send 0 7 = 0 0\nbytes status\\n\n", "bytes can't receive: the other side closed\n"] {
        assert!(tape.contains(line), "{line}\nis not in\n{tape}");
    }
    // the peer is gone now
    let started = Instant::now();
    let (code, again, said) = replay(&p, &rec, &dir);
    assert_eq!((code, again.as_str()), (0, out.as_str()), "{said}");
    assert!(said.contains("the same run again: ") && said.ends_with("the program came to its end"), "{said}");
    assert!(started.elapsed() < Duration::from_secs(30));

    let text = std::fs::read_to_string(&p).unwrap();
    let changed = |name: &str, from: &str, to: &str| {
        assert!(text.contains(from));
        program(&dir, name, &text.replace(from, to))
    };
    let (code, _, said) = replay(&changed("bytes.dy", "conn.send([1, 2, 3])?", "conn.send([1, 2, 4])?"), &rec, &dir);
    assert_eq!(code, 1);
    assert!(said.ends_with("the recorded run gave `send` \"\\x01\\x02\\x03\", and this program gives it \"\\x01\\x02\\x04\""), "{said}");
    let (code, _, said) = replay(&changed("fewer.dy", "let part = conn.receive(4, 3s)?", "let part = conn.receive(8, 3s)?"), &rec, &dir);
    assert_eq!(code, 1);
    assert!(said.ends_with("the recorded run asked `receive` with \"4\", and this program asks it with \"8\""), "{said}");
    let (code, _, said) = replay(&changed("order.dy", "    conn.send(\"status\\n\")?\n", ""), &rec, &dir);
    assert_eq!(code, 1);
    assert!(said.ends_with("the recorded run called `send`, and this program calls `receive`"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A library that uses the network, called from C.
#[test]
fn a_library_with_the_network() {
    let dir = room("libnet");
    let cc = std::env::var("CC").unwrap_or_else(|_| if cfg!(windows) { "gcc" } else { "cc" }.into());
    let windows = cfg!(windows) || cc.contains("mingw");
    let p = program(&dir, "ask.dy", "export fn twice(port: int, n: int) -> int {
    let conn = tcp_connect(\"127.0.0.1:{port}\", 5s) else { return -1 }
    conn.send([u8(n)]) else { return -2 }
    let got = conn.receive(8, 5s) else { return -3 }
    if got.len == 0 {
        return -4
    }
    int(got[0])
}
");
    let (code, _, said) = run(dyno().arg("lib").arg(&p).arg("-o").arg(dir.join("ask")));
    assert_eq!(code, 0, "{said}");
    std::fs::write(dir.join("host.c"), "#include \"ask.h\"\n#include <stdio.h>\n#include <stdlib.h>\nint main(int argc, char **argv) {\n    printf(\"%d\\n\", (int)ask_twice(argc > 1 ? atoi(argv[1]) : 0, 21));\n    return 0;\n}\n").unwrap();
    let exe = dir.join("host").with_extension(if windows { "exe" } else { "" });
    let mut c = Command::new(&cc);
    c.arg("-I").arg(&dir).arg(dir.join("host.c")).arg("-L").arg(&dir).arg("-lask").arg("-o").arg(&exe);
    c.args(if windows { &["-static", "-lwinmm", "-lws2_32"][..] } else { &["-lm", "-pthread"][..] });
    let (code, _, said) = run(&mut c);
    assert_eq!(code, 0, "the host doesn't build:\n{said}");
    let doubles = |mut s: std::net::TcpStream| {
        let mut b = [0u8; 1];
        if s.read(&mut b).is_ok_and(|n| n == 1) {
            let _ = s.write_all(&[b[0] * 2]);
        }
    };
    let (code, out, said) = with_peer(doubles, |tcp, _| {
        let mut host = if let Ok(r) = std::env::var("RUN") { Command::new(r) } else { Command::new(&exe) };
        if std::env::var("RUN").is_ok() {
            host.arg(&exe);
        }
        run(host.arg(tcp.to_string()))
    });
    assert_eq!((code, out.as_str()), (0, "42"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A microcontroller has no network either.
#[test]
fn no_network_on_a_chip() {
    let dir = room("chipnet");
    let p = program(&dir, "net.dy", "export fn ask(n: int) -> int {\n    let conn = tcp_connect(\"192.168.1.20:502\", 1s) else { return 0 }\n    conn.send([1]) else { return 0 }\n    n\n}\n");
    let (code, _, said) = run(dyno().arg("mcu").arg(&p).arg("-o").arg(dir.join("out")));
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("error[D089]: `tcp_connect` needs the network of an operating system, and a microcontroller has none") && said.contains("error[D089]: `send` needs the network"), "{said}");
    assert!(!dir.join("out.c").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
