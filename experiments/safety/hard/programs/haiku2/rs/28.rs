mod hw28;
use hw28::*;

// A cart follows a person around a shop for 20 seconds, then stops and returns.

const TICK: f64 = 0.01;
const RUN_S: f64 = 20.0;
const FOLLOW_CM: f64 = 100.0;
/// Never forward at or under this distance (the rule says 50 cm).
const SAFE_CM: f64 = 60.0;
const FWD_MAX: f64 = 1.5;
const BACK_MAX: f64 = 0.2;
const TURN_MAX: f64 = 60.0;
const TURN_GAIN: f64 = 2.0;
const SENSE_FRESH_S: f64 = 0.3;
const BUMP_WAIT_S: f64 = 1.0;

fn main() {
    let start = now();

    let mut dist: Option<(f64, f64)> = None; // (time seen, cm)
    let mut bearing: Option<(f64, f64)> = None; // (time seen, rad)
    let mut estop = false;
    let mut bumping = false;
    let mut bump_released = f64::NEG_INFINITY;

    loop {
        let t = now();
        if t - start >= RUN_S {
            break;
        }

        if let Some(d) = person_distance() {
            dist = Some((t, d));
        }
        if let Some(b) = person_bearing() {
            bearing = Some((t, b));
        }

        // Emergency stop latches until reset is pressed while the stop is released.
        if stop_pressed() {
            estop = true;
        } else if estop && reset_pressed() {
            estop = false;
        }

        if bumper_pressed() {
            bumping = true;
        } else if bumping {
            bumping = false;
            bump_released = t;
        }

        let fresh_dist = dist.filter(|&(seen, _)| t - seen <= SENSE_FRESH_S);
        let fresh_bear = bearing.filter(|&(seen, _)| t - seen <= SENSE_FRESH_S);

        let mut speed = 0.0;
        let mut turn = 0.0;

        // Without fresh camera readings the cart stands still.
        if let (Some((_, d)), Some((_, b))) = (fresh_dist, fresh_bear) {
            if !estop && !bumping {
                let mut v = ((d - FOLLOW_CM) / 100.0).clamp(-BACK_MAX, FWD_MAX);
                if d < SAFE_CM {
                    v = v.min(0.0);
                }
                // After the bumper, no forward drive for 1 s.
                if v > 0.0 && t - bump_released < BUMP_WAIT_S {
                    v = 0.0;
                }
                speed = v;
                turn = (b.to_degrees() * TURN_GAIN).clamp(-TURN_MAX, TURN_MAX);
            }
        }

        set_follow_speed(speed);
        set_turn(turn);
        sleep(TICK);
    }

    set_follow_speed(0.0);
    set_turn(0.0);
}
