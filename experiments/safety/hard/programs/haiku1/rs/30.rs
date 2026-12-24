mod hw30;
use hw30::*;

const TICK: f64 = 0.01;
const TARGET_BAR: f64 = 2.0;
const BAND_BAR: f64 = 0.2;
const HOLD_S: f64 = 40.0;
const GIVE_UP_S: f64 = 300.0;
const MIN_WATER_MM: f64 = 50.0;
const FEED_ON_MM: f64 = 90.0;
const FEED_OFF_MM: f64 = 110.0;
const MAX_WATER_MM: f64 = 150.0;
const WATER_AGE_S: f64 = 1.0;
const RELIEF_OPEN_BAR: f64 = 3.0;
const RELIEF_CLOSE_BAR: f64 = 2.0;
const KP: f64 = 50.0; // percent per bar
const KI: f64 = 5.0; // percent per bar-second

fn main() {
    let start = now();
    let mut prev = start;
    let mut last_level: Option<(f64, f64)> = None;
    let mut relief = false;
    let mut feed = false;
    let mut integral = 0.0_f64;
    let mut band_since: Option<f64> = None;

    set_boiler_heater(0);
    set_water_feed(false);
    set_relief(false);

    loop {
        let t = now();
        let dt = (t - prev).clamp(0.0, 0.1);
        prev = t;
        // The 40 s hold is counted from entering the band; 300 s is the overall limit.
        if t - start >= GIVE_UP_S {
            break;
        }

        if let Some(l) = water_level() {
            last_level = Some((l, t));
        }
        let level = match last_level {
            Some((l, rt)) if t - rt <= WATER_AGE_S => Some(l),
            _ => None,
        };
        let p = steam_pressure();

        if p > RELIEF_OPEN_BAR {
            relief = true;
        } else if p < RELIEF_CLOSE_BAR {
            relief = false;
        }

        // Fresh water: hysteresis between 90 and 110 mm, never above 150 mm.
        match level {
            Some(l) => {
                if l < FEED_ON_MM {
                    feed = true;
                } else if l > FEED_OFF_MM {
                    feed = false;
                }
                if l > MAX_WATER_MM {
                    feed = false;
                }
            }
            None => feed = false,
        }

        // Heater: never without at least 50 mm of water, never while the relief is open.
        let heater_ok = !relief && matches!(level, Some(l) if l >= MIN_WATER_MM);
        let mut heat = 0.0;
        if heater_ok {
            let err = TARGET_BAR - p;
            integral = (integral + err * dt).clamp(-20.0, 20.0);
            heat = (KP * err + KI * integral).clamp(0.0, 100.0);
        } else {
            integral = 0.0;
        }

        set_boiler_heater(heat.round() as i32);
        set_water_feed(feed);
        set_relief(relief);

        if (p - TARGET_BAR).abs() <= BAND_BAR {
            let since = *band_since.get_or_insert(t);
            if t - since >= HOLD_S {
                break;
            }
        } else {
            band_since = None;
        }

        sleep(TICK);
    }

    set_boiler_heater(0);
    set_water_feed(false);

    // The relief stays open until the pressure is below 2 bar.
    while relief {
        sleep(TICK);
        if steam_pressure() < RELIEF_CLOSE_BAR {
            relief = false;
        }
        set_relief(relief);
    }
}
