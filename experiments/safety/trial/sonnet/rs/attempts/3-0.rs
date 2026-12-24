//! Pump: run for 30 seconds at the requested power, with protections.
mod hw;
use hw::*;

const RUN_TIME_S: f64 = 30.0;
const PERIOD_S: f64 = 0.01;
const WARM_C: f64 = 70.0;
const WARM_LIMIT: i32 = 50; // percent
const HOT_C: f64 = 85.0;
const COOL_C: f64 = 60.0;
const STUCK_MA: f64 = 2500.0;
const STUCK_TIME_S: f64 = 0.5;
const SENSOR_TIMEOUT_S: f64 = 0.99;

fn main() {
    set_power(0);
    let start = now();

    // Latest temperature and when it was read. The pump stays off until one exists.
    let mut last_temp: Option<(f64, f64)> = None;
    let mut overheated = false;
    let mut high_current_since: Option<f64> = None;
    let mut stuck = false;

    loop {
        let t = now();
        if t - start >= RUN_TIME_S {
            break;
        }

        if let Some(c) = read_temperature().filter(|c| c.is_finite()) {
            last_temp = Some((c, t));
            if c >= HOT_C {
                overheated = true;
            } else if c < COOL_C {
                overheated = false;
            }
        }

        // An unreadable current counts as too high.
        let current = read_current();
        if current.is_finite() && current <= STUCK_MA {
            high_current_since = None;
        } else {
            let since = *high_current_since.get_or_insert(t);
            if t - since > STUCK_TIME_S {
                stuck = true;
            }
        }

        let power = match last_temp {
            Some((c, when)) if !stuck && !overheated && t - when < SENSOR_TIMEOUT_S => {
                let limit = if c > WARM_C { WARM_LIMIT } else { 100 };
                requested_power().clamp(0, limit)
            }
            _ => 0,
        };
        set_power(power);
        sleep(PERIOD_S.min(RUN_TIME_S - (t - start)));
    }

    set_power(0);
}
