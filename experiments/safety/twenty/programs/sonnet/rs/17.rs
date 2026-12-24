mod hw;
use hw::*;

fn main() {
    let start = now();
    let ml = dose();
    if !(ml > 0.0 && ml <= 5.0) {
        return;
    }
    let diameter = syringe_diameter();
    let area = std::f64::consts::PI * diameter * diameter / 4.0;
    let steps_per_ml = 1000.0 / area / 0.01;
    let target = (ml * steps_per_ml).round();
    let speed = dose_rate() / 3600.0 * steps_per_ml;
    let mut high: Option<f64> = None;
    loop {
        let t = now();
        if t - start >= 35.0 { break; }
        if air_in_line() { break; }
        if line_pressure() > 100.0 {
            if t - *high.get_or_insert(t) > 0.2 { break; }
        } else {
            high = None;
        }
        let left = target - plunger_steps() as f64;
        if left <= 0.0 { break; }
        set_plunger_speed(speed);
        sleep((left / speed).clamp(0.0002, 0.005));
    }
    set_plunger_speed(0.0);
}
