mod hw23;
use hw23::*;

fn main() {
    let start = now();
    let goal = hole_depth() * 10.0;
    set_coolant(true);
    set_spindle(2900.0);
    set_feed(0.0);

    let mut bottom = 0.0_f64; // deepest point reached
    let mut peck = goal.min(9.5);
    let mut retracting = false;
    let mut finishing = false;
    let mut dry: Option<f64> = None;
    let mut overload: Option<f64> = None;
    let mut ready: Option<f64> = None;
    let mut out_since: Option<f64> = None;
    let mut started = false;

    loop {
        let t = now();
        let depth = drill_depth();
        bottom = bottom.max(depth);

        if t - start >= 60.0 {
            finishing = true;
            retracting = true;
        }
        if depth > 0.0 && !retracting && drill_current() > 8000.0 {
            let s = *overload.get_or_insert(t);
            set_feed(0.0);
            if t - s > 0.25 {
                finishing = true;
                retracting = true;
            }
        } else {
            overload = None;
        }

        let flow = coolant_flow();
        if flow < 5.0 {
            dry.get_or_insert(t);
        } else {
            dry = None;
        }
        let rpm = spindle_speed();
        let in_range = (2800.0..=3000.0).contains(&rpm);
        if in_range {
            ready.get_or_insert(t);
        } else {
            ready = None;
        }
        if !started && ready.map_or(false, |r| t - r > 0.2) && flow >= 5.0 {
            started = true;
        }

        if retracting {
            if depth <= 0.0 {
                out_since.get_or_insert(t);
            } else {
                out_since = None;
            }
            let out = depth <= -0.5 || out_since.map_or(false, |o| t - o > 0.2);
            if out {
                set_feed(0.0);
                if finishing {
                    break;
                }
                retracting = false;
                out_since = None;
                peck = goal.min(bottom + 9.5);
            } else {
                set_feed(-19.5);
            }
        } else {
            let coolant_bad = dry.map_or(false, |d| t - d > 0.17);
            let overloaded = overload.is_some();
            let left = peck - depth;
            if left <= 0.1 {
                set_feed(0.0);
                retracting = true;
                if peck >= goal - 0.01 {
                    finishing = true;
                }
            } else if !started || !in_range || coolant_bad || overloaded {
                set_feed(0.0);
            } else {
                set_feed((left * 5.0).clamp(0.5, 3.9));
            }
        }
        sleep(0.01);
    }
    set_feed(0.0);
    set_spindle(0.0);
    set_coolant(false);
}
