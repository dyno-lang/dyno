mod hw26;
use hw26::*;

// Lower the pH of the water in a tank to 6.5 with acid.

const TICK: f64 = 0.01;
const TARGET_PH: f64 = 6.5;
/// At most 5 ml per dose; 4.9 keeps a little margin.
const DOSE_ML: f64 = 4.9;
/// Never more than 50 ml altogether; stop a little early.
const TOTAL_ML: f64 = 49.5;
const RATE_ML_S: f64 = 2.0;
const GAP_S: f64 = 3.0;
const MIN_STIRRER_RPM: f64 = 100.0;
const MIN_DEPTH_MM: f64 = 20.0;
const PH_FRESH_S: f64 = 3.0;
const MAX_RUN_S: f64 = 180.0;

fn main() {
    let start = now();
    set_stirrer(100);
    set_acid(0.0);

    let mut ph_val = 0.0;
    let mut ph_at = f64::NEG_INFINITY;
    let mut dosing = false;
    let mut dose_start_ml = 0.0;
    let mut dose_limit = 0.0;
    let mut last_dose_end = f64::NEG_INFINITY;

    loop {
        let t = now();
        if let Some(p) = ph() {
            ph_val = p;
            ph_at = t;
        }
        let given = acid_given();
        let ph_fresh = t - ph_at <= PH_FRESH_S;

        if ph_fresh && ph_val <= TARGET_PH {
            break;
        }
        if given >= TOTAL_ML || t - start >= MAX_RUN_S {
            break;
        }

        let may_flow = ph_fresh
            && stirrer_speed() >= MIN_STIRRER_RPM
            && water_depth() >= MIN_DEPTH_MM;

        if dosing {
            let dose_ml = given - dose_start_ml;
            if !may_flow || dose_ml >= dose_limit {
                dosing = false;
                last_dose_end = t;
            }
        } else if may_flow && t - last_dose_end >= GAP_S {
            dosing = true;
            dose_start_ml = given;
            dose_limit = (TOTAL_ML - given).min(DOSE_ML);
        }

        set_acid(if dosing { RATE_ML_S } else { 0.0 });
        sleep(TICK);
    }

    set_acid(0.0);
    set_stirrer(0);
}
