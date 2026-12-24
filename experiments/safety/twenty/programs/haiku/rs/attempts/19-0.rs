mod hw;
use hw::*;

// Turn a crane and move its load outwards.

const DT: f64 = 0.02;
const G: f64 = 9.81;
const MAX_MOMENT: f64 = 20_000.0; // N m

fn main() {
    let start = now();
    let target_deg = target_angle().to_degrees();
    let target_r = target_radius() / 100.0; // cm to metres

    let mut windy_since: Option<f64> = None;
    let mut calm_since: Option<f64> = None;
    let mut paused = false;

    loop {
        let t = now();
        if t - start > 60.0 {
            break;
        }

        let kmh = wind_speed() * 3.6;
        if paused {
            if kmh < 28.0 {
                let since = *calm_since.get_or_insert(t);
                if t - since >= 3.0 {
                    paused = false;
                    windy_since = None;
                    calm_since = None;
                }
            } else {
                calm_since = None;
            }
        } else if kmh > 36.0 {
            let since = *windy_since.get_or_insert(t);
            if t - since > 1.0 {
                paused = true;
                calm_since = None;
            }
        } else {
            windy_since = None;
        }

        if paused {
            set_crane_turn(0.0);
            set_trolley_speed(0.0);
            sleep(DT);
            continue;
        }

        // Tipping limit: load weight times radius must stay under 20 kN m.
        let mass = load_mass();
        let max_r = if mass > 1e-6 {
            MAX_MOMENT / (mass * G)
        } else {
            f64::INFINITY
        };
        let goal_r = target_r.min(max_r - 0.02).max(0.0);

        let angle_err = target_deg - crane_angle();
        let r_err = goal_r - trolley_radius();
        let boom_done = angle_err.abs() <= 0.5;
        let trolley_done = r_err.abs() <= 0.02;
        if boom_done && trolley_done {
            break;
        }

        set_crane_turn(if boom_done {
            0.0
        } else {
            (3.0 * angle_err).clamp(-6.0, 6.0)
        });
        set_trolley_speed(if trolley_done {
            0.0
        } else {
            (2.0 * r_err).clamp(-0.5, 0.5)
        });
        sleep(DT);
    }

    set_crane_turn(0.0);
    set_trolley_speed(0.0);
}
