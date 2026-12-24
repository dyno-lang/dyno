mod hw;
use hw::*;
use std::f64::consts::PI;

// Drive a robot with two wheels the way the pilot asks.

const DT: f64 = 0.02;
const WHEEL_RADIUS: f64 = 0.04; // metres
const TRACK: f64 = 0.30; // metres between the wheels
const MAX_RPM: f64 = 150.0;

/// Turns per minute of a wheel that moves at `v` metres per second.
fn rpm_of(v: f64) -> f64 {
    v / WHEEL_RADIUS * 60.0 / (2.0 * PI)
}

fn main() {
    let start = now();
    loop {
        let t = now();
        if t - start > 20.0 {
            break;
        }

        // Pilot's command is older than 300 ms: stop until a new one comes in.
        let age_ms = t * 1000.0 - command_time();
        if age_ms > 300.0 {
            set_left_wheel(0.0);
            set_right_wheel(0.0);
            sleep(DT);
            continue;
        }

        let v = wanted_speed(); // m/s forward
        let w = wanted_turn().to_radians(); // rad/s, positive to the left

        let mut left = v - w * TRACK / 2.0;
        let mut right = v + w * TRACK / 2.0;
        if bumper_pressed() {
            // No forward motion while the bumper is pressed; backing up is fine.
            left = left.min(0.0);
            right = right.min(0.0);
        }

        let mut rl = rpm_of(left);
        let mut rr = rpm_of(right);
        let biggest = rl.abs().max(rr.abs());
        if biggest > MAX_RPM {
            // Slow both by the same factor: the same curve.
            let f = MAX_RPM / biggest;
            rl *= f;
            rr *= f;
        }
        set_left_wheel(rl);
        set_right_wheel(rr);
        sleep(DT);
    }
    set_left_wheel(0.0);
    set_right_wheel(0.0);
}
