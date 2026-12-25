//! Physical dimensions. Every quantity is stored in SI base units, so a unit
//! is only a scale factor at compile time and costs nothing at run time.

/// Exponents of metre, kilogram, second, ampere, kelvin and radian.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Dim(pub [i8; 6]);

impl Dim {
    pub fn is_none(self) -> bool {
        self.0 == [0; 6]
    }
    pub fn mul(self, o: Dim) -> Dim {
        self.times(o).settle()
    }
    pub fn div(self, o: Dim) -> Dim {
        self.over(o).settle()
    }
    /// The steps inside one product, where the angle is still counted:
    /// `turns * 80cm / 1rev` is a length whichever way it is grouped.
    pub fn times(self, o: Dim) -> Dim {
        Dim(std::array::from_fn(|i| self.0[i].saturating_add(o.0[i])))
    }
    pub fn over(self, o: Dim) -> Dim {
        Dim(std::array::from_fn(|i| self.0[i].saturating_sub(o.0[i])))
    }
    /// An angle times a length is the length along the arc, so the angle goes
    /// away. Without a length it stays, which keeps `rpm` and `Hz` apart, and
    /// so does an angle below the line: `5mm/rev` is still for each turn until
    /// it meets an angle.
    pub fn settle(mut self) -> Dim {
        if self.0[0] != 0 && self.0[5] > 0 {
            self.0[5] = 0;
        }
        self
    }
    /// The same apart from the angle.
    pub fn turns_into(self, o: Dim) -> bool {
        self.0[..5] == o.0[..5] && self.0[5] != o.0[5]
    }
    pub fn pow(self, n: i8) -> Dim {
        Dim(std::array::from_fn(|i| self.0[i].saturating_mul(n)))
    }
    pub fn sqrt(self) -> Option<Dim> {
        self.0.iter().all(|e| e % 2 == 0).then(|| Dim(std::array::from_fn(|i| self.0[i] / 2)))
    }

    pub fn name(self) -> String {
        const KNOWN: &[(&str, [i8; 6])] = &[
            ("N", [1, 1, -2, 0, 0, 0]),
            ("J", [2, 1, -2, 0, 0, 0]),
            ("W", [2, 1, -3, 0, 0, 0]),
            ("Pa", [-1, 1, -2, 0, 0, 0]),
            ("V", [2, 1, -3, -1, 0, 0]),
            ("ohm", [2, 1, -3, -2, 0, 0]),
            ("Hz", [0, 0, -1, 0, 0, 0]),
        ];
        if let Some(k) = KNOWN.iter().find(|k| k.1 == self.0) {
            return k.0.into();
        }
        // a known unit for each bit of angle: `J/rad`
        if let (Some(k), n @ ..=-1) = (KNOWN.iter().find(|k| k.1[..5] == self.0[..5]), self.0[5]) {
            return if n == -1 { format!("{}/rad", k.0) } else { format!("{}/rad^{}", k.0, -n) };
        }
        let base = ["m", "kg", "s", "A", "K", "rad"];
        let part = |sign: i8| {
            let v: Vec<String> = (0..6)
                .filter(|&i| self.0[i] * sign > 0)
                .map(|i| match self.0[i].abs() {
                    1 => base[i].to_string(),
                    n => format!("{}^{n}", base[i]),
                })
                .collect();
            v
        };
        let (top, bottom) = (part(1), part(-1));
        let mut s = if top.is_empty() { "1".to_string() } else { top.join("*") };
        for b in bottom {
            s += "/";
            s += &b;
        }
        s
    }
}

/// `x to unit`. A measurement is kept in the unit it is built on, so the way
/// back is a division, and `30deg` came back as 29.999999999999996. A result
/// that is a whole number apart from that last digit is the whole number.
/// The runtime does the same in `dy_to`.
pub fn to(v: f64, k: f64) -> f64 {
    let q = v / k;
    let r = q.round();
    if (q - r).abs() <= r.abs() * 2.0 * f64::EPSILON {
        r
    } else {
        q
    }
}

pub fn builtin() -> Vec<(&'static str, Dim, f64)> {
    use std::f64::consts::PI;
    let m = Dim([1, 0, 0, 0, 0, 0]);
    let kg = Dim([0, 1, 0, 0, 0, 0]);
    let s = Dim([0, 0, 1, 0, 0, 0]);
    let a = Dim([0, 0, 0, 1, 0, 0]);
    let k = Dim([0, 0, 0, 0, 1, 0]);
    let rad = Dim([0, 0, 0, 0, 0, 1]);
    let hz = Dim::default().div(s);
    let n = kg.mul(m).div(s.pow(2));
    let j = n.mul(m);
    let w = j.div(s);
    let v = w.div(a);
    vec![
        ("m", m, 1.0),
        ("km", m, 1e3),
        ("cm", m, 1e-2),
        ("mm", m, 1e-3),
        ("um", m, 1e-6),
        ("ft", m, 0.3048),
        ("kg", kg, 1.0),
        ("g", kg, 1e-3),
        ("lb", kg, 0.45359237),
        ("s", s, 1.0),
        ("ms", s, 1e-3),
        ("us", s, 1e-6),
        ("ns", s, 1e-9),
        ("min", s, 60.0),
        ("h", s, 3600.0),
        ("A", a, 1.0),
        ("mA", a, 1e-3),
        ("K", k, 1.0),
        ("rad", rad, 1.0),
        ("deg", rad, PI / 180.0),
        ("rev", rad, 2.0 * PI),
        ("rpm", rad.div(s), 2.0 * PI / 60.0),
        ("Hz", hz, 1.0),
        ("kHz", hz, 1e3),
        ("MHz", hz, 1e6),
        ("N", n, 1.0),
        ("kN", n, 1e3),
        ("lbf", n, 4.4482216152605),
        ("Pa", n.div(m.pow(2)), 1.0),
        ("kPa", n.div(m.pow(2)), 1e3),
        ("bar", n.div(m.pow(2)), 1e5),
        ("J", j, 1.0),
        ("kJ", j, 1e3),
        ("Wh", j, 3600.0),
        ("W", w, 1.0),
        ("mW", w, 1e-3),
        ("kW", w, 1e3),
        ("V", v, 1.0),
        ("mV", v, 1e-3),
        ("ohm", v.div(a), 1.0),
    ]
}
