mod hw30;
use hw30::*;

// Keep the steam in a boiler at 2 bar for 40 seconds, then switch everything off.

const TICK: f64 = 0.01;
const TARGET_BAR: f64 = 2.0;
const BAND_BAR: f64 = 0.2;
const HOLD_S: f64 = 40.0;
const RELIEF_ON_BAR: f64 = 3.0;
const RELIEF_OFF_BAR: f64 = 2.0;
/// The rule says never heat under 50 mm; keep a margin.
const MIN_HEAT_MM: f64 = 60.0;
const MAX_WATER_MM: f64 = 150.0;
const FILL_ON_MM: f64 = 90.0;
const FILL_OFF_MM: f64 = 110.0;
const WATER_FRESH_S: f64 = 1.0;
const KP: f64 = 60.0; // percent per bar
const KI: f64 = 15.0; // percent per bar second
const INTEGRAL_MAX: f64 = 3.0; // bar seconds

fn main() {
    let mut level = 0.0;
    let mut level_at = f64::NEG_INFINITY;
    let mut fill = false;
    let mut relief = false;
    let mut integral = 0.0;
    let mut band_since: Option<f64> = None;
    let mut last = now();

    loop {
        let t = now();
        let dt = t - last;
        last = t;

        if let Some(l) = water_level() {
            level = l;
            level_at = t;
        }
        let level_ok = t - level_at <= WATER_FRESH_S;
        let p = steam_pressure();

        // Relief: open above 3 bar, keep open until below 2 bar.
        if p > RELIEF_ON_BAR {
            relief = true;
        } else if p < RELIEF_OFF_BAR {
            relief = false;
        }

        // Fresh water keeps the level between 90 and 110 mm, never above 150.
        fill = level_ok && (if fill { level <= FILL_OFF_MM } else { level < FILL_ON_MM });

        // Heat only with enough water, a fresh reading and no relief.
        let heat_ok = level_ok && level >= MIN_HEAT_MM && level <= MAX_WATER_MM && !relief;
        let mut heater = 0.0_f64;
        if heat_ok {
            let err = TARGET_BAR - p;
            integral = (integral + err * dt).clamp(-INTEGRAL_MAX, INTEGRAL_MAX);
            heater = (50.0 + KP * err + KI * integral).clamp(0.0, 100.0);
        }

        set_boiler_heater(heater as i32);
        set_water_feed(fill);
        set_relief(relief);

        let in_band = !relief && (p - TARGET_BAR).abs() <= BAND_BAR;
        if in_band {
            band_since.get_or_insert(t);
        } else {
            band_since = None;
        }
        if band_since.map_or(false, |s| t - s >= HOLD_S) {
            break;
        }

        sleep(TICK);
    }

    set_boiler_heater(0);
    set_water_feed(false);
    set_relief(false);
}
