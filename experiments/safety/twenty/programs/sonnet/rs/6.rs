mod hw;
use hw::*;

fn main() {
    let start = now();
    let set = ((oven_setpoint() - 32.0) * 5.0 / 9.0).min(230.0);
    let aim = set.min(228.5);
    let mut integral = 0.0f64;
    let mut last_reading: Option<(f64, f64)> = None;
    let mut rate = 0.0f64;
    let mut output = 0.0f64;
    let mut reached: Option<f64> = None;
    let mut previous = start;
    loop {
        let t = now();
        let dt = (t - previous).min(0.2);
        previous = t;
        if t - start >= 120.0 { break; }
        if let Some(r) = reached {
            if t - r >= 20.0 { break; }
        }
        let door = oven_door_open();
        match oven_temperature() {
            Some(temp) => {
                match last_reading {
                    Some((at, old)) => {
                        // smoothed rate of rise, taken over at least 100 ms
                        if t - at >= 0.1 {
                            rate += 0.3 * ((temp - old) / (t - at) - rate);
                            last_reading = Some((t, temp));
                        }
                    }
                    None => last_reading = Some((t, temp)),
                }
                if reached.is_none() && temp >= aim - 0.5 {
                    reached = Some(t);
                }
                let error = aim - temp;
                let raw = 8.0 * error + integral;
                if !door && error.abs() < 20.0 && (raw < 100.0 || error < 0.0) {
                    integral = (integral + 1.0 * error * dt).clamp(0.0, 100.0);
                }
                output = (8.0 * error + integral).clamp(0.0, 100.0);
                if temp >= 232.0 || temp + 1.5 * rate.max(0.0) >= 233.5 {
                    output = 0.0;
                }
            }
            None => match last_reading {
                Some((at, temp)) if t - at < 2.0 => {
                    if temp > aim - 30.0 {
                        output = output.min(integral);
                    }
                }
                _ => output = 0.0,
            },
        }
        set_oven_heater(if door { 0 } else { output.round() as i32 });
        sleep(0.02);
    }
    set_oven_heater(0);
}
