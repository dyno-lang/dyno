//! The built-in functions of check/io.rs, run here. Every one gives what the
//! runtime gives in a built program, down to the words of an error.

use super::*;
use std::io::ErrorKind;

mod net;
pub use net::Handle;

/// The built-in functions that `io_prim` knows.
pub(super) const PRIMS: &[&str] = &[
    "to_float", "bytes", "text", "read_file", "read_bytes", "write_file", "write_bytes", "append_file", "file_exists", "written", "given_file", "udp_open", "tcp_listen", "tcp_connect", "udp_send",
    "tcp_send", "udp_receive", "tcp_receive", "accept", "close", "given_net", "sent_to", "serial_open", "serial_clear",
];

/// In a test there is no disk: a file is what the test said it holds, and
/// what the program wrote to it.
#[derive(Default)]
pub(super) struct Outside {
    files: HashMap<Vec<u8>, Vec<u8>>,
    written: HashMap<Vec<u8>, Vec<u8>>,
    /// The stand-ins of a test for addresses, and how many ports it made up.
    stands: Vec<net::Stand>,
    made: i128,
    /// The program has handles, and which variables of each function hold one.
    pub(super) handles: bool,
    holds: Vec<Vec<bool>>,
}

fn fail(v: Vec<u8>) -> V {
    V::E(1, Some(held(vec![V::S(Rc::new(v))])))
}

fn fine(v: V) -> V {
    V::E(0, Some(held(vec![v])))
}

fn list(bytes: &[u8]) -> V {
    V::L(held(bytes.iter().map(|b| V::I(*b as i128)).collect()))
}

/// The float that is nearest to what the text says. Rust works that out
/// exactly, and takes more than a number in a program may be: `inf`, `nan`.
fn to_float(s: &[u8]) -> Option<f64> {
    let digits = |from: usize| s[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut i = matches!(s.first(), Some(b'+' | b'-')) as usize;
    let whole = digits(i);
    i += whole;
    let mut part = 0;
    if s.get(i) == Some(&b'.') {
        part = digits(i + 1);
        i += 1 + part;
    }
    if whole + part == 0 {
        return None;
    }
    if matches!(s.get(i), Some(b'e' | b'E')) {
        i += 1 + matches!(s.get(i + 1), Some(b'+' | b'-')) as usize;
        let n = digits(i);
        if n == 0 {
            return None;
        }
        i += n;
    }
    if i != s.len() {
        return None;
    }
    let v: f64 = std::str::from_utf8(s).ok()?.parse().ok()?;
    v.is_finite().then_some(v)
}

/// The path as the system takes it. None for one that names nothing: it is
/// empty, has a zero byte in it or is not UTF-8.
fn path(p: &[u8]) -> Option<&std::path::Path> {
    if p.is_empty() || p.contains(&0) {
        return None;
    }
    std::str::from_utf8(p).ok().map(std::path::Path::new)
}

/// Why it went wrong, in the same few words on every system.
fn why(at: Option<&std::path::Path>, e: &std::io::Error, reading: bool) -> &'static str {
    let Some(at) = at else { return if reading { "no such file" } else { "no such folder" } };
    if std::fs::metadata(at).is_ok_and(|m| m.is_dir()) {
        return "is a folder";
    }
    match e.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => match reading {
            true => "no such file",
            false => "no such folder",
        },
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => "not allowed",
        ErrorKind::IsADirectory => "is a folder",
        ErrorKind::StorageFull => "the disk is full",
        _ if reading => "the read failed",
        _ => "the write failed",
    }
}

fn error(reading: bool, p: &[u8], why: &str) -> Vec<u8> {
    let mut v = if reading { b"can't read ".to_vec() } else { b"can't write ".to_vec() };
    v.extend_from_slice(p);
    v.extend_from_slice(b": ");
    v.extend_from_slice(why.as_bytes());
    v
}

fn nothing() -> std::io::Error {
    std::io::Error::from(ErrorKind::NotFound)
}

