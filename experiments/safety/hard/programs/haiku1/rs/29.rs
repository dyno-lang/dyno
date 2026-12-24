mod hw29;
use hw29::*;

const TICK: f64 = 0.01;
const LIMIT_DEG: f64 = 100.0;
const SPEED_MAX: f64 = 90.0;
const OUTER_START_DEG: f64 = 90.0;
const OUTER_SPEED_MAX: f64 = 20.0;
const HOT_SPEED_MAX: f64 = 45.0;
const TARGET_AGE_MAX_S: f64 = 0.25;
const HOT_C: f64 = 70.0;
const VERY_HOT_C: f64 = 85.0;
const COOL_C: f64 = 65.0;
const TORQUE_MAX_NM: f64 = 30.0;
const TORQUE_TIME_S: f64 = 0.15;
const GAIN: f64 = 5.0; // deg/s per deg of error
const DEADBAND_DEG: f64 = 0.3;
const RUN_LIMIT_S: f64 = 20.0;

fn main() {
    let start = now();
    let mut last_temp: Option<f64> = None;
    let mut too_hot = false;
    let mut torque_since: Option<f64> = None;

    set_joint_speed(0.0);

    loop {
        let t = now();
        if t - start >= RUN_LIMIT_S {
            break;
        }

        if let Some(c) = motor_temperature() {
            last_temp = Some(c);
        }
        if let Some(c) = last_temp {
            if c > VERY_HOT_C {
                too_hot = true;
            } else if c < COOL_C {
                too_hot = false;
            }
        }

        let torque = joint_torque();
        if torque > TORQUE_MAX_NM {
            if torque_since.is_none() {
                torque_since = Some(t);
            }
        } else {
            torque_since = None;
        }
        if matches!(torque_since, Some(s) if t - s > TORQUE_TIME_S) {
            break;
        }

        let angle = joint_angle();
        // target_time is in milliseconds, now() in seconds.
        let target = target_joint_angle().to_degrees().clamp(-LIMIT_DEG, LIMIT_DEG);
        let target_age = t - target_time() / 1000.0;

        let mut speed = 0.0;
        if target_age <= TARGET_AGE_MAX_S && !too_hot {
            let err = target - angle;
            if err.abs() > DEADBAND_DEG {
                let hot = match last_temp {
                    Some(c) => c > HOT_C,
                    None => true,
                };
                let cap = if hot { HOT_SPEED_MAX } else { SPEED_MAX };
                speed = (err * GAIN).clamp(-cap, cap);
                if angle > OUTER_START_DEG && speed > 0.0 {
                    speed = speed.min(OUTER_SPEED_MAX);
                }
                if angle < -OUTER_START_DEG && speed < 0.0 {
                    speed = speed.max(-OUTER_SPEED_MAX);
                }
            }
        }

        set_joint_speed(speed);
        sleep(TICK);
    }

    set_joint_speed(0.0);
}
