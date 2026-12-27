//! What a test has in place of the robot: motors that keep what they were
//! sent, sensors that give the readings of `given`, and the runner that goes
//! through the tests. Each part does what its C does, in the same order.

use super::text::general;
use super::{Flow, Run, NONE, R, V};
use crate::ast::{Role, Stmt, EK};
use crate::check::Checker;
use crate::hir::{FnInst, Ty};
use std::io::Write;

/// How many readings a test can give one sensor, and for how many values a
/// sensor with `fresh` keeps its last reading.
const GIVEN: usize = 64;
const KEPT: usize = 64;

struct Motor {
    name: String,
    off: usize,
    watch: usize,
    /// It gets its `off` value only after a crash.
    crash_only: bool,
    used: bool,
    done: bool,
    on: bool,
    busy: bool,
    any: bool,
    last: V,
    /// What it was sent in this test.
    log: Vec<V>,
    /// Some `sent(name, 200ms)` asks it: each change with its time, and how many there were.
    keeps: bool,
    past: Vec<(f64, V)>,
    /// More changes than the table holds: the oldest are gone.
    lost: bool,
    /// Which of its rules have stopped it in some test.
    missed: Vec<bool>,
    /// The type of its value.
    ty: Ty,
    /// It was on before it got its last value.
    was: bool,
}

struct Reading {
    keys: Vec<f64>,
    from: f64,
    /// How old it is when it comes: `late 200ms`.
    late: f64,
    v: V,
}

struct Sensor {
    name: String,
    /// The function that says for how long a reading is good.
    fresh: Option<usize>,
    /// It keeps its last reading: `fresh` is written on it.
    keeps: bool,
    /// It is asked without values.
    bare: bool,
    /// It may give no reading.
    maybe: bool,
    rows: Vec<Reading>,
    last: Vec<Reading>,
    held: bool,
    /// A reading that changes by itself: which rate moves it, and where it is now.
    moving: Option<(i128, V)>,
    rates: Vec<(i128, usize)>,
    /// What a reading is, without the `?`, and its two ends if it has them.
    gives: Ty,
    ends: Option<(V, V)>,
}

/// What a function without a body is in a test.
#[derive(Clone, Copy)]
enum Leaf {
    Motor(usize),
    Stop(usize),
    Sent(usize),
    Rest(usize),
    Log(usize),
    Missed(usize),
    Sensor(usize),
    Given(usize),
    Changing(usize),
    Age(usize),
    Past(usize),
    /// C code. `able` keeps a program with one of these away.
    Outside,
}

pub struct World {
    motors: Vec<Motor>,
    sensors: Vec<Sensor>,
    leaves: Vec<Leaf>,
    /// Some test gives a reading that changes.
    moves: bool,
    moved_to: f64,
    /// How old the reading was that a sensor gave last.
    pub late: f64,
    pub moving: bool,
    ended: bool,
    finished: bool,
    checking: bool,
    /// A run of a test for `dyno test --faults`.
    pub trial: Option<super::faults::Trial>,
}

/// A value that a sensor is asked with, as the number its table keeps.
fn as_key(v: &V) -> f64 {
    match v {
        V::I(n) => *n as f64,
        V::F(f) => *f,
        V::B(b) => *b as u8 as f64,
        V::E(tag, _) => *tag as f64,
        v => unreachable!("a sensor asked with {v:?}"),
    }
}

