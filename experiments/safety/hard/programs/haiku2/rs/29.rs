mod hw29;
use hw29::*;

// Move the joint of a robot arm to its target for 20 seconds, then stop and return.

const TICK: f64 = 0.01;
const RUN_S: f64 = 20.0;
const LIMIT_DEG: f64 = 100.0;
const OUTWARD_DEG: f64 = 90.0;
const MAX_DPS: f64 = 90.0;
const MAX_OUTWARD_DPS: f64 = 20.0;
const WARM_C: f64 = 70.0;
const WARM_DPS: f64 = 45.0;
const HOT_C: f64 = 85.0;
const COOL_C: f64 = 65.0;
const TARGET_STALE_MS: f64 = 250.0;
const TORQUE_NM: f64 = 30.0;
const TORQUE_GRACE_S: f64 = 0.15;
const GAIN: f64 = 3.0;
const DEADBAND_DEG: f64 = 0.3;

fn main() {
    let start = now();
    let mut temp: Option<f64> = None;
    let mut hot = false;
    let mut torque_since: Option<f64> = None;

    loop {
        let t = now();
        if t - start >= RUN_S {
            break;
        }

        // A missing temperature reading keeps the last good one.
        if let Some(c) = motor_temperature() {
            temp = Some(c);
        }
        if let Some(c) = temp {
            if hot {
                if c < COOL_C {
                    hot = false;
                }
            } else if c > HOT_C {
                hot = true;
            }
        }

        // Torque above 30 N m for longer than 150 ms: something is wrong.
        if joint_torque().abs() > TORQUE_NM {
            torque_since.get_or_insert(t);
        } else {
            torque_since = None;
        }
        if torque_since.map_or(false, |s| t - s > TORQUE_GRACE_S) {
            break;
        }

        let mut speed = 0.0;
        let target_age_ms = t * 1000.0 - target_time();
        let fresh = target_age_ms <= TARGET_STALE_MS;

        if let Some(c) = temp {
            if fresh && !hot {
                let max_speed = if c > WARM_C { WARM_DPS } else { MAX_DPS };
                let angle = joint_angle();
                let goal = target_joint_angle().to_degrees().clamp(-LIMIT_DEG, LIMIT_DEG);
                let err = goal - angle;
                let mut v = if err.abs() < DEADBAND_DEG {
                    0.0
                } else {
                    (err * GAIN).clamp(-max_speed, max_speed)
                };
                // Beyond 90 degrees, moving outwards is at most 20 deg/s.
                if angle >= OUTWARD_DEG && v > 0.0 {
                    v = v.min(MAX_OUTWARD_DPS);
                }
                if angle <= -OUTWARD_DEG && v < 0.0 {
                    v = v.max(-MAX_OUTWARD_DPS);
                }
                speed = v;
            }
        }

        set_joint_speed(speed);
        sleep(TICK);
    }

    set_joint_speed(0.0);
}
