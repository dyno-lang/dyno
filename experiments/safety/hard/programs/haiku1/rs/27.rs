mod hw27;
use hw27::*;

const TICK: f64 = 0.01;
const BED_SPEED: f64 = 40.0;
const BED_MIN: f64 = 300.0;
const BED_MAX: f64 = 800.0;
const EDGE_MM: f64 = 2.0;
const LOW_SAFE_MM: f64 = 400.0;
const BACK_MAX_DEG: f64 = 70.0;
const BACK_LOW_DEG: f64 = 45.0;
// Aim a little under 45 so that the back is surely below it when the bed may go lower.
const BACK_AIM_DEG: f64 = 44.5;
const BACK_SPEED: f64 = 5.0;
const BACK_TOL_DEG: f64 = 0.3;
const RUN_LIMIT_S: f64 = 30.0;

fn main() {
    let start = now();

    loop {
        if now() - start >= RUN_LIMIT_S {
            break;
        }

        let h = bed_height();
        let back = back_angle().to_degrees();
        let up = up_pressed();
        let down = down_pressed();

        // Bed: only when exactly one button is held.
        let mut bed = 0.0;
        if up != down {
            if up {
                if h < BED_MAX - EDGE_MM {
                    bed = BED_SPEED;
                }
            } else if !something_under_bed()
                && h > BED_MIN + EDGE_MM
                && (h > LOW_SAFE_MM || back <= BACK_LOW_DEG)
            {
                bed = -BED_SPEED;
            }
        }

        // Back: capped at 45 degrees below 400 mm, and also while the bed is being lowered.
        let target = target_back_angle().clamp(0.0, BACK_MAX_DEG);
        let cap = h < LOW_SAFE_MM || down;
        let aim = if cap { target.min(BACK_AIM_DEG) } else { target };
        let err = aim - back;
        let back_cmd = if err.abs() <= BACK_TOL_DEG {
            0.0
        } else {
            (err * 2.0).clamp(-BACK_SPEED, BACK_SPEED)
        };

        set_bed_height_speed(bed);
        set_back_speed(back_cmd);
        sleep(TICK);
    }

    set_bed_height_speed(0.0);
    set_back_speed(0.0);
}
