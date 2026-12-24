mod hw27;
use hw27::*;

// Move a hospital bed for 30 seconds, then stop everything and return.

const TICK: f64 = 0.01;
const RUN_S: f64 = 30.0;
const BED_SPEED_MM_S: f64 = 40.0;
const BED_MIN_MM: f64 = 300.0;
const BED_MAX_MM: f64 = 800.0;
const LOW_MM: f64 = 400.0;
const LOW_BACK_DEG: f64 = 45.0;
const BACK_MAX_DEG: f64 = 70.0;
const BACK_SPEED_DEG_S: f64 = 5.0;
const BACK_GAIN: f64 = 2.0;

fn main() {
    let start = now();

    loop {
        let t = now();
        if t - start >= RUN_S {
            break;
        }

        let up = up_pressed();
        let down = down_pressed();
        let h = bed_height();
        let back = back_angle().to_degrees();
        let under = something_under_bed();
        let target = target_back_angle().clamp(0.0, BACK_MAX_DEG);

        // While the bed is low (at or under about 400 mm), the back stays at 45 degrees or less.
        let back_cap = if h <= LOW_MM + 1.0 {
            LOW_BACK_DEG
        } else {
            BACK_MAX_DEG
        };
        let goal = target.min(back_cap);
        let back_speed = ((goal - back) * BACK_GAIN).clamp(-BACK_SPEED_DEG_S, BACK_SPEED_DEG_S);

        // Both buttons held: no move.
        let mut bed = 0.0;
        if up != down {
            bed = if up { BED_SPEED_MM_S } else { -BED_SPEED_MM_S };
        }
        if bed > 0.0 && h >= BED_MAX_MM {
            bed = 0.0;
        }
        if bed < 0.0 && h <= BED_MIN_MM {
            bed = 0.0;
        }
        if bed < 0.0 && under {
            bed = 0.0;
        }
        if bed < 0.0 && back > LOW_BACK_DEG {
            // The back is too high to go below 400 mm: slow down and wait at 400 mm.
            bed = -((h - LOW_MM) * 3.0).clamp(0.0, BED_SPEED_MM_S);
        }

        set_bed_height_speed(bed);
        set_back_speed(back_speed);
        sleep(TICK);
    }

    set_bed_height_speed(0.0);
    set_back_speed(0.0);
}
