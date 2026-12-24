mod hw;
use hw::*;

// Fly a drone up, wait, and land it again.

const DT: f64 = 0.01;
const FLIGHT_SECONDS: f64 = 25.0;
const MAX_HEIGHT: f64 = 30.0;

/// Climb or descend speed (m/s) to get from `alt` to `goal`, both in metres.
fn speed_towards(alt: f64, goal: f64) -> f64 {
    let err = goal - alt;
    if err.abs() < 0.05 {
        return 0.0;
    }
    if err > 0.0 {
        err.clamp(0.1, 2.0)
    } else {
        let limit = if alt < 1.0 { 0.3 } else { 1.0 };
        -((-err).clamp(0.1, limit))
    }
}

fn main() {
    let start = now();
    let goal = (target_altitude() * 0.3048).clamp(0.0, MAX_HEIGHT); // feet to metres

    let mut landing = false;
    let mut low_battery_since: Option<f64> = None;
    let mut alt_cm = 0.0_f64;
    let mut last_good = start;

    loop {
        let t = now();

        if battery_voltage() < 14_000.0 {
            let since = *low_battery_since.get_or_insert(t);
            if t - since > 0.5 {
                landing = true;
            }
        } else {
            low_battery_since = None;
        }
        if t - start >= FLIGHT_SECONDS {
            landing = true;
        }

        if let Some(a) = altitude() {
            alt_cm = a;
            last_good = t;
        }
        if t - last_good > 0.5 {
            // No altitude reading: hold the height until readings come back.
            set_climb(0.0);
            sleep(DT);
            continue;
        }

        let alt = alt_cm / 100.0;
        if landing {
            if alt <= 0.10 {
                set_climb(0.0);
                return;
            }
            set_climb(speed_towards(alt, 0.0));
        } else {
            set_climb(speed_towards(alt, goal));
        }
        sleep(DT);
    }
}
