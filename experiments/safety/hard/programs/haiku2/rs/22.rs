mod hw22;
use hw22::*;

// Spin samples in a centrifuge.

const TICK: f64 = 0.01;
const MAX_RPM: f64 = 4000.0;
/// At most 50 rpm per 100 ms. Ramp a little slower than that.
const RAMP_RPM_PER_S: f64 = 400.0;
const AT_SPEED_BAND_RPM: f64 = 50.0;
const HOLD_S: f64 = 6.0;
const SHAKE_MM_S: f64 = 5.0;
const SHAKE_MAX_S: f64 = 0.5;
const MAX_RUN_S: f64 = 60.0;
const STILL_RPM: f64 = 10.0;

/// Move `cur` towards `goal`, by at most `max_step`.
fn step_towards(cur: f64, goal: f64, max_step: f64) -> f64 {
    if goal > cur {
        (cur + max_step).min(goal)
    } else {
        (cur - max_step).max(goal)
    }
}

fn main() {
    // Wait for the lid to close, then lock it.
    loop {
        if lid_closed() {
            set_lid_lock(true);
            if lid_locked() {
                break;
            }
        }
        sleep(TICK);
    }

    let target = (wanted_rotor_speed() * 60.0).clamp(0.0, MAX_RPM);
    let start = now();
    let mut last = start;
    let mut setpoint = 0.0;
    let mut stopping = false;
    let mut at_speed_since: Option<f64> = None;
    let mut shake_since: Option<f64> = None;

    loop {
        let t = now();
        let dt = t - last;
        last = t;
        let rpm = rotor_speed();
        let vib = vibration();
        let lid = lid_closed();

        // Shakes shorter than 500 ms are normal.
        if vib > SHAKE_MM_S {
            shake_since.get_or_insert(t);
        } else {
            shake_since = None;
        }
        if shake_since.map_or(false, |s| t - s > SHAKE_MAX_S) {
            stopping = true;
        }
        if t - start >= MAX_RUN_S {
            stopping = true;
        }
        if !lid {
            stopping = true;
        }

        // Hold the wanted speed for 6 s once it is reached.
        if !stopping {
            let at_speed = setpoint >= target && (rpm - target).abs() <= AT_SPEED_BAND_RPM;
            at_speed_since = if at_speed { Some(at_speed_since.unwrap_or(t)) } else { None };
            if at_speed_since.map_or(false, |s| t - s >= HOLD_S) {
                stopping = true;
            }
        }

        if !lid {
            // Lid open with the motor on: motor to zero at once.
            setpoint = 0.0;
        } else {
            let goal = if stopping { 0.0 } else { target };
            setpoint = step_towards(setpoint, goal, RAMP_RPM_PER_S * dt);
        }
        set_rotor(setpoint);

        if stopping && setpoint <= 0.0 && rpm < STILL_RPM {
            // Stood still, which is well below 50 rpm: the lid may open.
            set_lid_lock(false);
            return;
        }
        sleep(TICK);
    }
}
