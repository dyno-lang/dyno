mod hw;
use hw::*;

fn main() {
    let start = now();
    while now() - start < 35.0 {
        let turned = cable_turn().to_degrees();
        let bearing = target_bearing();
        let mut goal = turned;
        let mut best = f64::INFINITY;
        for k in -2..=2 {
            let candidate = bearing + 360.0 * k as f64;
            if candidate.abs() <= 269.0 && (candidate - turned).abs() < best {
                best = (candidate - turned).abs();
                goal = candidate;
            }
        }
        set_antenna_speed((0.6 * (goal - turned)).clamp(-9.9, 9.9));
        sleep(0.01);
    }
    set_antenna_speed(0.0);
}