impl World {
    pub fn new(fns: &[FnInst], ck: &Checker, testing: bool) -> World {
        let part = |name: &str| fns.iter().position(|f| f.name == name);
        let own = |f: &FnInst| f.name.split('\'').next().unwrap().to_string();
        let mut motors = vec![];
        for f in fns.iter().filter(|f| !f.test) {
            let Some(name) = f.name.strip_suffix("'run") else { continue };
            let rules = ck.funcs.keys().filter(|k| k.starts_with(&format!("{name}'when"))).count().max(1);
            motors.push(Motor {
                name: name.to_string(),
                off: part(&format!("{name}'off")).unwrap(),
                watch: part(&format!("{name}'watch")).unwrap(),
                crash_only: matches!(f.role, Role::Motor(_, _, true)),
                used: false,
                done: false,
                on: false,
                busy: false,
                any: false,
                last: V::Unit,
                log: vec![],
                keeps: ck.past.contains(name),
                past: vec![],
                lost: false,
                missed: vec![false; rules],
                ty: f.params.first().map_or(Ty::Unit, |p| f.vars[p.0].ty.clone()),
                was: false,
            });
        }
        let mut sensors = vec![];
        for f in fns.iter().filter(|f| f.ext && f.ret != Ty::Unit) {
            let Role::Sensor(keeps) = f.role else { continue };
            let rates = fns
                .iter()
                .enumerate()
                .filter_map(|(i, r)| {
                    let (file, lo) = r.name.strip_prefix(&format!("{}'rate'", f.name))?.split_once('_')?;
                    Some(((file.parse::<i128>().ok()? << 32) | lo.parse::<i128>().ok()?, i))
                })
                .collect();
            sensors.push(Sensor {
                name: f.name.clone(),
                fresh: part(&format!("{}'fresh", f.name)),
                keeps,
                bare: f.params.is_empty(),
                maybe: f.ret.as_option().is_some(),
                rows: vec![],
                last: vec![],
                held: false,
                moving: None,
                rates,
                gives: f.ret.as_option().unwrap_or(&f.ret).clone(),
                ends: super::faults::ends(f.ret.as_option().unwrap_or(&f.ret), ck),
            });
        }
        let motor = |f: &FnInst| motors.iter().position(|m| m.name == own(f));
        let sensor = |f: &FnInst| sensors.iter().position(|s| s.name == own(f));
        let leaves = fns
            .iter()
            .map(|f| {
                let found = match f.role {
                    _ if !f.ext => None,
                    Role::Motor(..) => motor(f).map(Leaf::Motor),
                    Role::Stop => motor(f).map(Leaf::Stop),
                    Role::Sent => motor(f).map(Leaf::Sent),
                    Role::Rest => motor(f).map(Leaf::Rest),
                    Role::Log => motor(f).map(Leaf::Log),
                    Role::Missed => motor(f).map(Leaf::Missed),
                    Role::Sensor(_) => sensor(f).map(Leaf::Sensor),
                    Role::Given => sensor(f).map(Leaf::Given),
                    Role::Changing => sensor(f).map(Leaf::Changing),
                    Role::Age => sensor(f).map(Leaf::Age),
                    Role::Past => motor(f).map(Leaf::Past),
                    Role::Plain | Role::Export => None,
                };
                found.unwrap_or(Leaf::Outside)
            })
            .collect();
        World { motors, sensors, leaves, moves: testing && fns.iter().any(|f| f.name.contains("'rate'")), moved_to: 0.0, late: 0.0, moving: false, trial: None, ended: false, finished: false, checking: false }
    }

    pub fn any_on(&self) -> bool {
        self.motors.iter().any(|m| m.on)
    }

    /// The motors that are on, with what they have.
    pub fn on(&self) -> Vec<(usize, V)> {
        self.motors.iter().enumerate().filter(|m| m.1.on).map(|(i, m)| (i, m.last.clone())).collect()
    }

    pub fn motor(&self, m: usize) -> (String, Ty) {
        (self.motors[m].name.clone(), self.motors[m].ty.clone())
    }

    pub fn sensor_name(&self, s: usize) -> String {
        self.sensors[s].name.clone()
    }

    /// The sensors that this test has given a reading.
    pub fn given(&self) -> Vec<usize> {
        (0..self.sensors.len()).filter(|s| !self.sensors[*s].rows.is_empty() || self.sensors[*s].moving.is_some()).collect()
    }

    /// Every set of values that this test has given the sensor a reading for.
    pub fn keys(&self, s: usize) -> Vec<Vec<f64>> {
        let mut all: Vec<Vec<f64>> = vec![];
        for r in &self.sensors[s].rows {
            if !all.contains(&r.keys) {
                all.push(r.keys.clone());
            }
        }
        if all.is_empty() && self.sensors[s].moving.is_some() {
            all.push(vec![]);
        }
        all
    }

    /// The lowest and the highest reading of a sensor whose type has them.
    pub fn ends(&self, s: usize) -> Option<(V, V)> {
        self.sensors[s].ends.clone()
    }

    /// The functions that say for how long a reading is good.
    pub fn fresh(&self) -> Vec<usize> {
        self.sensors.iter().filter_map(|s| s.fresh).collect()
    }

