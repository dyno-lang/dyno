//! Values as text, the way the runtime in C writes them.

use super::{Run, V};
use crate::hir::Ty;

/// The shortest digits that read back as the same number, and the power of
/// ten of the first one.
fn digits(a: f64, single: bool) -> (Vec<u8>, i32) {
    let s = if single { format!("{:e}", a as f32) } else { format!("{a:e}") };
    let (m, e) = s.split_once('e').unwrap();
    (m.bytes().filter(|b| b.is_ascii_digit()).collect(), e.parse().unwrap())
}

/// `dy_float_text`: as `%g` does it, but without a power of ten for the sizes
/// that people read.
pub fn float_text(v: f64, single: bool) -> String {
    let v = if single { v as f32 as f64 } else { v };
    if v.is_nan() {
        return "nan".into();
    }
    let mut t = String::new();
    if v.is_sign_negative() {
        t.push('-');
    }
    if v.is_infinite() {
        return t + "inf";
    }
    if v == 0.0 {
        return t + "0";
    }
    let a = v.abs();
    let (d, power) = digits(a, single);
    let n = d.len() as i32;
    let ch = |i: usize| d[i] as char;
    if (power < -4 || power >= n) && !(a >= 1e-5 && a < 1e16) {
        t.push(ch(0));
        if n > 1 {
            t.push('.');
        }
        (1..d.len()).for_each(|i| t.push(ch(i)));
        t.push('e');
        t.push(if power < 0 { '-' } else { '+' });
        t += &format!("{:02}", power.abs());
    } else if power >= n {
        t += &(a as u64).to_string();
    } else if power < 0 {
        t += "0.";
        (power + 1..0).for_each(|_| t.push('0'));
        (0..d.len()).for_each(|i| t.push(ch(i)));
    } else {
        for i in 0..d.len().max(power as usize + 1) {
            if i == power as usize + 1 {
                t.push('.');
            }
            t.push(if i < d.len() { ch(i) } else { '0' });
        }
    }
    t
}

/// What C's `%g` writes, for the one message that uses it.
pub fn general(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return format!("{v}");
    }
    let s = format!("{v:.5e}");
    let (m, e) = s.split_once('e').unwrap();
    let e: i32 = e.parse().unwrap();
    let trim = |s: String| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if e < -4 || e >= 6 {
        return format!("{}e{}{:02}", trim(m.to_string()), if e < 0 { '-' } else { '+' }, e.abs());
    }
    trim(format!("{v:.*}", (5 - e).max(0) as usize))
}

impl Run<'_> {
    /// `nested` is set inside another value, where a text stands in quotes.
    pub fn show(&mut self, b: &mut Vec<u8>, t: &Ty, v: &V, nested: bool) {
        match (t, v) {
            (Ty::Range(n), _) => {
                let base = self.ck.ranges[&**n].base.clone();
                self.show(b, &base, v, nested)
            }
            (Ty::Int(_), V::I(n)) => b.extend(n.to_string().bytes()),
            (Ty::F64 | Ty::F32, V::F(f)) => {
                let s = float_text(*f, *t == Ty::F32);
                b.extend(s.bytes());
                if f.is_finite() && !s.contains(['.', 'e']) {
                    b.extend(b".0");
                }
            }
            (Ty::Qty(d), V::F(f)) => {
                b.extend(float_text(*f, false).bytes());
                b.push(b' ');
                b.extend(d.name().bytes());
            }
            (Ty::Bool, V::B(x)) => b.extend(if *x { &b"true"[..] } else { b"false" }),
            (Ty::Str, V::S(s)) => {
                if nested {
                    b.push(b'"');
                }
                b.extend(s.iter());
                if nested {
                    b.push(b'"');
                }
            }
            (Ty::Unit | Ty::Never, _) => b.extend(b"()"),
            (Ty::List(x) | Ty::Array(x, _), V::L(items)) => {
                b.push(b'[');
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        b.extend(b", ");
                    }
                    self.show(b, x, v, true);
                }
                b.push(b']');
            }
            (Ty::Named(n, a), V::R(f)) if matches!(&**n, "vector" | "point" | "pose") => {
                let fields = self.fields(t);
                let (head, from) = match &**n {
                    "vector" => (format!("{}.vec(", a[1]), 0),
                    "point" => (format!("{}.point(", a[0]), 0),
                    _ => (format!("{}.on({}, ", a[0], a[1]), 9),
                };
                b.extend(head.bytes());
                for (i, (_, x)) in fields[from..].iter().enumerate() {
                    if i > 0 {
                        b.extend(b", ");
                    }
                    self.show(b, x, &f[from + i], true);
                }
                if from > 0 {
                    // roll, pitch and yaw again, as the C code works them out
                    let at = |k: usize| if let V::F(x) = f[k] { x } else { 0.0 };
                    let (xx, xy, yx, yy, zx, zy, zz) = (at(0), at(1), at(3), at(4), at(6), at(7), at(8));
                    let (mut roll, pitch, mut yaw) = (0.0, (0.0 - zx).min(1.0).max(-1.0).asin(), (-xy).atan2(yy));
                    if zx.abs() < 0.999999 {
                        roll = zy.atan2(zz);
                        yaw = yx.atan2(xx);
                    }
                    for angle in [roll, pitch, yaw] {
                        b.extend(format!(", {} rad", float_text(angle, false)).bytes());
                    }
                }
                b.push(b')');
            }
            (Ty::Named(n, _), V::R(f)) => {
                let fields = self.fields(t);
                b.extend(format!("{n} {{").bytes());
                for (i, (name, x)) in fields.iter().enumerate() {
                    b.extend(format!("{} {name}: ", if i > 0 { "," } else { "" }).bytes());
                    self.show(b, x, &f[i], true);
                }
                b.extend(if fields.is_empty() { &b"}"[..] } else { b" }" });
            }
            (Ty::Named(..), V::E(tag, parts)) => {
                let vs = self.variants(t);
                let (name, tys) = &vs[*tag as usize];
                b.extend(name.bytes());
                for (j, x) in tys.iter().enumerate() {
                    b.extend(if j > 0 { &b", "[..] } else { b"(" });
                    self.show(b, x, &parts.as_ref().unwrap()[j], true);
                }
                if !tys.is_empty() {
                    b.push(b')');
                }
            }
            _ => unreachable!("a `{t}` that is {v:?}"),
        }
    }
}
