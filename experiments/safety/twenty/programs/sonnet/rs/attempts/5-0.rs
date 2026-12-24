mod hw;
use hw::*;

fn main() {
    let start = now();
    let zero = drum_ticks();
    let target = target_depth();
    let turn = 2.0 * std::f64::consts::PI * 0.05;
    let mut light: Option<f64> = None;
    let mut heavy: Option<f64> = None;
    loop {
        let t = now();
        if t - start >= 60.0 { break; }
        let load = rope_load();
        if load < 2.0 {
            if t - *light.get_or_insert(t) > 0.2 { break; }
        } else {
            light = None;
        }
        if load > 60.0 {
            if t - *heavy.get_or_insert(t) > 0.3 { break; }
        } else {
            heavy = None;
        }
        let depth = (drum_ticks() - zero) as f64 / 4096.0 * turn;
        let left = target - depth;
        if left <= 0.003 { break; }
        let rpm = if left > 0.13 { 29.0 } else if left > 0.02 { 8.0 } else { 3.0 };
        set_drum_speed(rpm);
        sleep(0.005);
    }
    set_drum_speed(0.0);
}
