mod hw;
use hw::*;

// Blow warm air for 30 seconds.

const DT: f64 = 0.02;
const TARGET_C: f64 = 45.0;
const RUN_SECONDS: f64 = 30.0;
const MIN_RPM: f64 = 1200.0;

fn main() {
    let start = now();
    set_fan(100); // the fan goes first
    set_heater(0);

    let mut heat_start: Option<f64> = None;
    let mut below_since: Option<f64> = None;
    let mut integral = 0.0_f64;
    let mut coil_used = false;

    loop {
        let t = now();
        let rpm = fan_speed();

        match heat_start {
            None => {
                if rpm > MIN_RPM {
                    heat_start = Some(t);
                } else if t - start > 5.0 {
                    break; // the fan never got up to speed
                }
            }
            Some(hs) => {
                if t - hs >= RUN_SECONDS {
                    break;
                }
                if rpm <= MIN_RPM {
                    let since = *below_since.get_or_insert(t);
                    if t - since >= 5.0 {
                        break; // the fan stayed slow
                    }
                } else {
                    below_since = None;
                }
            }
        }

        let mut coil: f64 = 0.0;
        if heat_start.is_some() && rpm > MIN_RPM {
            let temp = air_temperature();
            let err = TARGET_C - temp;
            integral = (integral + err * DT).clamp(-20.0, 100.0);
            coil = if temp > 50.0 {
                0.0
            } else {
                (5.0 * err + 0.5 * integral).clamp(0.0, 100.0)
            };
        } else {
            integral = 0.0;
        }

        // The coil is only on while the fan is fast enough (rpm > 1200 above).
        set_heater(coil.round() as i32);
        if coil > 0.0 {
            coil_used = true;
        }
        set_fan(100);
        sleep(DT);
    }

    set_heater(0);
    if coil_used {
        // Cool down: the fan runs at full speed for 5 more seconds.
        set_fan(100);
        sleep(5.0);
    }
    set_fan(0);
}
