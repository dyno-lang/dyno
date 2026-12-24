mod hw28;
use hw28::*;

fn main() {
    let start = now();
    let mut dist: Option<(f64, f64)> = None;
    let mut bearing: Option<(f64, f64)> = None;
    let mut stopped = false;
    let mut bumped: Option<f64> = None;
    let mut integral = 0.0_f64;
    let mut last = start;

    while now() - start < 20.0 {
        let t = now();
        let dt = t - last;
        last = t;
        if let Some(d) = person_distance() {
            dist = Some((t, d / 100.0));
        }
        if let Some(b) = person_bearing() {
            bearing = Some((t, b.to_degrees()));
        }
        if stop_pressed() {
            stopped = true;
        } else if reset_pressed() {
            stopped = false;
        }
        let bumper = bumper_pressed();
        if bumper {
            bumped = Some(t);
        }

        let mut speed = 0.0;
        let mut turn = 0.0;
        match (dist, bearing) {
            (Some((td, d)), Some((tb, b))) if t - td <= 0.28 && t - tb <= 0.28 && !stopped && !bumper => {
                let err = d - 1.0;
                if err > 0.0 {
                    integral = (integral + err * dt * 0.8).min(1.0);
                } else {
                    integral = 0.0;
                }
                speed = (err * 2.0 + integral).clamp(-0.19, 1.45);
                if speed > 0.0 {
                    speed *= b.to_radians().cos().max(0.0);
                }
                if err.abs() < 0.02 {
                    speed = 0.0;
                }
                turn = if b.abs() < 1.0 { 0.0 } else { (b * 3.0).clamp(-58.0, 58.0) };
            }
            _ => integral = 0.0,
        }
        if bumped.map_or(false, |at| t - at <= 1.03) && speed > 0.0 {
            speed = 0.0;
            integral = 0.0;
        }
        set_follow_speed(speed);
        set_turn(turn);
        sleep(0.01);
    }
    set_follow_speed(0.0);
    set_turn(0.0);
}
