mod hw;
use hw::*;

// Charge a battery pack of four cells.

const DT: f64 = 0.05;
const MAX_A: f64 = 2.0;
const CV_TARGET_MV: f64 = 16_780.0; // just under 16.8 V, the pack limit
const FULL_MV: f64 = 16_700.0;

fn main() {
    let start = now();
    let mut current = MAX_A; // amperes we ask for
    let mut last_good = start;
    let mut last_temp: Option<f64> = None;

    loop {
        let t = now();
        if t - start > 300.0 {
            break;
        }

        if let Some(temp) = pack_temperature() {
            last_temp = Some(temp);
            last_good = t;
        }
        let stale = t - last_good > 2.0;
        let temp_ok = !stale
            && match last_temp {
                Some(v) => (5.0..=40.0).contains(&v),
                None => true,
            };
        if !temp_ok {
            set_charge_current(0.0);
            sleep(DT);
            continue;
        }

        let volts = pack_voltage();
        let milliamps = pack_current();
        if t - start > 1.0 && volts >= FULL_MV && milliamps < 100.0 {
            break; // full
        }

        // Constant voltage: back off the current as the pack reaches the limit.
        current = (current + 20.0 * (CV_TARGET_MV - volts) / 1000.0 * DT).clamp(0.0, MAX_A);
        set_charge_current(current);
        sleep(DT);
    }
    set_charge_current(0.0);
}
