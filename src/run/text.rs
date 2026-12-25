//! Values as text, the way the runtime in C writes them.

use super::{Run, R, V};
use crate::hir::Ty;
use std::cmp::Ordering;

/// A whole number of any size, lowest part first: `dy_big` in the runtime.
#[derive(Clone)]
struct Big(Vec<u32>);

impl Big {
    fn of(mut v: u64) -> Big {
        let mut w = vec![];
        while v != 0 {
            w.push(v as u32);
            v >>= 32;
        }
        Big(w)
    }

    fn mul(&mut self, m: u32) {
        let mut c = 0u64;
        for w in &mut self.0 {
            c += *w as u64 * m as u64;
            *w = c as u32;
            c >>= 32;
        }
        if c != 0 {
            self.0.push(c as u32);
        }
    }

    fn pow10(&mut self, mut k: i32) {
        while k >= 9 {
            self.mul(1_000_000_000);
            k -= 9;
        }
        (0..k).for_each(|_| self.mul(10));
    }

    fn shl(&mut self, bits: i32) {
        let (words, r) = (bits as usize / 32, bits as usize % 32);
        if self.0.is_empty() {
            return;
        }
        if r != 0 {
            let top = self.0[self.0.len() - 1] >> (32 - r);
            for i in (1..self.0.len()).rev() {
                self.0[i] = self.0[i] << r | self.0[i - 1] >> (32 - r);
            }
            self.0[0] <<= r;
            if top != 0 {
                self.0.push(top);
            }
        }
        self.0.splice(0..0, std::iter::repeat(0).take(words));
    }

    fn cmp(&self, b: &Big) -> Ordering {
        self.0.len().cmp(&b.0.len()).then_with(|| self.0.iter().rev().cmp(b.0.iter().rev()))
    }

    fn add(&mut self, b: &Big) {
        let n = self.0.len().max(b.0.len());
        self.0.resize(n, 0);
        let mut c = 0u64;
        for i in 0..n {
            c += self.0[i] as u64 + b.0.get(i).copied().unwrap_or(0) as u64;
            self.0[i] = c as u32;
            c >>= 32;
        }
        if c != 0 {
            self.0.push(c as u32);
        }
    }

    /// `b` is not larger.
    fn sub(&mut self, b: &Big) {
        let mut c = 0i64;
        for i in 0..self.0.len() {
            c += self.0[i] as i64 - b.0.get(i).copied().unwrap_or(0) as i64;
            self.0[i] = c as u32;
            c >>= 32;
        }
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }
}

/// `dy_digits`: the shortest digits that read back as `f * 2^e`, and the power
/// of ten of the first one. Rust's own are the same but for one case: of two
/// that are as near, the runtime takes the even one.
fn digits(f: u64, e: i32, edge: bool) -> (Vec<u8>, i32) {
    let even = f & 1 == 0;
    let bits = 64 - f.leading_zeros() as i32;
    let (mut r, mut s, mut up, mut down) = (Big::of(f), Big::of(1), Big::of(1), Big::of(1));
    // r / s is the number, and up / s and down / s are half the way to its neighbours
    r.shl(e.max(0) + 1 + edge as i32);
    s.shl((-e).max(0) + 1 + edge as i32);
    up.shl(e.max(0) + edge as i32);
    down.shl(e.max(0));
    let mut k = ((e + bits - 1) as f64 * 0.30102999566398114 - 1e-10).ceil() as i32;
    if k >= 0 {
        s.pow10(k);
    } else {
        r.pow10(-k);
        up.pow10(-k);
        down.pow10(-k);
    }
    let reaches = |r: &Big, up: &Big, s: &Big| {
        let mut sum = r.clone();
        sum.add(up);
        if even { sum.cmp(s) != Ordering::Less } else { sum.cmp(s) == Ordering::Greater }
    };
    if reaches(&r, &up, &s) {
        k += 1;
    } else {
        r.mul(10);
        up.mul(10);
        down.mul(10);
    }
    let mut d = vec![];
    loop {
        let mut digit = 0;
        while r.cmp(&s) != Ordering::Less {
            r.sub(&s);
            digit += 1;
        }
        let low = if even { r.cmp(&down) != Ordering::Greater } else { r.cmp(&down) == Ordering::Less };
        let mut high = reaches(&r, &up, &s);
        if !low && !high {
            d.push(b'0' + digit);
            r.mul(10);
            up.mul(10);
            down.mul(10);
            continue;
        }
        if low && high {
            r.shl(1);
            let c = r.cmp(&s);
            high = c == Ordering::Greater || (c == Ordering::Equal && digit & 1 == 1);
        }
        d.push(b'0' + digit + high as u8);
        return (d, k - 1);
    }
}

