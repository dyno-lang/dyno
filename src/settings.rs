//! Settings: the values a program is started with, written as `name=value`.
//! The built program reads them in C, and a program that is run in here reads
//! them with `read`. Both say the same when a value can't be taken.

use crate::check::{Checker, Const};
use crate::diag::Sources;
use crate::hir::{Ty, E};

/// What a setting is, apart from the limits of a range type.
pub fn base(ck: &Checker, k: usize) -> Ty {
    match &ck.settings[k].value.ty {
        Ty::Range(n) => ck.ranges[&**n].base.clone(),
        t => t.clone(),
    }
}

/// The value of a setting as it is written when the program starts:
/// `0.2rad/s`, or `192.168.1.20` for a text.
pub fn written(ck: &Checker, src: &Sources, k: usize) -> String {
    let s = &ck.settings[k];
    if let E::Str(t) = &s.value.kind {
        return t.clone();
    }
    let text = &src.files[s.written.file as usize].1[s.written.lo as usize..s.written.hi as usize];
    if !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || "._-/*^".contains(c)) && !text.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return text.to_string();
    }
    match (&s.value.kind, base(ck, k)) {
        (E::Float(f), Ty::Qty(d)) => format!("{f}{}", d.name()),
        (E::Float(f), _) => format!("{f:?}"),
        (E::Int(n), _) => n.to_string(),
        (E::Bool(b), _) => b.to_string(),
        _ => text.to_string(),
    }
}

/// Every setting as `name=value`, a line each.
pub fn list(ck: &Checker, src: &Sources) -> String {
    (0..ck.settings.len()).map(|k| format!("  {}={}\n", ck.settings[k].name, written(ck, src, k))).collect()
}

pub fn unknown(ck: &Checker, src: &Sources, name: &str) -> String {
    format!("`{name}` is not a setting of this program. It has these, each with what it is when nothing is said:\n{}", list(ck, src))
}

/// Why a value can't be taken.
pub enum Wrong {
    NotWhole,
    TooLarge,
    NotNumber,
    NoUnit,
    /// with the name that was written
    NoSuchUnit(String),
    OtherMeasure,
    NotMeasure,
    NotBool,
    Outside,
}

pub fn why(ck: &Checker, src: &Sources, k: usize, w: &Wrong) -> String {
    let name = &ck.settings[k].name;
    let as_in = format!("{name}={}", written(ck, src, k));
    match w {
        Wrong::NotWhole => format!("`{name}` is a whole number, as in `{as_in}`"),
        Wrong::TooLarge => format!("it is too large for `{name}`, which is `{}`", base(ck, k)),
        Wrong::NotNumber => format!("`{name}` is a number, as in `{as_in}`"),
        Wrong::NoUnit => format!("it needs its unit, as in `{as_in}`"),
        Wrong::NoSuchUnit(u) => format!("there is no unit `{u}`"),
        Wrong::OtherMeasure => format!("it measures something else than `{name}`, which is written as in `{as_in}`"),
        Wrong::NotMeasure => format!("`{name}` is a measurement, as in `{as_in}`"),
        Wrong::NotBool => format!("`{name}` is `true` or `false`"),
        Wrong::Outside => format!("it {}", outside(ck, k).unwrap_or_default()),
    }
}

/// `is outside Speed, which goes from ... to ...`, for a setting with a range type.
pub fn outside(ck: &Checker, k: usize) -> Option<String> {
    let Ty::Range(n) = &ck.settings[k].value.ty else { return None };
    let r = &ck.ranges[&**n];
    Some(format!("is outside `{n}`, which goes from {} to {}", ck.show_const(r.lo, &r.base), ck.show_const(r.hi, &r.base)))
}

/// `-12`, `0.5`, `3e-2` at the start of a text: the number and what follows it.
fn number(s: &str) -> Option<(f64, &str)> {
    let b = s.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_digit());
    let mut i = usize::from(b.first() == Some(&b'-'));
    if !digit(i) {
        return None;
    }
    while digit(i) {
        i += 1;
    }
    if b.get(i) == Some(&b'.') && digit(i + 1) {
        i += 1;
        while digit(i) {
            i += 1;
        }
    }
    if b.get(i) == Some(&b'e') {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        if digit(j) {
            while digit(j) {
                j += 1;
            }
            i = j;
        }
    }
    if i >= 64 {
        return None;
    }
    s[..i].parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| (v, &s[i..]))
}

