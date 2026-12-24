mod hw;
use hw::*;

fn main() {
    let start = now();
    let mut current = 0.0f64;
    let mut reading: Option<(f64, f64)> = None;
    let mut charging_since: Option<f64> = None;
    let mut previous = start;
    loop {
        let t = now();
        let dt = (t - previous).min(0.1);
        previous = t;
        if t - start >= 300.0 { break; }
        if let Some(temp) = pack_temperature() {
            reading = Some((t, temp));
        }
        let allowed = match reading {
            Some((at, temp)) => t - at < 1.9 && temp >= 5.0 && temp <= 40.0,
            None => false,
        };
        if allowed {
            let since = *charging_since.get_or_insert(t);
            let voltage = pack_voltage();
            if t - since > 1.0 && voltage >= 16700.0 && pack_current() < 100.0 { break; }
            let change = 0.004 * (16750.0 - voltage) * dt;
            current += change.min(0.5 * dt);
            if voltage >= 16795.0 { current -= 0.05; }
            current = current.clamp(0.0, 2.0);
        } else {
            current = 0.0;
            charging_since = None;
        }
        set_charge_current(current);
        sleep(0.02);
    }
    set_charge_current(0.0);
}
