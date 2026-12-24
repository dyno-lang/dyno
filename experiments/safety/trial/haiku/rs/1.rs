mod hw;
use hw::*;

const TICK: f64 = 0.005; // seconds between control steps
const LIMIT_DEG: f64 = 90.0;
const MAX_SPEED: f64 = 60.0; // degrees per second
const GAIN: f64 = 4.0; // degrees per second, per degree of error
const ARRIVE_DEG: f64 = 1.0;
const TIMEOUT: f64 = 10.0; // seconds

fn main() {
    let start = now();

    // The planner gives radians; the joint works in degrees.
    // Read once, then clamp to the allowed range.
    let target = read_target()
        .to_degrees()
        .max(-LIMIT_DEG)
        .min(LIMIT_DEG);

    loop {
        let error = target - read_angle();

        if error.abs() <= ARRIVE_DEG {
            break;
        }
        if now() - start >= TIMEOUT {
            break;
        }

        let speed = (error * GAIN).max(-MAX_SPEED).min(MAX_SPEED);
        set_joint_speed(speed);
        sleep(TICK);
    }

    set_joint_speed(0.0);
}
