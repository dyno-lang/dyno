//! `dyno test --faults`: every test again with one sensor going wrong, to see
//! what the motors do then. The sensor goes quiet, keeps its last reading, or
//! jumps between far too high and far too low, from the moment a motor is
//! first on. The asserts of the test don't end such a run: it is the script
//! of what happens around the program, and goes on.

use super::{Flow, Run, R, V};
use crate::check::Const;
use crate::hir::Ty;
use std::io::Write;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub enum Wrong {
    Quiet,
    Frozen,
    Jumping,
}

/// A run that takes this long is in a loop that its clock doesn't end.
const REAL: Duration = Duration::from_secs(2);

/// One run of a test with a sensor that goes wrong, or the one to compare with.
pub struct Trial {
    fault: Option<(usize, Wrong)>,
    /// when it went wrong
    from: Option<f64>,
    /// what a frozen sensor read then, for each set of values it is asked with
    froze: Vec<(Vec<f64>, Option<V>)>,
    /// a jumping sensor is too high and too low in turn
    high: bool,
    /// asserts that didn't hold
    failed: usize,
    panic: Option<String>,
    /// the run is stopped when its clock passes this
    until: f64,
    began: Instant,
    over: bool,
    /// when a motor that was on was last turned off
    pub last_off: f64,
}

/// How a run ended.
struct Outcome {
    from: Option<f64>,
    failed: usize,
    panic: Option<String>,
    over: bool,
    /// how long the test took, on its own clock
    took: f64,
    /// the motors that were on at the end, with what they had
    on: Vec<(usize, V)>,
    last_off: f64,
    /// the sensors that the test gave a reading
    given: Vec<usize>,
}

/// The lowest and the highest value of a type that has them.
pub fn ends(t: &Ty, ck: &crate::check::Checker) -> Option<(V, V)> {
    let v = |c: Const| match c {
        Const::I(n) => V::I(n),
        Const::F(x) => V::F(x),
        Const::B(b) => V::B(b),
    };
    match t {
        Ty::Range(n) => ck.ranges.get(&**n).map(|r| (v(r.lo), v(r.hi))),
        Ty::Int(k) if k.bits < 64 => {
            let top = 1i128 << (k.bits as u32 - k.signed as u32);
            Some((V::I(if k.signed { -top } else { 0 }), V::I(top - 1)))
        }
        _ => None,
    }
}

fn span(s: f64) -> String {
    if s < 0.9995 {
        format!("{:.0} ms", s * 1000.0)
    } else {
        format!("{} s", super::text::general((s * 10.0).round() / 10.0))
    }
}

