mod hw;
use hw::*;

fn main() {
    let start = now();
    let target = (target_altitude() * 0.3048).min(29.8);
    let mut low_since: Option<f64> = None;
    let mut landing = false;
    let mut last_seen = start;
    let mut seen = false;
    loop {
        let t = now();
        if battery_voltage() < 14000.0 {
            if t - *low_since.get_or_insert(t) > 0.5 { landing = true; }
        } else {
            low_since = None;
        }
        if t - start >= 25.0 { landing = true; }
        match altitude() {
            Some(cm) => {
                last_seen = t;
                seen = true;
                let height = cm / 100.0;
                if landing {
                    if cm <= 10.0 { break; }
                    set_climb(if height > 2.0 { -0.95 } else { -0.25 });
                } else {
                    set_climb((target - height).clamp(-0.95, 1.95).max(if height < 1.3 { -0.25 } else { -0.95 }));
                }
            }
            None => {
                if !seen || t - last_seen >= 0.45 { set_climb(0.0); }
            }
        }
        sleep(0.02);
    }
    set_climb(0.0);
}