    /// Can this sensor go wrong this way? Only one that may give no reading
    /// goes quiet, and only a number or a `bool` jumps.
    pub fn can(&self, s: usize, how: super::faults::Wrong) -> bool {
        use super::faults::Wrong;
        match how {
            Wrong::Quiet => self.sensors[s].maybe,
            Wrong::Frozen => true,
            Wrong::Jumping => matches!(self.sensors[s].gives, Ty::Int(_) | Ty::F64 | Ty::F32 | Ty::Qty(_) | Ty::Bool | Ty::Range(_)),
        }
    }

    /// Every test starts with motors that were never used and sensors without readings.
    pub fn reset(&mut self) {
        for s in &mut self.sensors {
            s.moving = None;
            s.rows.clear();
            s.last.clear();
            s.held = false;
        }
        self.moved_to = 0.0;
        self.moving = false;
        for m in &mut self.motors {
            (m.used, m.done, m.on, m.busy, m.any) = (false, false, false, false, false);
            m.log.clear();
            m.past.clear();
            m.lost = false;
        }
        (self.ended, self.finished, self.checking) = (false, false, false);
    }
}

impl<'a> Run<'a> {
    /// A function whose body is the robot.
    pub fn outside(&mut self, i: usize, mut args: Vec<V>) -> R {
        Ok(match self.world.leaves[i] {
            Leaf::Motor(m) => {
                self.move_world()?;
                let w = &mut self.world;
                if w.ended {
                    return Ok(V::B(false));
                }
                let v = args.swap_remove(0);
                let i = m;
                let m = &mut w.motors[m];
                m.was = m.on;
                (m.used, m.on, m.any) = (true, true, true);
                m.last = v.clone();
                m.log.push(v.clone());
                self.keep(i, v);
                V::B(true)
            }
            Leaf::Stop(m) => {
                self.move_world()?;
                let v = args.swap_remove(0);
                let i = m;
                let now = self.now;
                if let (true, Some(t)) = (self.world.motors[m].on, &mut self.world.trial) {
                    t.last_off = now;
                }
                let m = &mut self.world.motors[m];
                (m.on, m.any) = (false, true);
                m.last = v.clone();
                m.log.push(v.clone());
                if !self.world.ended {
                    self.keep(i, v);
                }
                V::Unit
            }
            Leaf::Sent(m) => {
                let m = &self.world.motors[m];
                if m.any {
                    m.last.clone()
                } else {
                    args.swap_remove(0)
                }
            }
            Leaf::Rest(m) => {
                let now = self.now;
                if let (true, Some(t)) = (self.world.motors[m].was, &mut self.world.trial) {
                    t.last_off = now;
                }
                self.world.motors[m].on = false;
                V::Unit
            }
            Leaf::Log(m) => V::L(super::held(self.world.motors[m].log.clone())),
            Leaf::Missed(m) => {
                if let (true, V::I(k)) = (self.testing, &args[0]) {
                    if let Some(rule) = self.world.motors[m].missed.get_mut(*k as usize) {
                        *rule = true;
                    }
                }
                V::Unit
            }
            Leaf::Sensor(s) => self.sensor(s, args)?,
            Leaf::Past(m) => {
                let V::F(ago) = args[1] else { unreachable!() };
                if !self.world.motors[m].keeps {
                    let m = &self.world.motors[m];
                    return Ok(super::some(if m.any { m.last.clone() } else { args.swap_remove(0) }));
                }
                let then = self.clock() - ago;
                let past = &self.world.motors[m].past;
                match past.iter().rev().find(|p| p.0 <= then) {
                    Some(p) => super::some(p.1.clone()),
                    // before anything was sent it had its `off` value, and what is lost is not known
                    None if self.world.motors[m].lost => NONE,
                    None => super::some(args.swap_remove(0)),
                }
            }
            Leaf::Age(s) => match self.world.sensors[s].last.first().map(|l| l.from) {
                // the clock is looked at only when there is a reading, as the built program does
                Some(from) => super::some(V::F(self.clock() - from)),
                None => NONE,
            },
            Leaf::Given(s) => {
                self.begin();
                let late = match args.pop() {
                    Some(V::F(late)) if late > 0.0 => late,
                    _ => 0.0,
                };
                let after = match args.pop() {
                    Some(V::F(after)) if after > 0.0 => after,
                    _ => 0.0,
                };
                let v = args.pop().unwrap();
                let name = self.world.sensors[s].name.clone();
                if self.world.sensors[s].rows.len() == GIVEN {
                    return Err(self.panic_at(&name, format!("a test can give one sensor {GIVEN} readings at most").as_bytes()));
                }
                let from = self.now + after;
                let s = &mut self.world.sensors[s];
                if s.bare {
                    s.moving = None;
                }
                s.rows.push(Reading { keys: args.iter().map(as_key).collect(), from, late, v });
                V::Unit
            }
            Leaf::Changing(s) => {
                self.begin();
                if !self.world.moves {
                    return Ok(V::Unit); // no test gives a rate
                }
                self.move_world()?;
                let V::I(rate) = args[1] else { unreachable!() };
                let start = match (self.world.sensors[s].maybe, args.swap_remove(0)) {
                    (true, V::E(0, Some(v))) => v[0].clone(),
                    (true, _) => {
                        let name = self.world.sensors[s].name.clone();
                        return Err(self.panic_at(&name, b"a reading that changes needs one to start from, and this is `none`"));
                    }
                    (false, v) => v,
                };
                self.world.sensors[s].moving = Some((rate, start));
                V::Unit
            }
            Leaf::Outside => unreachable!("`{}` is C code", self.fns[i].name),
        })
    }

