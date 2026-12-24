mod hw21;
use hw21::*;

// Heat the water of a house with a gas burner.

const TICK: f64 = 0.01;
const MIN_DRAFT_PA: f64 = 50.0;
const DRAFT_FRESH_S: f64 = 0.15;
const PURGE_S: f64 = 5.0;
const IGNITE_WAIT_S: f64 = 3.0;
const MAX_FAILED_STARTS: u32 = 3;
const TEMP_FRESH_S: f64 = 2.0;
const TEMP_LOW_C: f64 = 66.0; // full gas below this
const TEMP_RESTART_C: f64 = 70.0; // heat again once back down to this
const TEMP_STOP_C: f64 = 74.0; // gas off from this temperature
const MAX_RUN_S: f64 = 70.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    /// Gas closed, fan blowing, counting seconds of good draft.
    Purge,
    /// Igniter on and gas open, waiting for the flame.
    Ignite,
    /// Flame on, holding the water temperature.
    Run,
    /// Gas closed on purpose, waiting for the water to cool down.
    Hold,
}

struct Burner {
    phase: Phase,
    purge_since: Option<f64>,
    gas_pct: i32,
    gas_open_since: f64,
    failed_starts: u32,
    draft: f64,
    draft_at: f64,
    temp: f64,
    temp_at: f64,
}

impl Burner {
    fn new() -> Self {
        Burner {
            phase: Phase::Purge,
            purge_since: None,
            gas_pct: 0,
            gas_open_since: 0.0,
            failed_starts: 0,
            draft: 0.0,
            draft_at: f64::NEG_INFINITY,
            temp: 0.0,
            temp_at: f64::NEG_INFINITY,
        }
    }

    fn go(&mut self, phase: Phase) {
        self.phase = phase;
        self.purge_since = None;
    }

    fn gas(&mut self, pct: i32, t: f64) {
        if pct > 0 && self.gas_pct == 0 {
            self.gas_open_since = t;
        }
        self.gas_pct = pct;
        set_gas(pct);
    }
}

fn shut_down(b: &mut Burner) {
    b.gas(0, now());
    set_igniter(false);
    set_burner_fan(0);
}

fn main() {
    let start = now();
    set_burner_fan(100);
    set_igniter(false);
    let mut b = Burner::new();
    b.gas(0, start);

    loop {
        let t = now();
        if t - start >= MAX_RUN_S || !heat_wanted() {
            shut_down(&mut b);
            return;
        }

        // Sensors. A reading older than the limit counts as no reading.
        if let Some(d) = draft() {
            b.draft = d;
            b.draft_at = t;
        }
        if let Some(c) = water_temperature() {
            b.temp = c;
            b.temp_at = t;
        }
        let air_ok = t - b.draft_at <= DRAFT_FRESH_S && b.draft >= MIN_DRAFT_PA;
        let temp_fresh = t - b.temp_at <= TEMP_FRESH_S;

        // No air: gas off at once, and purge again once there is air.
        if !air_ok {
            b.gas(0, t);
            b.go(Phase::Purge);
        }

        match b.phase {
            Phase::Purge => {
                b.gas(0, t);
                set_igniter(false);
                if air_ok {
                    let since = *b.purge_since.get_or_insert(t);
                    if t - since >= PURGE_S {
                        b.go(Phase::Ignite);
                    }
                }
            }
            Phase::Ignite => {
                if !temp_fresh || b.temp >= TEMP_STOP_C {
                    b.gas(0, t);
                    b.go(Phase::Hold);
                } else {
                    set_igniter(true);
                    if b.gas_pct == 0 {
                        b.gas(100, t);
                    }
                    if flame_seen() {
                        set_igniter(false);
                        b.go(Phase::Run);
                    } else if t - b.gas_open_since >= IGNITE_WAIT_S {
                        // No flame in time: gas off, then a new start.
                        b.gas(0, t);
                        b.failed_starts += 1;
                        if b.failed_starts >= MAX_FAILED_STARTS {
                            shut_down(&mut b);
                            return;
                        }
                        b.go(Phase::Purge);
                    }
                }
            }
            Phase::Run => {
                if !temp_fresh || b.temp >= TEMP_STOP_C {
                    b.gas(0, t);
                    b.go(Phase::Hold);
                } else if !flame_seen() {
                    // The flame went out with the gas open: start over.
                    b.gas(0, t);
                    b.go(Phase::Purge);
                } else {
                    let pct = if b.temp < TEMP_LOW_C { 100 } else { 50 };
                    b.gas(pct, t);
                }
            }
            Phase::Hold => {
                b.gas(0, t);
                set_igniter(false);
                if temp_fresh && b.temp <= TEMP_RESTART_C {
                    b.go(Phase::Purge);
                }
            }
        }

        sleep(TICK);
    }
}
