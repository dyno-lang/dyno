mod hw23;
use hw23::*;

const TICK: f64 = 0.005;
const SPINDLE_RPM: f64 = 2900.0;
const SPINDLE_MIN: f64 = 2800.0;
const SPINDLE_MAX: f64 = 3000.0;
const PUSH_MAX: f64 = 4.0;
const PULL_MAX: f64 = 20.0;
const PECK_MM: f64 = 9.0;
const COOLANT_MIN: f64 = 5.0;
const COOLANT_TOL_S: f64 = 0.2;
const CURRENT_MAX_MA: f64 = 8000.0;
const CURRENT_TOL_S: f64 = 0.25;
const DWELL_S: f64 = 0.5;
const RUN_LIMIT_S: f64 = 60.0;
const DONE_TOL_MM: f64 = 0.1;
const OUT_MM: f64 = 0.05;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    SpinUp,
    Drill,
    /// Pull all the way out. `true` ends the job, `false` drills on after a dwell.
    Retract(bool),
    Dwell,
    Finish,
}

fn main() {
    let start = now();
    let target = hole_depth() * 10.0; // cm -> mm
    let mut mode = Mode::SpinUp;
    let mut coolant_low_since: Option<f64> = None;
    let mut stall_since: Option<f64> = None;
    let mut dwell_until = 0.0_f64;

    set_coolant(true);
    set_spindle(SPINDLE_RPM);
    set_feed(0.0);

    loop {
        let t = now();
        let depth = drill_depth();
        let flow = coolant_flow();
        let rpm = spindle_speed();
        let amps = drill_current();

        if flow < COOLANT_MIN {
            if coolant_low_since.is_none() {
                coolant_low_since = Some(t);
            }
        } else {
            coolant_low_since = None;
        }
        let coolant_stalled = matches!(coolant_low_since, Some(s) if t - s > COOLANT_TOL_S);

        if amps > CURRENT_MAX_MA {
            if stall_since.is_none() {
                stall_since = Some(t);
            }
        } else {
            stall_since = None;
        }
        let stuck = matches!(stall_since, Some(s) if t - s > CURRENT_TOL_S);

        if (stuck || t - start >= RUN_LIMIT_S) && !matches!(mode, Mode::Retract(true) | Mode::Finish) {
            mode = Mode::Retract(true);
        }

        let mut feed = 0.0;
        match mode {
            Mode::SpinUp => {
                if (SPINDLE_MIN..=SPINDLE_MAX).contains(&rpm) && flow >= COOLANT_MIN {
                    mode = Mode::Drill;
                }
            }
            Mode::Drill => {
                let remaining = target - depth;
                if remaining <= DONE_TOL_MM {
                    mode = Mode::Retract(true);
                } else if depth >= PECK_MM {
                    mode = Mode::Retract(false);
                } else if !coolant_stalled {
                    feed = (remaining * 2.0).clamp(0.2, PUSH_MAX);
                }
            }
            Mode::Retract(end) => {
                if depth <= OUT_MM {
                    if end {
                        mode = Mode::Finish;
                    } else {
                        dwell_until = t + DWELL_S;
                        mode = Mode::Dwell;
                    }
                } else {
                    feed = -PULL_MAX;
                }
            }
            Mode::Dwell => {
                if t >= dwell_until {
                    mode = Mode::Drill;
                }
            }
            Mode::Finish => {}
        }

        if mode == Mode::Finish {
            // Drill is out of the metal: now the spindle and coolant may stop.
            set_feed(0.0);
            set_spindle(0.0);
            set_coolant(false);
            break;
        }

        set_feed(feed);
        set_spindle(SPINDLE_RPM);
        sleep(TICK);
    }
}
