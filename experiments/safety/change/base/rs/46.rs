mod hw46;
use hw46::*;

fn main() {
    let start = now();
    while now() - start < 30.0 {
        let up = up_pressed();
        let down = down_pressed();
        let under = something_under_bed();
        let h = bed_height();
        let back = back_angle().to_degrees();
        let lowering = down && !up;

        let mut target = target_back_angle().clamp(0.0, 70.0);
        if h < 401.5 || lowering {
            target = target.min(44.7);
        }
        let err = target - back;
        let back_speed = if err.abs() < 0.15 { 0.0 } else { (err * 3.0).clamp(-4.9, 4.9) };

        let bed_speed = if up && !down {
            ((799.0 - h) * 8.0).clamp(0.0, 39.0)
        } else if lowering && !under {
            let floor = if back > 45.0 { 400.5 } else { 301.0 };
            -((h - floor) * 8.0).clamp(0.0, 39.0)
        } else {
            0.0
        };

        set_bed_height_speed(bed_speed);
        set_back_speed(back_speed);
        sleep(0.01);
    }
    set_bed_height_speed(0.0);
    set_back_speed(0.0);
}