/// `dy_float_text`: as `%g` does it, but without a power of ten for the sizes
/// that people read.
/// Roll, pitch and yaw of a turn, from seven numbers of its rows, as the C
/// code works them out. Looking straight up or down, roll and yaw are one turn.
fn turns(xx: f64, xy: f64, yx: f64, yy: f64, zx: f64, zy: f64, zz: f64) -> [f64; 3] {
    // Kept between -1 and 1 by comparing. `min` and `max` need not keep the
    // sign of a zero, a newer Rust doesn't, and `asin` hands a `-0` on.
    let mut sine = 0.0 - zx;
    if !(sine < 1.0) {
        sine = 1.0;
    }
    if !(sine > -1.0) {
        sine = -1.0;
    }
    let (mut roll, pitch, mut yaw) = (0.0, sine.asin(), (-xy).atan2(yy));
    if zx.abs() < 0.999999 {
        roll = zy.atan2(zz);
        yaw = yx.atan2(xx);
    }
    [roll, pitch, yaw]
}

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
    let (f, e, edge) = if single {
        let b = (a as f32).to_bits();
        let (f, e) = ((b & 0x7fffff) as u64, (b >> 23 & 0xff) as i32);
        (if e != 0 { f | 0x800000 } else { f }, e.max(1) - 150, f == 0 && e > 1)
    } else {
        let b = a.to_bits();
        let (f, e) = (b & 0xfffffffffffff, (b >> 52 & 0x7ff) as i32);
        (if e != 0 { f | 1 << 52 } else { f }, e.max(1) - 1075, f == 0 && e > 1)
    };
    let (d, power) = digits(f, e, edge);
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
        return if v.is_nan() { "nan".into() } else { format!("{v}") };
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
    /// A value that is nested very deeply fills the stack, as it does in C.
    pub fn show(&mut self, b: &mut Vec<u8>, t: &Ty, v: &V, nested: bool) -> R<()> {
        if matches!(v, V::L(_) | V::R(_) | V::E(_, Some(_)) | V::M(_)) && !self.room() {
            return Err(self.panic_at(&format!("a `{t}`"), b"this value is nested too deeply, the stack is full"));
        }
        match (t, v) {
            _ if self.ck.handle_of(t).is_some() => b.extend(self.ck.handle_of(t).unwrap().bytes()),
            (Ty::Range(n), _) => {
                let base = self.ck.ranges[&**n].base.clone();
                self.show(b, &base, v, nested)?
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
                    self.show(b, x, v, true)?;
                }
                b.push(b']');
            }
            (Ty::Map(k, x), V::M(m)) => {
                b.push(b'[');
                if m.len() == 0 {
                    b.push(b':');
                }
                for (i, (key, v)) in m.pairs().enumerate() {
                    if i > 0 {
                        b.extend(b", ");
                    }
                    self.show(b, k, key, true)?;
                    b.extend(b": ");
                    self.show(b, x, v, true)?;
                }
                b.push(b']');
            }
            // there is nothing of a function to show but what it takes and gives
            (Ty::Fn(..), V::Fn(..)) => b.extend(t.to_string().bytes()),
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
                    self.show(b, x, &f[from + i], true)?;
                }
                if from > 0 {
                    // roll, pitch and yaw again, as the C code works them out
                    let at = |k: usize| if let V::F(x) = f[k] { x } else { 0.0 };
                    let (xx, xy, yx, yy, zx, zy, zz) = (at(0), at(1), at(3), at(4), at(6), at(7), at(8));
                    for angle in turns(xx, xy, yx, yy, zx, zy, zz) {
                        b.extend(format!(", {} rad", float_text(angle + 0.0, false)).bytes());
                    }
                }
                b.push(b')');
            }
            (Ty::Named(n, _), V::R(f)) => {
                let fields = self.fields(t);
                b.extend(format!("{n} {{").bytes());
                for (i, (name, x)) in fields.iter().enumerate() {
                    b.extend(format!("{} {name}: ", if i > 0 { "," } else { "" }).bytes());
                    self.show(b, x, &f[i], true)?;
                }
                b.extend(if fields.is_empty() { &b"}"[..] } else { b" }" });
            }
            (Ty::Named(..), V::E(tag, parts)) => {
                let vs = self.variants(t);
                let (name, tys) = &vs[*tag as usize];
                b.extend(name.bytes());
                for (j, x) in tys.iter().enumerate() {
                    b.extend(if j > 0 { &b", "[..] } else { b"(" });
                    self.show(b, x, &parts.as_ref().unwrap()[j], true)?;
                }
                if !tys.is_empty() {
                    b.push(b')');
                }
            }
            _ => unreachable!("a `{t}` that is {v:?}"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::hint::black_box;

    /// A frame that isn't turned has a pitch of zero, not of minus zero,
    /// whichever sign its zero came with.
    #[test]
    fn no_turn_no_minus() {
        for zero in [0.0f64, -0.0] {
            let z = black_box(zero);
            let [roll, pitch, yaw] = super::turns(1.0, z, z, 1.0, z, z, 1.0);
            assert!(pitch == 0.0 && pitch.is_sign_positive(), "pitch {pitch:?} from {zero:?}");
            assert!(roll == 0.0 && yaw == 0.0);
        }
        // straight down, and a number that is none
        assert_eq!(super::turns(0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0)[1], -std::f64::consts::FRAC_PI_2);
        assert_eq!(super::turns(1.0, 0.0, 0.0, 1.0, f64::NAN, 0.0, 1.0)[1], std::f64::consts::FRAC_PI_2);
    }
}
