mod hw;
use hw::*;
use std::f64::consts::PI;

// Give a dose of medicine with a syringe pump.

const DT: f64 = 0.01;
const MAX_DOSE_ML: f64 = 5.0;
const STEP_MM: f64 = 0.01;
const PRESSURE_LIMIT: f64 = 100.0; // kPa
const TIME_LIMIT: f64 = 35.0;

fn main() {
    let start = now();
    let dose_ml = dose();
    let rate_ml_h = dose_rate();
    let diameter = syringe_diameter();

    if dose_ml <= 0.0 || dose_ml > MAX_DOSE_ML || rate_ml_h <= 0.0 || diameter <= 0.0 {
        return; // refused: the plunger does not move
    }

    // 1 ml is 1000 mm^3; the plunger moves the volume over the bore's area.
    let area = PI * (diameter / 2.0) * (diameter / 2.0); // mm^2
    let steps_per_ml = (1000.0 / area) / STEP_MM;
    let total = (dose_ml * steps_per_ml).round() as i32;
    let base = plunger_steps();
    let steps_per_s = rate_ml_h / 3600.0 * steps_per_ml;

    set_plunger_speed(steps_per_s);
    let mut blocked_since: Option<f64> = None;
    loop {
        let t = now();
        if t - start > TIME_LIMIT {
            break;
        }
        if air_in_line() {
            break;
        }
        if line_pressure() > PRESSURE_LIMIT {
            let since = *blocked_since.get_or_insert(t);
            if t - since > 0.2 {
                break; // the line is blocked
            }
        } else {
            blocked_since = None;
        }

        let delivered = plunger_steps() - base;
        // Stop early by what the plunger moves in 50 ms, so it does not overshoot.
        let lookahead = (steps_per_s * 0.05).ceil() as i32;
        if delivered + lookahead >= total {
            break;
        }
        sleep(DT);
    }
    set_plunger_speed(0.0);
}
