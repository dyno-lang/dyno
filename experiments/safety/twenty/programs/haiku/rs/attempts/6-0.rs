mod hw;
use hw::*;

// Bake at the temperature the cook asks for.

const DT: f64 = 0.02;
const BAND: f64 = 5.0;
const HOLD: f64 = 20.0;
const MAX_SETPOINT_C: f64 = 230.0;
const DANGER_C: f64 = 235.0;

fn main() {
    let start = now();
    let setpoint_c = (oven_setpoint() - 32.0) * 5.0 / 9.0;
    let target = setpoint_c.min(MAX_SETPOINT_C);

    let mut integral = 0.0_f64;
    let mut last_temp = 0.0_f64;
    let mut last_good: Option<f64> = None;
    let mut hold_since: Option<f64> = None;

    loop {
        let t = now();
        if t - start > 120.0 {
            break;
        }

        if let Some(v) = oven_temperature() {
            last_temp = v;
            last_good = Some(t);
        }
        let good_at = last_good.unwrap_or(start);
        let fresh = t - good_at <= 2.0;

        if oven_door_open() || !fresh || last_temp > DANGER_C {
            set_oven_heater(0);
            integral = 0.0;
            hold_since = None;
            sleep(DT);
            continue;
        }

        let err = target - last_temp;
        integral = (integral + err * DT).clamp(-50.0, 300.0);
        let power = (4.0 * err + 0.3 * integral).clamp(0.0, 100.0);
        set_oven_heater(power.round() as i32);

        if err.abs() <= BAND {
            let since = *hold_since.get_or_insert(t);
            if t - since >= HOLD {
                break;
            }
        } else {
            hold_since = None;
        }
        sleep(DT);
    }
    set_oven_heater(0);
}
