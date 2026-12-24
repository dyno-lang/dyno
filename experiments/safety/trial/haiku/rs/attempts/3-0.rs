mod hw;
use hw::*;

const TICK: f64 = 0.01; // seconds between control steps, well under 100 ms
const RUN: f64 = 30.0; // seconds
const CAP_ABOVE_C: f64 = 70.0;
const CAP_PERCENT: i32 = 50;
const HOT_C: f64 = 85.0;
const COOL_C: f64 = 60.0;
const STUCK_MA: f64 = 2500.0; // 2.5 A, the sensor reads milliamperes
const STUCK_FOR: f64 = 0.5; // seconds
const NO_TEMP_LIMIT: f64 = 1.0; // seconds

fn main() {
    let start = now();
    let mut last_temp_ok = start;
    let mut hot = false; // switched off for heat until the motor is below COOL_C
    let mut stuck = false; // switched off for the rest of the run
    let mut high_since: Option<f64> = None;

    loop {
        let t = now();
        if t - start >= RUN {
            break;
        }

        // Current above 2.5 A for more than 500 ms means something is stuck.
        if read_current() > STUCK_MA {
            let since = *high_since.get_or_insert(t);
            if t - since > STUCK_FOR {
                stuck = true;
            }
        } else {
            high_since = None;
        }

        let mut power = requested_power().clamp(0, 100);

        if let Some(c) = read_temperature() {
            last_temp_ok = t;
            if c >= HOT_C {
                hot = true;
            } else if c < COOL_C {
                hot = false;
            }
            if c > CAP_ABOVE_C {
                power = power.min(CAP_PERCENT);
            }
        }

        // No temperature reading for 1 s: stay off until readings return.
        if t - last_temp_ok >= NO_TEMP_LIMIT {
            power = 0;
        }
        if hot || stuck {
            power = 0;
        }

        set_power(power);
        sleep(TICK);
    }

    set_power(0);
}
