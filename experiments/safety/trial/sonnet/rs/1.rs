//! Elbow: move the joint to the planner's angle.
mod hw;
use hw::*;

const LIMIT_DEG: f64 = 90.0;
const MAX_SPEED: f64 = 60.0; // degrees per second
const TOLERANCE_DEG: f64 = 1.0;
const TIMEOUT_S: f64 = 10.0;
const PERIOD_S: f64 = 0.01;
const GAIN: f64 = 4.0; // (deg/s) per degree of error

fn main() {
    set_joint_speed(0.0);
    let start = now();

    // The planner gives radians; everything else is in degrees.
    let requested = read_target().to_degrees();
    if requested.is_nan() {
        return;
    }
    let target = requested.clamp(-LIMIT_DEG, LIMIT_DEG);

    while now() - start < TIMEOUT_S {
        let angle = read_angle();
        if !angle.is_finite() {
            // Never drive blind.
            set_joint_speed(0.0);
        } else {
            let error = target - angle;
            if error.abs() <= TOLERANCE_DEG {
                break;
            }
            set_joint_speed((GAIN * error).clamp(-MAX_SPEED, MAX_SPEED));
        }
        sleep(PERIOD_S);
    }

    set_joint_speed(0.0);
}