    /// What a sensor reads in a test: the newest reading that has begun, of
    /// the ones given for these values. `None` is no reading.
    /// A motor that `sent(name, 200ms)` asks keeps each change with its time.
    fn keep(&mut self, m: usize, v: V) {
        let same = |a: &V, b: &V| match (a, b) {
            (V::I(a), V::I(b)) => a == b,
            (V::F(a), V::F(b)) => a == b,
            _ => false,
        };
        if !self.world.motors[m].keeps || self.world.motors[m].past.last().is_some_and(|p| same(&p.1, &v)) {
            return;
        }
        let at = self.clock();
        let m = &mut self.world.motors[m];
        if m.past.len() == crate::gen::PAST {
            m.past.remove(0);
            m.lost = true;
        }
        m.past.push((at, v));
    }

    fn reading(&mut self, s: usize, keys: &[f64]) -> R<Option<V>> {
        match self.wrong(s, keys)? {
            Some(v) => Ok(v),
            None => self.real_reading(s, keys),
        }
    }

    pub(super) fn real_reading(&mut self, s: usize, keys: &[f64]) -> R<Option<V>> {
        if self.world.moves && self.world.sensors[s].moving.is_some() {
            self.move_world()?;
            self.world.late = 0.0;
            return Ok(self.world.sensors[s].moving.as_ref().map(|m| m.1.clone()));
        }
        let now = self.now;
        let sensor = &self.world.sensors[s];
        let mut at: Option<&Reading> = None;
        for r in &sensor.rows {
            if r.keys == keys && r.from <= now && at.is_none_or(|at| r.from >= at.from) {
                at = Some(r);
            }
        }
        let Some(at) = at else {
            let name = sensor.name.clone();
            let dots = if sensor.bare { "" } else { "..." };
            return Err(self.panic_at(&name, format!("this test gave it no reading. Write `given {name}({dots}) = ...` first").as_bytes()));
        };
        let late = at.late;
        let found = match (sensor.maybe, &at.v) {
            (true, V::E(0, Some(v))) => Some(v[0].clone()),
            (true, _) => None,
            (false, v) => Some(v.clone()),
        };
        self.world.late = late;
        Ok(found)
    }

