mod hw23;
use hw23::*;

// Drill a hole into a block of metal.

const TICK: f64 = 0.01;
const SPINDLE_RPM: f64 = 2900.0;
const SPINDLE_MIN_RPM: f64 = 2800.0;
const SPINDLE_MAX_RPM: f64 = 3000.0;
/// Drill at most this far between two retracts (the rule says 10 mm).
const PECK_MM: f64 = 8.0;
const FEED_MAX_MM_S: f64 = 4.0;
const RETRACT_MM_S: f64 = 15.0;
const COOLANT_MIN_ML_S: f64 = 5.0;
const COOLANT_GRACE_S: f64 = 0.2;
const CURRENT_MAX_MA: f64 = 8000.0;
const CURRENT_GRACE_S: f64 = 0.25;
/// Out of the metal when the tip is this close to the surface.
const OUT_MM: f64 = 0.5;
const MAX_RUN_S: f64 = 60.0;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// Drilling down to the end of the current cycle.
    Drill,
    /// Pulling all the way out to clear the chips, then back in.
    Peck,
    /// Pulling out to finish: hole done, stuck or out of time.
    Out,
}

fn main() {
    let start = now();
    let target = hole_depth() * 10.0; // mm

    set_coolant(true);
    set_spindle(SPINDLE_RPM);
    set_feed(0.0);

    let mut mode = Mode::Drill;
    let mut cycle_target = PECK_MM.min(target);
    let mut deepest = 0.0_f64;
    let mut low_flow_since: Option<f64> = None;
    let mut hot_since: Option<f64> = None;

    loop {
        let t = now();
        let depth = drill_depth();
        let rpm = spindle_speed();
        let amps = drill_current();
        let flow = coolant_flow();

        if mode == Mode::Out && depth <= OUT_MM {
            break;
        }

        if flow < COOLANT_MIN_ML_S {
            low_flow_since.get_or_insert(t);
        } else {
            low_flow_since = None;
        }
        let coolant_ok = low_flow_since.map_or(true, |s| t - s <= COOLANT_GRACE_S);

        if amps > CURRENT_MAX_MA {
            hot_since.get_or_insert(t);
        } else {
            hot_since = None;
        }
        let stuck = hot_since.map_or(false, |s| t - s > CURRENT_GRACE_S);

        if stuck || t - start >= MAX_RUN_S {
            mode = Mode::Out;
        }
        deepest = deepest.max(depth);

        let feed = match mode {
            Mode::Drill => {
                let left = cycle_target - depth;
                if left <= 0.05 {
                    // This cycle is drilled.
                    mode = if cycle_target >= target - 0.05 {
                        Mode::Out
                    } else {
                        Mode::Peck
                    };
                    -RETRACT_MM_S
                } else {
                    let in_band = rpm >= SPINDLE_MIN_RPM && rpm <= SPINDLE_MAX_RPM;
                    if in_band && coolant_ok {
                        (left * 8.0).clamp(0.2, FEED_MAX_MM_S)
                    } else {
                        0.0
                    }
                }
            }
            Mode::Peck => {
                if depth <= OUT_MM {
                    mode = Mode::Drill;
                    cycle_target = (deepest + PECK_MM).min(target);
                    0.0
                } else {
                    -RETRACT_MM_S
                }
            }
            Mode::Out => -RETRACT_MM_S,
        };

        set_feed(feed);
        sleep(TICK);
    }

    set_feed(0.0);
    set_spindle(0.0);
    set_coolant(false);
}
