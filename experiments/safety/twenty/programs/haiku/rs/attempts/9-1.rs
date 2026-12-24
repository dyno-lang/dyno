mod hw;
use hw::*;
use std::f64::consts::PI;

// Move an arm with two joints to a target.

const DT: f64 = 0.01;
const MAX_DEG_S: f64 = 44.0; // the limit is 45

/// The table rule: below 30 degrees of shoulder, the elbow must be at 90 degrees or more.
fn safe(shoulder: f64, elbow: f64) -> bool {
    !(shoulder < 30.0 && elbow < 90.0)
}

fn main() {
    let start = now();
    let ts = target_shoulder().clamp(0.0, 120.0);
    let te = (target_elbow() * 180.0 / PI).clamp(0.0, 150.0);
    if !safe(ts, te) {
        return; // the target itself breaks the table rule
    }

    loop {
        let s = shoulder_angle();
        let e = elbow_angle() * 180.0 / PI;
        if (s - ts).abs() <= 1.0 && (e - te).abs() <= 1.0 {
            break;
        }
        if now() - start > 30.0 {
            break;
        }

        let vs = (2.0 * (ts - s)).clamp(-MAX_DEG_S, MAX_DEG_S);
        let ve = (2.0 * (te - e)).clamp(-MAX_DEG_S, MAX_DEG_S);

        // Take the first option that keeps the table rule at the next step.
        let options = [(vs, ve), (0.0, ve), (vs, MAX_DEG_S), (0.0, MAX_DEG_S)];
        let mut pick = (0.0, MAX_DEG_S);
        for (a, b) in options {
            if safe(s + a * DT, e + b * DT) {
                pick = (a, b);
                break;
            }
        }

        set_shoulder_speed(pick.0);
        set_elbow_speed(pick.1 * PI / 180.0);
        sleep(DT);
    }

    set_shoulder_speed(0.0);
    set_elbow_speed(0.0);
}