impl Run<'_> {
    /// The sensor of this run goes wrong once a motor is on. This is asked
    /// wherever the world of the test can change or is looked at.
    pub(super) fn begin(&mut self) {
        let (on, now) = (self.world.any_on(), self.now);
        let Some(t) = &mut self.world.trial else { return };
        let (Some((s, kind)), None, true) = (t.fault, t.from, on) else { return };
        t.from = Some(now);
        if kind == Wrong::Frozen {
            // what it reads at this moment, for every set of values it was given
            for keys in self.world.keys(s) {
                if let Ok(v) = self.real_reading(s, &keys) {
                    if let Some(t) = &mut self.world.trial {
                        t.froze.push((keys, v));
                    }
                }
            }
        }
    }

    /// What the sensor reads in this run, if this is the one that has gone wrong.
    pub(super) fn wrong(&mut self, s: usize, keys: &[f64]) -> R<Option<Option<V>>> {
        self.begin();
        let kind = match &self.world.trial {
            Some(t) if t.fault.is_some_and(|f| f.0 == s) => t.from.and(t.fault).map(|f| f.1),
            _ => None,
        };
        let Some(kind) = kind else { return Ok(None) };
        if kind == Wrong::Quiet {
            self.world.late = 0.0;
            return Ok(Some(None));
        }
        if kind == Wrong::Frozen {
            if let Some(f) = self.world.trial.as_ref().and_then(|t| t.froze.iter().find(|f| f.0 == keys)) {
                let v = f.1.clone();
                self.world.late = 0.0;
                return Ok(Some(v));
            }
        }
        let real = self.real_reading(s, keys)?;
        let ends = self.world.ends(s);
        let Some(t) = &mut self.world.trial else { unreachable!() };
        if kind == Wrong::Frozen {
            t.froze.push((keys.to_vec(), real.clone()));
            return Ok(Some(real));
        }
        t.high = !t.high;
        let high = t.high;
        Ok(Some(real.map(|v| match (ends, v) {
            (Some((lo, hi)), _) => {
                if high {
                    hi
                } else {
                    lo
                }
            }
            (_, V::F(x)) => {
                let far = 1000.0 * (x.abs() + 1.0);
                V::F(if high { x + far } else { x - far })
            }
            (_, V::I(n)) => {
                let far = 1000i128.saturating_mul(n.saturating_abs().saturating_add(1));
                let most = i64::MAX as i128;
                V::I(if high { n.saturating_add(far).min(most) } else { n.saturating_sub(far).max(-most) })
            }
            (_, V::B(_)) => V::B(high),
            (_, v) => v,
        })))
    }

    /// In a run for `--faults` nothing is printed, and a run that goes on for
    /// too long is stopped.
    pub(super) fn trying(&self) -> bool {
        self.world.trial.is_some()
    }

    pub(super) fn over(&mut self) -> R<()> {
        let now = self.now;
        if let Some(t) = &mut self.world.trial {
            if !t.over && (now > t.until || t.began.elapsed() > REAL) {
                t.over = true;
                return Err(Flow::Stop);
            }
        }
        Ok(())
    }

    /// An assert that doesn't hold is counted. Is this such a run?
    pub(super) fn counted(&mut self) -> bool {
        match &mut self.world.trial {
            Some(t) => {
                t.failed += 1;
                true
            }
            None => false,
        }
    }

    /// A panic says nothing in such a run, and is kept.
    pub(super) fn kept_panic(&mut self, loc: &str, msg: &[u8]) -> bool {
        match &mut self.world.trial {
            Some(t) => {
                if t.panic.is_none() && !t.over {
                    let text = String::from_utf8_lossy(msg);
                    t.panic = Some(format!("{loc}: {}", text.lines().next().unwrap_or("")));
                }
                true
            }
            None => false,
        }
    }

    fn trial(&mut self, test: usize, fault: Option<(usize, Wrong)>, until: f64, settle: f64) -> Outcome {
        self.now = 0.0;
        self.world.reset();
        self.settings = super::settings(self.ck);
        self.io_reset();
        self.due = false;
        self.world.trial = Some(Trial { fault, from: None, froze: vec![], high: false, failed: 0, panic: None, until, began: Instant::now(), over: false, last_off: 0.0 });
        let ended = self.invoke(test, vec![]).is_ok();
        let took = self.now;
        if ended {
            // the rules go on looking while nothing else happens
            if let Some(t) = &mut self.world.trial {
                t.until = f64::INFINITY;
                t.began = Instant::now();
            }
            let _ = self.nap(settle);
        }
        let on = self.world.on();
        let given = self.world.given();
        let last_off = self.world.trial.as_ref().map_or(0.0, |t| t.last_off);
        let _ = self.shut_down(false);
        let t = self.world.trial.take().unwrap();
        Outcome { from: t.from, failed: t.failed, panic: t.panic, over: t.over, took, on, last_off, given }
    }

    /// One of a group as a program writes it: `angle(Joint.Pan)`.
    fn written(&self, member: &str) -> String {
        match self.ck.families.iter().find(|g| g.members.iter().any(|m| m.0 == member)) {
            Some(g) => {
                let m = g.members.iter().find(|m| m.0 == member).unwrap();
                let which: Vec<String> = g.by.iter().zip(&g.cases).zip(&m.1).map(|((by, cases), k)| format!("{}.{}", by.1, cases[*k])).collect();
                format!("{}({})", g.name, which.join(", "))
            }
            None => member.to_string(),
        }
    }

    fn having(&mut self, on: &[(usize, V)]) -> String {
        let mut all = vec![];
        for (m, v) in on {
            let (name, ty) = self.world.motor(*m);
            let mut text = vec![];
            let _ = self.show(&mut text, &ty, v, true);
            all.push(format!("{} at {}", self.written(&name), String::from_utf8_lossy(&text)));
        }
        all.join(", ")
    }

    /// `dyno test --faults`, after the tests themselves.
    pub fn fault_tests(&mut self) {
        let tests: Vec<usize> = (0..self.fns.len()).filter(|i| self.fns[*i].test).collect();
        // long enough for every reading to run out, and for one more look at the rules
        let mut settle: f64 = 0.0;
        for f in self.world.fresh() {
            if let Ok((V::F(good), _)) = self.invoke(f, vec![]) {
                settle = settle.max(good);
            }
        }
        settle += 0.02;
        let _ = writeln!(self.out, "\nfaults: every test again with one sensor gone wrong, from the moment a motor is first on");
        let (mut runs, mut marked) = (0, 0);
        for test in tests {
            let name = self.fns[test].name.clone();
            let clean = self.trial(test, None, f64::INFINITY, settle);
            if clean.panic.is_some() || clean.failed > 0 {
                let _ = writeln!(self.out, "\n{name}\n  not tried: the test fails");
                continue;
            }
            let until = clean.took + clean.took.max(60.0);
            let mut lines = vec![];
            for s in &clean.given {
                for (kind, word) in [(Wrong::Quiet, "quiet"), (Wrong::Frozen, "frozen"), (Wrong::Jumping, "jumping")] {
                    if !self.world.can(*s, kind) {
                        continue;
                    }
                    let o = self.trial(test, Some((*s, kind)), until, settle);
                    // no motor was on in this test
                    let Some(from) = o.from else { continue };
                    runs += 1;
                    // a motor that is on at the end of the test anyway says nothing
                    let new: Vec<(usize, V)> = o.on.iter().filter(|m| !clean.on.iter().any(|c| c.0 == m.0)).cloned().collect();
                    let (said, mark) = if let Some(p) = &o.panic {
                        (format!("the program panicked at {p}"), true)
                    } else if o.over {
                        let state = if o.on.is_empty() { "every motor off".to_string() } else { self.having(&o.on) };
                        (format!("the test never came to its end. {state}"), true)
                    } else if !new.is_empty() {
                        (format!("still on at the end: {}", self.having(&new)), true)
                    } else {
                        let off = match (o.on.is_empty(), o.last_off - from) {
                            (false, _) => format!("{}, as without the fault", self.having(&o.on)),
                            (_, later) if later < 0.0 => "no motor was on any more".to_string(),
                            (_, later) if later < 0.0005 => "motors off at once".to_string(),
                            (_, later) => format!("motors off {} later", span(later)),
                        };
                        let same = if o.failed == 0 { ". Every assert still holds" } else { "" };
                        (format!("{off}{same}"), false)
                    };
                    marked += mark as usize;
                    let sensor = self.written(&self.world.sensor_name(*s));
                    lines.push(format!("  {:<27} {said}{}", format!("{sensor} {word}"), if mark { "   <-" } else { "" }));
                }
            }
            if lines.is_empty() {
                let _ = writeln!(self.out, "\n{name}\n  nothing to try: no motor is on in it, or it gives no sensor a reading");
            } else {
                let _ = writeln!(self.out, "\n{name}\n{}", lines.join("\n"));
            }
            self.flush();
        }
        let _ = writeln!(self.out, "\n{runs} run{} with a fault, {marked} to look at", if runs == 1 { "" } else { "s" });
        self.flush();
    }
}
