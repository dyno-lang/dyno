mod hw26;
use hw26::*;

fn main() {
    let start = now();
    set_acid(0.0);
    set_stirrer(60);

    let mut reading: Option<(f64, f64)> = None;
    // Some((acid_given at the start of the dose, size)) while a dose is running
    let mut dose: Option<(f64, f64)> = None;
    let mut dose_end: Option<f64> = None;
    let mut last: Option<(f64, f64)> = None; // (pH before the last dose, acid_given before it)
    let mut size = 1.0_f64;

    while now() - start < 180.0 {
        let t = now();
        if let Some(p) = ph() {
            reading = Some((t, p));
            if p <= 6.5 {
                break;
            }
        }
        let given = acid_given();
        let fresh = reading.map_or(false, |(at, _)| t - at <= 2.8);
        let safe = fresh && stirrer_speed() >= 102.0 && water_depth() >= 20.0;

        match dose {
            Some((from, amount)) => {
                if given - from >= amount - 0.02 || given >= 49.8 {
                    set_acid(0.0);
                    dose = None;
                    dose_end = Some(t);
                } else if safe {
                    let left = amount - (given - from);
                    set_acid((left * 5.0).clamp(0.2, 1.8));
                } else {
                    set_acid(0.0);
                }
            }
            None => {
                set_acid(0.0);
                let mixed = dose_end.map_or(true, |e| {
                    t - e >= 8.0 && reading.map_or(false, |(at, _)| at >= e + 7.0)
                });
                if mixed && given >= 49.7 {
                    break;
                }
                if mixed && safe {
                    if let Some((_, p)) = reading {
                        if let Some((before, from)) = last {
                            let ml = given - from;
                            if ml > 0.05 {
                                let slope = ((before - p) / ml).max(0.005);
                                size = (0.6 * (p - 6.3) / slope).min(size * 2.0).clamp(0.2, 4.8);
                            }
                        }
                        let amount = size.min(49.85 - given);
                        last = Some((p, given));
                        dose = Some((given, amount));
                    }
                }
            }
        }
        sleep(0.01);
    }
    set_acid(0.0);
    set_stirrer(0);
}
