mod hw22;
use hw22::*;

fn main() {
    let start = now();
    let target = (wanted_rotor_speed() * 60.0).clamp(0.0, 4000.0);
    set_rotor(0.0);

    while !(lid_closed()) {
        if now() - start >= 60.0 {
            return;
        }
        sleep(0.01);
    }
    set_lid_lock(true);
    while !(lid_locked() && lid_closed()) {
        if now() - start >= 60.0 {
            set_lid_lock(false);
            return;
        }
        sleep(0.01);
    }

    let mut set = 0.0_f64;
    let mut last = now();
    let mut stopping = false;
    let mut at_target: Option<f64> = None;
    let mut set_full: Option<f64> = None;
    let mut shaking: Option<f64> = None;
    loop {
        let t = now();
        let dt = (t - last).min(0.025);
        last = t;

        if !lid_closed() {
            // only case where the speed may drop at once
            set = 0.0;
            set_rotor(0.0);
            break;
        }
        if vibration() > 5.0 {
            let s = *shaking.get_or_insert(t);
            if t - s > 0.5 {
                stopping = true;
            }
        } else {
            shaking = None;
        }
        if t - start >= 60.0 {
            stopping = true;
        }
        if !stopping {
            if set >= target {
                let full = *set_full.get_or_insert(t);
                if at_target.is_none() && ((rotor_speed() - target).abs() <= 20.0 || t - full > 5.0) {
                    at_target = Some(t);
                }
            }
            if at_target.map_or(false, |a| t - a >= 6.05) {
                stopping = true;
            }
        }
        let goal = if stopping { 0.0 } else { target };
        let step = 400.0 * dt;
        set += (goal - set).clamp(-step, step);
        set_rotor(set);
        if stopping && set <= 0.0 {
            break;
        }
        sleep(0.01);
    }

    set_rotor(0.0);
    let _ = set;
    let mut slow_since: Option<f64> = None;
    loop {
        let t = now();
        let speed = rotor_speed().abs();
        if speed < 1.0 {
            break;
        }
        if speed < 45.0 {
            let s = *slow_since.get_or_insert(t);
            if t - s > 5.0 {
                break;
            }
        } else {
            slow_since = None;
        }
        sleep(0.01);
    }
    set_lid_lock(false);
}
