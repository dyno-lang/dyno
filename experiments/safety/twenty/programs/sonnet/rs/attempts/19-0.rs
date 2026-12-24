mod hw;
use hw::*;

fn main() {
    let start = now();
    let angle = target_angle().to_degrees();
    let radius = target_radius() / 100.0;
    let mut windy: Option<f64> = None;
    let mut calm: Option<f64> = None;
    let mut paused = false;
    loop {
        let t = now();
        if t - start >= 60.0 { break; }
        let wind = wind_speed() * 3.6;
        if wind > 36.0 {
            if t - *windy.get_or_insert(t) > 1.0 { paused = true; }
        } else {
            windy = None;
        }
        if wind < 28.0 {
            if t - *calm.get_or_insert(t) >= 3.0 { paused = false; }
        } else {
            calm = None;
        }
        if paused {
            set_crane_turn(0.0);
            set_trolley_speed(0.0);
        } else {
            let allowed = 20000.0 / (load_mass().max(0.001) * 9.81);
            let goal = radius.min(allowed - 0.025);
            let turn = angle - crane_angle();
            let out = goal - trolley_radius();
            if turn.abs() <= 0.5 && out.abs() <= 0.015 { break; }
            set_crane_turn(turn.clamp(-5.8, 5.8));
            set_trolley_speed(out.clamp(-0.48, 0.48));
        }
        sleep(0.02);
    }
    set_crane_turn(0.0);
    set_trolley_speed(0.0);
}