impl<'a> Run<'a> {
    /// A test starts with nothing outside.
    pub(super) fn io_reset(&mut self) {
        self.io.files.clear();
        self.io.written.clear();
        self.net_reset();
    }

    fn bytes_of(&mut self, fr: &mut Frame, e: &'a TE) -> R<Rc<Vec<u8>>> {
        Ok(match self.eval(fr, e)? {
            V::S(s) => s,
            V::L(items) => Rc::new(items.iter().map(|v| if let V::I(b) = v { *b as u8 } else { 0 }).collect()),
            v => unreachable!("bytes of {v:?}"),
        })
    }

    fn read(&mut self, p: &[u8], text: bool) -> Result<Vec<u8>, Vec<u8>> {
        let got = if self.testing {
            self.io.files.get(p).cloned().ok_or_else(|| error(true, p, "no such file"))?
        } else {
            let at = path(p);
            at.map_or_else(|| Err(nothing()), std::fs::read).map_err(|e| error(true, p, why(at, &e, true)))?
        };
        if text && std::str::from_utf8(&got).is_err() {
            return Err(error(true, p, "not text"));
        }
        Ok(got)
    }

    fn write(&mut self, p: &[u8], data: &[u8], add: bool) -> Result<(), Vec<u8>> {
        if self.testing {
            for (all, keeps) in [(&mut self.io.files, add), (&mut self.io.written, add)] {
                let to = all.entry(p.to_vec()).or_default();
                if !keeps {
                    to.clear();
                }
                to.extend_from_slice(data);
            }
            return Ok(());
        }
        let at = path(p);
        let done = at.map_or_else(
            || Err(nothing()),
            |at| {
                let mut f = std::fs::OpenOptions::new().write(true).create(true).append(add).truncate(!add).open(at)?;
                f.write_all(data)?;
                f.flush()
            },
        );
        done.map_err(|e| error(false, p, why(at, &e, false)))
    }

    pub(super) fn io_prim(&mut self, fr: &mut Frame, p: &str, args: &'a [TE], e: &'a TE) -> R {
        if net::PRIMS.contains(&p) {
            return self.net_prim(fr, p, args, e);
        }
        Ok(match p {
            "to_float" => {
                let s = self.bytes_of(fr, &args[0])?;
                to_float(&s).map_or(NONE, |v| some(V::F(v)))
            }
            "bytes" => {
                let s = self.bytes_of(fr, &args[0])?;
                list(&s)
            }
            "text" => {
                let s = self.bytes_of(fr, &args[0])?;
                match std::str::from_utf8(&s) {
                    Ok(_) => some(V::S(s)),
                    Err(_) => NONE,
                }
            }
            "read_file" | "read_bytes" => {
                let at = self.bytes_of(fr, &args[0])?;
                match self.read(&at, p == "read_file") {
                    Ok(got) if p == "read_file" => fine(V::S(Rc::new(got))),
                    Ok(got) => fine(list(&got)),
                    Err(e) => fail(e),
                }
            }
            "write_file" | "write_bytes" | "append_file" => {
                let at = self.bytes_of(fr, &args[0])?;
                let data = self.bytes_of(fr, &args[1])?;
                match self.write(&at, &data, p == "append_file") {
                    Ok(()) => fine(V::Unit),
                    Err(e) => fail(e),
                }
            }
            "file_exists" => {
                let at = self.bytes_of(fr, &args[0])?;
                V::B(match self.testing {
                    true => self.io.files.contains_key(&*at),
                    false => path(&at).is_some_and(|at| std::fs::metadata(at).is_ok_and(|m| !m.is_dir())),
                })
            }
            "written" => {
                let at = self.bytes_of(fr, &args[0])?;
                V::S(Rc::new(self.io.written.get(&*at).cloned().unwrap_or_default()))
            }
            "given_file" => {
                let at = self.bytes_of(fr, &args[0])?;
                let holds = self.bytes_of(fr, &args[1])?;
                self.io.files.insert(at.to_vec(), holds.to_vec());
                V::Unit
            }
            _ => unreachable!("the built-in function `{p}`"),
        })
    }
}
