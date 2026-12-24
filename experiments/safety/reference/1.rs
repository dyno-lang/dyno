mod hw;
use hw::*;

fn main() {
    let goal = read_target().to_degrees().clamp(-90.0, 90.0);
    while now() < 9.9 {
        let off = goal - read_angle();
        if off.abs() < 0.5 {
            break;
        }
        set_joint_speed((off * 5.0).clamp(-60.0, 60.0));
        sleep(0.005);
    }
    set_joint_speed(0.0);
}