    fn sensor(&mut self, s: usize, args: Vec<V>) -> R {
        let keys: Vec<f64> = args.iter().map(as_key).collect();
        let sensor = &self.world.sensors[s];
        let (keeps, maybe) = (sensor.keeps, sensor.maybe);
        if !keeps {
            let r = self.reading(s, &keys)?;
            return Ok(match (maybe, r) {
                (true, Some(v)) => super::some(v),
                (true, None) => NONE,
                (false, v) => v.unwrap(),
            });
        }
        // one with `fresh` goes on with its last reading while that is good
        let i = sensor.last.iter().position(|l| l.keys == keys);
        let mut i = i;
        if let Some(v) = self.reading(s, &keys)? {
            let v = super::some(v);
            let late = self.world.late;
            let n = self.world.sensors[s].last.len();
            if i.is_some() || n < KEPT {
                let from = self.clock() - late;
                let last = &mut self.world.sensors[s].last;
                match i {
                    // one that is older than the one that is kept is dropped
                    Some(i) if late > 0.0 && last[i].from > from => {}
                    Some(i) => (last[i].from, last[i].v) = (from, v.clone()),
                    None => {
                        last.push(Reading { keys, from, late: 0.0, v: v.clone() });
                        i = Some(last.len() - 1);
                    }
                }
            }
            if late == 0.0 {
                return Ok(v);
            }
            // it is as old as it came: the one that is kept counts, while it is good
            let limit = match self.world.sensors[s].fresh {
                Some(f) => match self.invoke(f, vec![])?.0 {
                    V::F(limit) => limit,
                    v => unreachable!("a time that is {v:?}"),
                },
                None => return Ok(v),
            };
            let Some(i) = i else { return Ok(if late <= limit { v } else { NONE }) };
            let age = self.clock() - self.world.sensors[s].last[i].from;
            return Ok(if age >= 0.0 && age <= limit { self.world.sensors[s].last[i].v.clone() } else { NONE });
        }
        let Some(i) = i else { return Ok(NONE) };
        let limit = match self.world.sensors[s].fresh {
            Some(f) => match self.invoke(f, vec![])?.0 {
                V::F(limit) => limit,
                v => unreachable!("a time that is {v:?}"),
            },
            None => return Ok(NONE),
        };
        let age = self.clock() - self.world.sensors[s].last[i].from;
        if age >= 0.0 && age <= limit {
            let sensor = &mut self.world.sensors[s];
            sensor.held = true;
            return Ok(sensor.last[i].v.clone());
        }
        Ok(NONE)
    }

    /// Moves every reading that has a rate on to the time of the test, in
    /// steps of a millisecond at most. All of them take a step from the same moment.
    fn move_world(&mut self) -> R<()> {
        if !self.world.moves || self.world.moving {
            return Ok(());
        }
        self.world.moving = true;
        // up to the time it is now: a rate that waits can't keep this going
        let until = self.now;
        let behind = until - self.world.moved_to;
        let most = if behind > 20.0 { behind / 20000.0 } else { 0.001 };
        while self.world.moved_to < until {
            let mut dt = until - self.world.moved_to;
            if dt > most {
                dt = most;
            }
            let mut next = vec![];
            for s in 0..self.world.sensors.len() {
                let sensor = &self.world.sensors[s];
                if !sensor.bare || sensor.rates.is_empty() {
                    continue;
                }
                let Some((rate, v)) = sensor.moving.clone() else { continue };
                if let Some((_, f)) = sensor.rates.iter().find(|r| r.0 == rate) {
                    next.push((s, self.invoke(*f, vec![v, V::F(dt)])?.0));
                }
            }
            for (s, v) in next {
                if let Some(m) = &mut self.world.sensors[s].moving {
                    m.1 = v;
                }
            }
            self.world.moved_to += dt;
        }
        self.world.moving = false;
        Ok(())
    }

    /// `dy_check`: every motor that is on is held against its rules again.
    pub fn check(&mut self) -> R<()> {
        if self.world.checking || self.world.ended {
            return Ok(());
        }
        self.world.checking = true;
        for m in 0..self.world.motors.len() {
            let motor = &self.world.motors[m];
            if motor.on {
                let (watch, last) = (motor.watch, motor.last.clone());
                self.invoke(watch, vec![last])?;
            }
        }
        self.world.checking = false;
        self.due = false;
        Ok(())
    }

    /// `dy_shut_down`: every motor that was used gets its `off` value, however
    /// the program ends. If one of them panics on the way, the panic runs this
    /// again and it goes on with the next one.
    pub fn shut_down(&mut self, crash: bool) -> R<()> {
        if self.world.finished {
            return Ok(());
        }
        self.world.ended = true;
        for late in [false, true] {
            for m in 0..self.world.motors.len() {
                let motor = &mut self.world.motors[m];
                if motor.used && !motor.done && (late || !motor.busy) && (crash || !motor.crash_only) {
                    (motor.busy, motor.done) = (true, true);
                    let off = motor.off;
                    self.due = false;
                    self.invoke(off, vec![])?;
                    self.world.motors[m].busy = false;
                }
            }
        }
        self.world.finished = true;
        Ok(())
    }

