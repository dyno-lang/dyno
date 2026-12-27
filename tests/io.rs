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
tamaño 40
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
    assert_eq!(read("café.txt"), "tamaño 40\n".as_bytes());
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
    // It only looks, and sleeps in between. On Windows a receive that runs out
    // of its time can take a packet with it that came in that moment.
    echo.set_nonblocking(true).unwrap();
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
            match echo.recv_from(&mut buf) {
                Ok((n, from)) if &buf[..n] != b"quiet" => {
                    let _ = echo.send_to(&[b"re:", &buf[..n]].concat(), from);
                }
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(2)),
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

/// What a program printed shows before it waits, as before a `sleep`.
#[test]
fn printed_before_a_wait() {
    use std::io::BufRead;
    let dir = room("printed");
    let p = program(&dir, "says.dy", "fn main() ! str {\n    let server = tcp_listen(0)?\n    print(\"listening\")\n    if let c = server.accept(20s) {\n        print(\"a caller\")\n    }\n}\n");
    let exe = dir.join(if cfg!(windows) { "says.exe" } else { "says" });
    let (code, _, said) = run(dyno().arg("build").arg(&p).arg("-o").arg(&exe));
    assert_eq!(code, 0, "{said}");
    let started = Instant::now();
    let mut child = Command::new(&exe).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    std::io::BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut line).unwrap();
    let after = started.elapsed();
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(line.trim_end(), "listening");
    assert!(after < Duration::from_secs(10), "the line came after {after:?}");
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
    let text = "fn main() ! str {
    let server = tcp_listen(PORT)?
    let conn = tcp_connect(\"127.0.0.1:PORT\", 5s)?
    if let c = server.accept(5s) {
        c.send(\"x\")?
        print(conn.receive(1, 5s)?)
    }
}
";
    // a port that is free now can be somebody else's a moment later
    let free = || program(&dir, "again.dy", &text.replace("PORT", &TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port().to_string()));
    let mut p = free();
    for _ in 0..4 {
        if !run(dyno().arg("run").arg(&p).current_dir(&dir)).2.contains(": taken") {
            break;
        }
        p = free();
    }
    for _ in 0..3 {
        let (code, out, err) = both(&p, &dir, || {});
        assert_eq!((code, out.as_str()), (0, "[120]"), "{err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A port that another program has is taken, also when that one listens at
/// 127.0.0.1 only. macOS and Windows would give it out, and the callers would go there.
#[test]
fn a_port_that_is_taken() {
    let dir = room("taken");
    for host in ["127.0.0.1:0", "0.0.0.0:0"] {
        let other = TcpListener::bind(host).unwrap();
        let port = other.local_addr().unwrap().port();
        let p = program(&dir, "taken.dy", &format!("fn main() {{\n    match tcp_listen({port}) {{\n        ok(_) => print(\"listens\")\n        err(e) => print(e)\n    }}\n}}\n"));
        let (code, out, err) = both(&p, &dir, || {});
        assert_eq!((code, out), (0, format!("can't listen on port {port}: taken")), "{host} {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// With `--host-clock` a wait takes the time of the host. The clock of
/// tests/clock moves only when it is asked or told to sleep, so an hour of it
/// is over at once.
#[test]
fn a_wait_on_the_host_clock() {
    let dir = room("hostclock");
    let p = program(&dir, "wait.dy", "fn main() ! str {
    let sock = udp_open(0)?
    let other = udp_open(0)?
    let t0 = now()
    print(sock.receive(2s) == none)
    print(now() - t0 >= 2s && now() - t0 < 2.1s)
    other.send(\"127.0.0.1:{sock.port}\", \"x\")?
    if let p = sock.receive(1h) {
        print(p.data)
    }
    let server = tcp_listen(0)?
    if let c = server.accept(1min) {
        print(\"a caller\")
    }
    let conn = tcp_connect(\"127.0.0.1:{server.port}\", 1h)?
    if let c = server.accept(1h) {
        print(c.receive(8, 30s)?)
        conn.send(\"y\")?
        print(c.receive(8, 1h)?)
    }
    print(now() - t0 > 1min && now() - t0 < 3h)
}
");
    let exe = dir.join(if cfg!(windows) { "wait.exe" } else { "wait" });
    let clock = here().parent().unwrap().join("clock").join("clock.c");
    let (code, _, said) = run(dyno().arg("build").arg(&p).arg(clock).arg("--host-clock").arg("-o").arg(&exe));
    assert_eq!(code, 0, "{said}");
    let started = Instant::now();
    let (code, out, err) = run(&mut Command::new(&exe));
    assert_eq!((code, out.as_str()), (0, "true\ntrue\n[120]\n[]\n[121]\ntrue"), "{err}");
    assert!(started.elapsed() < Duration::from_secs(60), "{:?}", started.elapsed());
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

// ---- serial ports ----

/// The other end of a serial port: tests/io/pty.c, which is the device for as
/// long as this lives.
#[cfg(unix)]
struct Device {
    helper: std::process::Child,
    port: String,
}

#[cfg(unix)]
impl Device {
    fn new(dir: &Path, how: &str) -> Device {
        let exe = dir.join("pty");
        let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
        let (code, _, said) = run(Command::new(cc).arg(here().join("pty.c")).arg("-o").arg(&exe));
        assert_eq!(code, 0, "the helper doesn't build:\n{said}");
        let mut helper = Command::new(&exe);
        if !how.is_empty() {
            helper.arg(how);
        }
        let mut helper = helper.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut port = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(helper.stdout.as_mut().unwrap()), &mut port).unwrap();
        assert!(port.starts_with("/dev/"), "the helper has no port: {port}");
        Device { helper, port: port.trim().to_string() }
    }

    /// The program with the port in the place of `PORT`, built.
    fn build(&self, dir: &Path, name: &str, text: &str, more: &[&str]) -> (PathBuf, PathBuf) {
        let p = program(dir, &format!("{name}.dy"), &text.replace("PORT", &self.port));
        let exe = dir.join(name);
        let (code, _, said) = run(dyno().arg("build").arg(&p).args(more).arg("-o").arg(&exe));
        assert_eq!(code, 0, "{said}");
        (p, exe)
    }
}

#[cfg(unix)]
impl Drop for Device {
    fn drop(&mut self) {
        // it ends when its input closes
        drop(self.helper.stdin.take());
        let _ = self.helper.wait();
    }
}

/// What tests/io/port.dy prints with the device at `port`.
#[cfg(unix)]
fn port_says(port: &str) -> String {
    format!(
        "[0, 3, 4, 10, 13, 17, 19, 26, 127, 128, 255]\n[]\ntrue\nn\nx\ncan't open {port}: in use\ny\ncan't open {port}.not: no such port\ncan't open /dev/null: not a serial port\ncan't open {port}: no such speed\ncan't open : no such port"
    )
}

/// A built program and a pseudo-terminal: every byte both ways as it is, a
/// wait with nothing there, `clear`, a port that is open already, and what
/// can't be opened.
#[cfg(unix)]
#[test]
fn a_serial_port() {
    let dir = room("serial");
    let dev = Device::new(&dir, "");
    let text = std::fs::read_to_string(here().join("port.dy")).unwrap();
    let (p, exe) = dev.build(&dir, "port", &text, &[]);
    // twice, as the second run finds the port as the first one left it
    for _ in 0..2 {
        let (code, out, err) = run(&mut Command::new(&exe));
        assert_eq!((code, out.as_str()), (0, port_says(&dev.port).as_str()), "{err}");
    }
    // there are no serial ports in the `dyno` program itself
    let (code, _, said) = run(dyno().arg("run").arg(&p).arg("--direct"));
    assert_eq!(code, 4, "{said}");
    assert!(said.ends_with("is not run directly: `serial_open` needs the serial ports of the system, and only a built program reaches them"), "{said}");
    drop(dev);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The speeds that only Linux has names for, up to the fastest.
#[cfg(target_os = "linux")]
#[test]
fn fast_serial_ports() {
    let dir = room("fast");
    let dev = Device::new(&dir, "");
    let text = "fn main() ! str {
    for speed in [300, 9600, 230400, 460800, 1000000, 4000000] {
        let port = serial_open(\"PORT\", speed)?
        port.send(\"{speed}\")?
        print(port.receive(64, 5s)?.text() else \"?\")
    }
}
";
    let (_, exe) = dev.build(&dir, "fast", text, &[]);
    let (code, out, err) = run(&mut Command::new(&exe));
    assert_eq!((code, out.as_str()), (0, "300\n9600\n230400\n460800\n1000000\n4000000"), "{err}");
    drop(dev);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The device reads nothing: `send` doesn't wait, it is an error.
#[cfg(unix)]
#[test]
fn a_serial_port_that_is_full() {
    let dir = room("full");
    let dev = Device::new(&dir, "deaf");
    let text = "fn main() ! str {
    let port = serial_open(\"PORT\", 115200)?
    let block: [u8] = [7; 1024]
    let t0 = now()
    for i in 0..4000 {
        match port.send(block) {
            ok(_) => {}
            err(e) => {
                print(e)
                print(now() - t0 < 20s)
                print(port.receive(8, 50ms)?)
                return
            }
        }
    }
    print(\"all of it went out\")
}
";
    let (_, exe) = dev.build(&dir, "full", text, &[]);
    let (code, out, err) = run(&mut Command::new(&exe));
    assert_eq!((code, out.as_str()), (0, "can't send: the port is full\ntrue\n[]"), "{err}");
    drop(dev);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The device is unplugged while the program waits for it.
#[cfg(unix)]
#[test]
fn a_serial_port_that_is_gone() {
    let dir = room("gone");
    let dev = Device::new(&dir, "gone");
    let text = "fn main() ! str {
    let port = serial_open(\"PORT\", 115200)?
    port.send(\"x\")?
    let t0 = now()
    match port.receive(8, 20s) {
        ok(b) => print(\"still {b}\")
        err(e) => print(e)
    }
    print(now() - t0 < 10s)
    match port.send(\"y\") {
        ok(_) => print(\"sent\")
        err(e) => print(e)
    }
}
";
    let (_, exe) = dev.build(&dir, "gone", text, &[]);
    let (code, out, err) = run(&mut Command::new(&exe));
    assert_eq!((code, out.as_str()), (0, "can't receive: the port is gone\ntrue\ncan't send: the port is gone"), "{err}");
    drop(dev);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A motor is on while the program waits for the port: its rules are looked
/// at, the program is not stuck, and a `within` around the wait ends it.
#[cfg(unix)]
#[test]
fn a_serial_wait_with_a_motor_on() {
    let dir = room("serialmotor");
    let dev = Device::new(&dir, "");
    let text = "type Power = 0..=100
type Speed = -1m/s..=1m/s
sensor fn hw_lid() -> bool
motor fn hw_power(p: Power) when hw_lid() off 0
motor fn hw_speed(v: Speed) when true off 0m/s
fn main() ! str {
    let port = serial_open(\"PORT\", 115200)?
    print(hw_power(7))
    let start = now()
    print(port.receive(8, 300ms)?)
    print(now() - start >= 300ms && now() - start < 3s)
    // this one stays on, for longer than a program may be quiet
    print(hw_speed(1m/s))
    print(port.receive(8, 400ms)?)
    let t0 = now()
    within 150ms {
        let got = port.receive(8, 30s)?
        print(\"the receive came back\")
    } else {
        print(\"late\")
    }
    print(now() - t0 >= 150ms && now() - t0 < 3s)
}
";
    let hw = here().parent().unwrap().join("hw.c");
    let (_, exe) = dev.build(&dir, "motor", text, &[hw.to_str().unwrap()]);
    let (code, out, err) = run(&mut Command::new(&exe));
    assert_eq!((code, out.as_str()), (0, "power 7\ntrue\npower 0\n[]\ntrue\nspeed 1\ntrue\n[]\nlate\ntrue\npower 0\nspeed 0"), "{err}");
    drop(dev);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A recorded run has what the port gave in it. Played again, no port is
/// opened and the device can be gone.
#[cfg(unix)]
#[test]
fn recorded_serial() {
    let dir = room("recserial");
    let rec = dir.join("run.rec");
    let dev = Device::new(&dir, "");
    let port = dev.port.clone();
    let text = std::fs::read_to_string(here().join("port.dy")).unwrap();
    let (p, exe) = dev.build(&dir, "port", &text, &["--record"]);
    let (code, out, err) = run(Command::new(&exe).env("DYNO_RECORD", &rec).current_dir(&dir));
    assert_eq!((code, out.as_str()), (0, port_says(&port).as_str()), "{err}");
    drop(dev);
    let tape = std::fs::read_to_string(&rec).unwrap();
    for line in ["bytes 115200\n", "f clear 0 0 = 0 0\n", "f send 0 11 = 0 0\nbytes \\x00\\x03\\x04\\n\\r\\x11\\x13\\x1a\\x7f\\x80\\xff\n", ": in use\n"] {
        assert!(tape.contains(line), "{line}\nis not in\n{tape}");
    }
    let (code, again, said) = replay(&p, &rec, &dir);
    assert_eq!((code, again.as_str()), (0, out.as_str()), "{said}");
    assert!(said.contains("the same run again: ") && said.ends_with("the program came to its end"), "{said}");

    let text = std::fs::read_to_string(&p).unwrap();
    let changed = |name: &str, from: &str, to: &str| {
        assert!(text.contains(from));
        program(&dir, name, &text.replace(from, to))
    };
    let (code, _, said) = replay(&changed("speed.dy", "\", 115200)?", "\", 9600)?"), &rec, &dir);
    assert_eq!(code, 1);
    assert!(said.ends_with("the recorded run gave `serial_open` \"115200\", and this program gives it \"9600\""), "{said}");
    let (code, _, said) = replay(&changed("bytes.dy", "port.send(\"x\")?", "port.send(\"z\")?"), &rec, &dir);
    assert_eq!(code, 1);
    assert!(said.ends_with("the recorded run gave `send` \"x\", and this program gives it \"z\""), "{said}");
    let (code, _, said) = replay(&changed("kept.dy", "    port.clear()\n", ""), &rec, &dir);
    assert_eq!(code, 1);
    assert!(said.ends_with("the recorded run called `clear`, and this program calls `send`"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A build for Windows has no serial ports yet, and says so before anything
/// is compiled. A microcontroller has its own, behind C.
#[test]
fn no_serial_port_there() {
    let dir = room("noserial");
    let p = program(&dir, "bus.dy", "fn main() ! str {\n    let port = serial_open(\"/dev/ttyUSB0\", 115200)?\n    port.send([1])?\n}\n\ntest \"a stand-in\" {\n    given serial(\"COM3\") = fn(sent) { sent.copy() }\n    let port = serial_open(\"COM3\", 9600) else panic(\"no port\")\n    port.send([1]) else panic(\"no\")\n    assert sent_to(\"COM3\") == [1]\n}\n");
    for command in ["build", "run", "lib"] {
        // CC only says what it is built for, no compiler runs before the mistake
        let (code, _, said) = run(dyno().arg(command).arg(&p).arg("-o").arg(dir.join("out")).env("CC", "x86_64-w64-mingw32-gcc"));
        assert_eq!(code, 1, "{said}");
        assert!(said.contains("error[D092]: a program that opens a serial port doesn't build for Windows yet") && said.contains("= fix: build it on Linux or macOS. The tests run on Windows too, as a test opens no port"), "{said}");
    }
    if cfg!(windows) {
        // C code that was written out says the same when it is compiled here
        let (code, c, said) = run(dyno().arg("emit").arg(&p));
        assert_eq!(code, 0, "{said}");
        std::fs::write(dir.join("bus.c"), c).unwrap();
        let cc = std::env::var("CC").unwrap_or_else(|_| "gcc".into());
        let (code, _, said) = run(Command::new(cc).args(["-std=gnu11", "-fsyntax-only"]).arg(dir.join("bus.c")));
        assert!(code != 0 && said.contains("a program that opens a serial port doesn't build for Windows yet"), "{said}");
    }
    // the tests of the same file run on every system
    let (code, out, said) = run(dyno().arg("test").arg(&p));
    assert!(code == 0 && out.contains("1 passed, 0 failed"), "{out}\n{said}");
    let (code, _, said) = run(dyno().arg("mcu").arg(&p).arg("-o").arg(dir.join("chip")));
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("error[D089]: `serial_open` needs the serial ports of an operating system, and a microcontroller has none") && said.contains("error[D089]: `send` needs the serial ports"), "{said}");
    assert!(!dir.join("chip.c").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A handle that is used after it was closed has no copy to offer.
#[test]
fn closed_and_used() {
    let dir = room("closed");
    let p = program(&dir, "late.dy", "fn main() ! str {\n    let sock = udp_open(0)?\n    sock.close()\n    print(sock.port)\n}\n");
    let (code, _, said) = run(dyno().arg("check").arg(&p));
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("error[D040]: `sock` was given away earlier") && said.contains("= fix: a `Udp` can't be copied") && !said.contains(".copy()"), "{said}");
    let p = program(&dir, "list.dy", "fn main() {\n    let xs = [1, 2]\n    let ys = xs\n    print(xs)\n}\n");
    let (_, _, said) = run(dyno().arg("check").arg(&p));
    assert!(said.contains("= fix: use `xs.copy()` where it is given away"), "{said}");
}
