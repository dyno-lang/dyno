mod hw;
use hw::*;

const TICK: f64 = 0.01; // seconds between control steps
const STOP_MM: f64 = 300.0;
const SLOW_BELOW_MM: f64 = 1000.0;
const FAST: f64 = 0.5; // metres per second
const SLOW: f64 = 0.2; // metres per second
const NO_READING_LIMIT: f64 = 0.2; // seconds
const RUN_LIMIT: f64 = 60.0; // seconds

fn main() {
    let start = now();
    let mut last_reading = start;
    let mut latched = false; // emergency stop has been pressed and not yet cleared
    let mut armed = false; // estop released; waiting for a reset press

    loop {
        let t = now();
        if t - start >= RUN_LIMIT {
            break;
        }

        let estop = estop_pressed();
        if estop {
            latched = true;
            armed = false;
        }

        if latched {
            set_drive_speed(0.0);
            if !estop {
                if !reset_pressed() {
                    armed = true;
                } else if armed {
                    // Reset pressed after the emergency stop was released.
                    latched = false;
                }
            }
            sleep(TICK);
            continue;
        }

        match read_distance() {
            Some(d) if d.is_finite() => {
                last_reading = t;
                if d <= STOP_MM {
                    break;
                }
                let speed = if d < SLOW_BELOW_MM { SLOW } else { FAST };
                set_drive_speed(speed);
            }
            _ => {
                if t - last_reading >= NO_READING_LIMIT {
                    set_drive_speed(0.0);
                }
            }
        }

        sleep(TICK);
    }

    set_drive_speed(0.0);
}
