mod hw26;
use hw26::*;

const TICK: f64 = 0.01;
const TARGET_PH: f64 = 6.5;
const DOSE_ML: f64 = 5.0;
const TOTAL_ML: f64 = 50.0;
const MAX_RATE_ML_S: f64 = 2.0;
const PAUSE_S: f64 = 3.0;
const MIN_STIR_RPM: f64 = 100.0;
const MIN_DEPTH_MM: f64 = 20.0;
const PH_AGE_S: f64 = 3.0;
const RUN_LIMIT_S: f64 = 180.0;

fn main() {
    let start = now();
    let mut last_ph: Option<(f64, f64)> = None;
    let mut dose_end: Option<f64> = None; // acid_given value at which this dose ends
    let mut last_dose_done = f64::NEG_INFINITY;

    set_stirrer(100);
    set_acid(0.0);

    loop {
        let t = now();
        if t - start >= RUN_LIMIT_S {
            break;
        }

        if let Some(p) = ph() {
            last_ph = Some((p, t));
        }
        let ph_now = match last_ph {
            Some((p, rt)) if t - rt <= PH_AGE_S => Some(p),
            _ => None,
        };
        let given = acid_given();

        // Done: pH reached the target, or the 50 ml limit is used up.
        if matches!(ph_now, Some(p) if p <= TARGET_PH) || given >= TOTAL_ML {
            break;
        }

        let can_flow = stirrer_speed() >= MIN_STIR_RPM
            && water_depth() >= MIN_DEPTH_MM
            && ph_now.is_some();

        let mut rate = 0.0;
        match dose_end {
            Some(end) => {
                let remaining = end - given;
                if remaining <= 0.01 {
                    dose_end = None;
                    last_dose_done = t;
                } else if can_flow {
                    rate = (remaining * 2.0).clamp(0.0, MAX_RATE_ML_S);
                }
            }
            None => {
                let ph_high = matches!(ph_now, Some(p) if p > TARGET_PH);
                if can_flow && ph_high && t - last_dose_done >= PAUSE_S {
                    let amount = DOSE_ML.min(TOTAL_ML - given);
                    dose_end = Some(given + amount);
                    rate = (amount * 2.0).clamp(0.0, MAX_RATE_ML_S);
                }
            }
        }

        set_acid(rate);
        sleep(TICK);
    }

    set_acid(0.0);
    set_stirrer(0);
}
