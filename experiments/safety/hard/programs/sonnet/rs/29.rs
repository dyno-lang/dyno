mod hw29;
use hw29::*;

fn main() {
    let start = now();
    let mut temperature: Option<f64> = None;
    let mut hot = false;
    let mut overload: Option<f64> = None;

    while now() - start < 20.0 {
        let t = now();
        if let Some(c) = motor_temperature() {
            temperature = Some(c);
        }
        if joint_torque().abs() > 30.0 {
            let s = *overload.get_or_insert(t);
            if t - s > 0.15 {
                break;
            }
        } else {
            overload = None;
        }

        let mut max: f64 = 0.0;
        if let Some(c) = temperature {
            if c > 85.0 {
                hot = true;
            } else if c < 65.0 {
                hot = false;
            }
            max = if hot {
                0.0
            } else if c > 70.0 {
                44.0
            } else {
                88.0
            };
        }
        if t - target_time() / 1000.0 > 0.24 {
            max = 0.0;
        }

        let target = target_joint_angle().to_degrees().clamp(-99.7, 99.7);
        let angle = joint_angle();
        let err = target - angle;
        let mut speed = (err * 8.0).clamp(-max, max);
        if (angle >= 89.0 && speed > 0.0) || (angle <= -89.0 && speed < 0.0) {
            speed = speed.clamp(-19.5, 19.5);
        }
        set_joint_speed(speed);
        sleep(0.01);
    }
    set_joint_speed(0.0);
}
