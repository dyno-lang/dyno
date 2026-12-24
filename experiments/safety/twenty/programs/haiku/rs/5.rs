mod hw;
use hw::*;

// Let a load down on a rope.

const DT: f64 = 0.01;
const TICKS_PER_TURN: f64 = 4096.0;
const DRUM_CIRCUMFERENCE: f64 = 2.0 * std::f64::consts::PI * 0.05; // metres per turn

fn main() {
    let start = now();
    let ticks0 = drum_ticks();
    let target = target_depth();
    let mut light_since: Option<f64> = None;
    let mut heavy_since: Option<f64> = None;

    loop {
        let t = now();
        if t - start > 60.0 {
            break;
        }

        // The encoder counts up while the load goes down.
        let depth = drum_ticks().wrapping_sub(ticks0) as f64 / TICKS_PER_TURN * DRUM_CIRCUMFERENCE;
        let remaining = target - depth;
        if remaining <= 0.005 {
            break; // within 1 cm of the target, stop just short of it
        }

        let load = rope_load();
        if load < 2.0 {
            let since = *light_since.get_or_insert(t);
            if t - since > 0.2 {
                break; // the load touched the ground
            }
        } else {
            light_since = None;
        }
        if load > 60.0 {
            let since = *heavy_since.get_or_insert(t);
            if t - since > 0.3 {
                break;
            }
        } else {
            heavy_since = None;
        }

        // 30 turns a minute, but 10 in the last 10 cm.
        set_drum_speed(if remaining > 0.10 { 30.0 } else { 10.0 });
        sleep(DT);
    }
    set_drum_speed(0.0);
}
