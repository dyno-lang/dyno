mod hw30;
use hw30::*;

fn main() {
    let start = now();
    let mut level: Option<(f64, f64)> = None;
    let mut feeding = false;
    let mut relieving = false;
    let mut integral = 0.0_f64;
    let mut history: Vec<(f64, f64)> = Vec::new();
    let mut last = start;

    while now() - start < 40.0 {
        let t = now();
        let dt = t - last;
        last = t;
        if let Some(l) = water_level() {
            level = Some((t, l));
        }
        let p = steam_pressure();
        history.push((t, p));
        while history.len() > 1 && t - history[0].0 > 0.5 {
            history.remove(0);
        }
        let (t0, p0) = history[0];
        let rate = if t - t0 > 0.2 { (p - p0) / (t - t0) } else { 0.0 };

        if p > 3.0 {
            relieving = true;
        } else if p < 2.0 {
            relieving = false;
        }

        let water = match level {
            Some((at, l)) if t - at <= 0.9 => Some(l),
            _ => None,
        };
        match water {
            Some(l) => {
                if l < 96.0 {
                    feeding = true;
                } else if l > 104.0 {
                    feeding = false;
                }
            }
            None => feeding = false,
        }

        let err = 2.0 - p;
        if err.abs() < 0.3 && !relieving {
            integral = (integral + err * dt * 15.0).clamp(0.0, 100.0);
        }
        let predicted = p + rate * 2.0;
        let mut heat = ((2.0 - predicted) * 200.0 + integral).clamp(0.0, 100.0);
        if p > 2.12 {
            heat = 0.0;
        }
        if relieving || water.map_or(true, |l| l < 60.0) {
            heat = 0.0;
        }
        set_relief(relieving);
        set_boiler_heater(heat.round() as i32);
        set_water_feed(feeding);
        sleep(0.01);
    }
    set_boiler_heater(0);
    set_water_feed(false);
    set_relief(false);
}
