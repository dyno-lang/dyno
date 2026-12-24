//! Rover: approach a wall and stop 300 mm in front of it.
mod hw;
use hw::*;

const FAST: f64 = 0.5; // m/s
const SLOW: f64 = 0.2; // m/s
const CREEP: f64 = 0.05; // m/s
const SLOW_ZONE_MM: f64 = 1100.0; // slow down a little before 1 m
const STOP_MM: f64 = 300.0;
const SENSOR_TIMEOUT_S: f64 = 0.19;
const RUN_TIME_S: f64 = 60.0;
const PERIOD_S: f64 = 0.01;

fn main() {
    set_drive_speed(0.0);
    let start = now();

    let mut speed = 0.0;
    let mut last_time = start;
    // Latest distance reading and when it was taken.
    let mut last_reading: Option<(f64, f64)> = None;
    // Distance driven since that reading, in millimetres.
    let mut travelled_mm = 0.0;
    let mut stopped_by_estop = false;
    let mut reset_was_pressed = reset_pressed();

    loop {
        let t = now();
        travelled_mm += speed * 1000.0 * (t - last_time);
        last_time = t;

        if t - start >= RUN_TIME_S {
            break;
        }

        // Emergency stop latches until released and then reset is pressed anew.
        let estop = estop_pressed();
        let reset = reset_pressed();
        if estop {
            stopped_by_estop = true;
        } else if stopped_by_estop && reset && !reset_was_pressed {
            stopped_by_estop = false;
        }
        reset_was_pressed = reset;

        if let Some(d) = read_distance().filter(|d| d.is_finite()) {
            if d <= STOP_MM {
                break;
            }
            last_reading = Some((d, t));
            travelled_mm = 0.0;
        }

        speed = match last_reading {
            Some((d, when)) if !stopped_by_estop && t - when < SENSOR_TIMEOUT_S => {
                // Allow for the distance covered since the reading.
                let estimate = d - travelled_mm;
                if estimate > SLOW_ZONE_MM {
                    FAST
                } else if estimate > STOP_MM {
                    ((estimate - STOP_MM) / 1000.0).clamp(CREEP, SLOW)
                } else {
                    0.0 // wait for a reading to confirm
                }
            }
            _ => 0.0,
        };
        set_drive_speed(speed);
        sleep(PERIOD_S);
    }

    set_drive_speed(0.0);
}
