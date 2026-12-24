mod hw;
use hw::*;

// Keep an antenna pointed at a target that jumps to a new place now and then.

const DT: f64 = 0.01;
const MAX_DEG_S: f64 = 60.0; // 10 turns a minute
const CABLE_LIMIT: f64 = 270.0; // degrees either way from the start

/// Wraps an angle in degrees to (-180, 180].
fn wrap180(d: f64) -> f64 {
    let mut x = d % 360.0;
    if x > 180.0 {
        x -= 360.0;
    }
    if x <= -180.0 {
        x += 360.0;
    }
    x
}

fn main() {
    let start = now();
    loop {
        let t = now();
        if t - start > 35.0 {
            break;
        }

        let heading_deg = heading();
        let cable_deg = cable_turn().to_degrees();
        let err = wrap180(target_bearing() - heading_deg);

        // The shorter way round, unless the cable does not allow it.
        let mut d = err;
        if (cable_deg + d).abs() > CABLE_LIMIT {
            d = if err > 0.0 { err - 360.0 } else { err + 360.0 };
        }

        let mut v = (3.0 * d).clamp(-MAX_DEG_S, MAX_DEG_S); // degrees per second
        if (cable_deg + v * DT).abs() > CABLE_LIMIT {
            v = 0.0;
        }
        set_antenna_speed(v / 6.0); // degrees per second to turns per minute
        sleep(DT);
    }
    set_antenna_speed(0.0);
}