/// A number with its unit, in the unit that everything is kept in.
fn measure(ck: &Checker, s: &str, want: [i8; 6]) -> Result<f64, Wrong> {
    let Some((mut v, mut rest)) = number(s) else { return Err(Wrong::NotMeasure) };
    if rest.is_empty() {
        return Err(Wrong::NoUnit);
    }
    let mut d = [0i32; 6];
    let mut times = true;
    loop {
        let b = rest.as_bytes();
        let mut n = 0;
        while n < b.len() && (b[n].is_ascii_alphabetic() || b[n] == b'_' || (n > 0 && b[n].is_ascii_digit())) {
            n += 1;
        }
        let Some((_, dim, k)) = ck.unit_table.iter().find(|u| u.0 == rest[..n]) else {
            return Err(Wrong::NoSuchUnit(if n > 0 { rest[..n].to_string() } else { rest.to_string() }));
        };
        rest = &rest[n..];
        let mut power = 1;
        let b = rest.as_bytes();
        if b.first() == Some(&b'^') && b.get(1).is_some_and(|c| c.is_ascii_digit()) {
            power = (b[1] - b'0') as usize;
            rest = &rest[2..];
        }
        for _ in 0..power {
            v = if times { v * k } else { v / k };
            for i in 0..6 {
                d[i] += if times { dim.0[i] as i32 } else { -(dim.0[i] as i32) };
            }
        }
        if rest.is_empty() {
            break;
        }
        match rest.as_bytes()[0] {
            b'/' => times = false,
            b'*' => times = true,
            _ => return Err(Wrong::NoSuchUnit(rest.to_string())),
        }
        rest = &rest[1..];
    }
    // an angle along a length is the length of the arc
    if d[0] != 0 && d[5] > 0 {
        d[5] = 0;
    }
    if (0..6).any(|i| d[i] != want[i] as i32) {
        return Err(Wrong::OtherMeasure);
    }
    Ok(v)
}

pub enum Read {
    I(i128),
    F(f64),
    B(bool),
    S(String),
}

/// The value of setting `k` from what was written for it.
pub fn read(ck: &Checker, k: usize, v: &str) -> Result<Read, Wrong> {
    let limits = match &ck.settings[k].value.ty {
        Ty::Range(n) => Some((ck.ranges[&**n].lo, ck.ranges[&**n].hi)),
        _ => None,
    };
    let inside = |c: Const| limits.map_or(true, |(lo, hi)| c >= lo && c <= hi);
    match base(ck, k) {
        Ty::Int(kind) => {
            let digits = v.strip_prefix('-').unwrap_or(v);
            if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
                return Err(Wrong::NotWhole);
            }
            let n = v.parse::<i128>().ok().filter(|n| *n >= kind.min().max(i64::MIN as i128) && *n <= kind.max().min(i64::MAX as i128)).ok_or(Wrong::TooLarge)?;
            if !inside(Const::I(n)) {
                return Err(Wrong::Outside);
            }
            Ok(Read::I(n))
        }
        Ty::F64 => match number(v) {
            Some((x, "")) if inside(Const::F(x)) => Ok(Read::F(x)),
            Some((_, "")) => Err(Wrong::Outside),
            _ => Err(Wrong::NotNumber),
        },
        Ty::Qty(d) => {
            let x = measure(ck, v, d.0)?;
            if !inside(Const::F(x)) {
                return Err(Wrong::Outside);
            }
            Ok(Read::F(x))
        }
        Ty::Bool => match v {
            "true" => Ok(Read::B(true)),
            "false" => Ok(Read::B(false)),
            _ => Err(Wrong::NotBool),
        },
        _ => Ok(Read::S(v.to_string())),
    }
}