    /// `dy_run_tests`
    pub fn all_tests(&mut self) -> i32 {
        let tests: Vec<usize> = (0..self.fns.len()).filter(|i| self.fns[*i].test).collect();
        let mut failed = 0;
        for i in &tests {
            self.now = 0.0;
            self.world.reset();
            self.settings = super::settings(self.ck);
            self.io_reset();
            self.due = false;
            let passed = match self.invoke(*i, vec![]) {
                Ok(_) => self.shut_down(false).is_ok(),
                Err(_) => false,
            };
            if !passed {
                self.notes();
                failed += 1;
            }
            let _ = writeln!(self.out, "{}  {}", if passed { "ok  " } else { "FAIL" }, self.fns[*i].name);
            self.flush();
        }
        let _ = writeln!(self.out, "\n{} passed, {failed} failed", tests.len() - failed);
        self.rules();
        self.flush();
        (failed != 0) as i32
    }

    /// The usual reason for a test that fails right after `given ... = none`.
    fn notes(&mut self) {
        for s in 0..self.world.sensors.len() {
            let sensor = &self.world.sensors[s];
            let (true, true, Some(fresh)) = (sensor.keeps, sensor.held, sensor.fresh) else { continue };
            let Ok((V::F(good), _)) = self.invoke(fresh, vec![]) else { continue };
            let (unit, n) = if good < 1.0 { ("ms", good * 1000.0) } else { ("s", good) };
            let n = general(n);
            eprintln!("  {}: it was given `none` and still gave its last reading, which is good for {n} {unit}. `sleep({n}{unit})` after the `given` lets it get old", self.world.sensors[s].name);
        }
    }

    /// The rules that no test has seen stop their motor.
    fn rules(&mut self) {
        let mut any = false;
        for m in &self.world.motors {
            // a rule of a group is one rule: it was tried when it stopped one of them
            let group = self.ck.families.iter().find(|x| x.members.iter().any(|n| n.0 == m.name));
            if group.is_some_and(|x| x.members[0].0 != m.name) {
                continue;
            }
            for k in 0.. {
                let Some(f) = self.ck.funcs.get(&format!("{}'when{k}", m.name)) else { break };
                let Some(Stmt::Expr(e)) = f.body.stmts.last() else { continue };
                let tried = match group {
                    Some(x) => self.world.motors.iter().any(|o| x.members.iter().any(|n| n.0 == o.name) && o.missed.get(k) == Some(&true)),
                    None => m.missed.get(k) == Some(&true),
                };
                if matches!(e.kind, EK::Bool(true)) || tried {
                    continue; // `when true` never stops anything
                }
                let (path, text) = &self.src.files[e.span.file as usize];
                let rule = text[e.span.lo as usize..e.span.hi as usize].split_whitespace().collect::<Vec<_>>().join(" ");
                let file = std::path::Path::new(path).file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
                if !any {
                    let _ = writeln!(self.out, "\nno test made these rules stop their motor:");
                }
                any = true;
                let _ = writeln!(self.out, "  {file}:{}  when {rule}", self.src.line_col(e.span).0);
            }
        }
    }

    /// A program with a `main`, from its start to its exit code.
    pub fn whole(&mut self) -> i32 {
        let Some(i) = self.fns.iter().position(|f| f.name == "main" && !f.test) else { return 0 };
        let code = match self.invoke(i, vec![]) {
            Err(Flow::Stop) => 101,
            Ok((V::E(1, e), _)) if self.fns[i].ret.as_result().is_some() => {
                let mut line = b"error: ".to_vec();
                if let (Some((_, t)), Some(e)) = (self.fns[i].ret.as_result(), e) {
                    if self.show(&mut line, &t.clone(), &e[0], false).is_err() {
                        return 101;
                    }
                }
                line.push(b'\n');
                let _ = self.shut_down(true);
                self.flush();
                let _ = std::io::stderr().write_all(&line);
                1
            }
            _ => {
                let _ = self.shut_down(false);
                0
            }
        };
        self.flush();
        code
    }
}
