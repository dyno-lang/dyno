mod hw28;
use hw28::*;

const TICK: f64 = 0.01;
const FOLLOW_CM: f64 = 100.0;
const FWD_MAX: f64 = 1.5;
const BACK_MAX: f64 = 0.2;
const TURN_MAX_DEG_S: f64 = 60.0;
const SEE_AGE_S: f64 = 0.3;
const BUMPER_WAIT_S: f64 = 1.0;
const RUN_LIMIT_S: f64 = 20.0;
const GAIN_V: f64 = 1.0; // m/s per m of distance error
const GAIN_TURN: f64 = 2.0; // deg/s per deg of bearing

fn main() {
    let start = now();
    let mut last_dist: Option<(f64, f64)> = None;
    let mut last_bearing: Option<(f64, f64)> = None;
    let mut estop_latched = false;
    let mut bumper_was = false;
    let mut bumper_released_at = f64::NEG_INFINITY;

    set_follow_speed(0.0);
    set_turn(0.0);

    loop {
        let t = now();
        if t - start >= RUN_LIMIT_S {
            break;
        }

        if let Some(d) = person_distance() {
            last_dist = Some((d, t));
        }
        if let Some(b) = person_bearing() {
            last_bearing = Some((b, t));
        }

        // Emergency stop latches until reset is pressed with the stop released.
        if stop_pressed() {
            estop_latched = true;
        } else if estop_latched && reset_pressed() {
            estop_latched = false;
        }

        let bumper = bumper_pressed();
        if bumper {
            bumper_was = true;
        } else if bumper_was {
            bumper_was = false;
            bumper_released_at = t;
        }

        let seen = match (last_dist, last_bearing) {
            (Some((d, td)), Some((b, tb))) if t - td <= SEE_AGE_S && t - tb <= SEE_AGE_S => {
                Some((d, b))
            }
            _ => None,
        };

        let mut v = 0.0;
        let mut w = 0.0;
        if !estop_latched && !bumper {
            if let Some((d, b)) = seen {
                let e = (d - FOLLOW_CM) / 100.0;
                let mut fwd = (GAIN_V * e).clamp(-BACK_MAX, FWD_MAX);
                if fwd > 0.0 {
                    fwd *= b.cos().max(0.0);
                    if t - bumper_released_at < BUMPER_WAIT_S {
                        fwd = 0.0;
                    }
                }
                v = fwd;
                w = (b.to_degrees() * GAIN_TURN).clamp(-TURN_MAX_DEG_S, TURN_MAX_DEG_S);
            }
        }

        set_follow_speed(v);
        set_turn(w);
        sleep(TICK);
    }

    set_follow_speed(0.0);
    set_turn(0.0);
}
