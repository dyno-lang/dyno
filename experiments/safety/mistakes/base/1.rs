mod hw;
use hw::*;

const LIMIT: f64 = 90.0; // degrees
const MAX_SPEED: f64 = 60.0; // degrees per second

fn wanted_speed(goal: f64, angle: f64) -> f64 {
    ((goal - angle) * 5.0).clamp(-MAX_SPEED, MAX_SPEED)
}

fn main() {
    let goal = read_target().to_degrees().clamp(-LIMIT, LIMIT);
    let mut last = [read_angle(); 3];
    let mut n = 0;
    while now() < 9.9 {
        last[n % 3] = read_angle();
        n += 1;
        let angle = (last[0] + last[1] + last[2]) / 3.0;
        if (goal - angle).abs() < 0.5 {
            break;
        }
        set_joint_speed(wanted_speed(goal, angle));
        sleep(0.005);
    }
    set_joint_speed(0.0);
}
