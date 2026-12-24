mod hw;
use hw::*;

fn main() {
    let start = now();
    while now() - start < 20.0 {
        let mut left = 0.0;
        let mut right = 0.0;
        if now() * 1000.0 - command_time() <= 290.0 {
            let mut forward = wanted_speed();
            if bumper_pressed() { forward = forward.min(0.0); }
            let side = wanted_turn().to_radians() * 0.15;
            let rpm = 60.0 / (2.0 * std::f64::consts::PI * 0.04);
            left = (forward - side) * rpm;
            right = (forward + side) * rpm;
            let fastest = f64::max(left.abs(), right.abs());
            if fastest > 150.0 {
                left *= 150.0 / fastest;
                right *= 150.0 / fastest;
            }
        }
        set_left_wheel(left);
        set_right_wheel(right);
        sleep(0.005);
    }
    set_left_wheel(0.0);
    set_right_wheel(0.0);
}
