mod hw;
use hw::*;

fn main() {
    let start = now();
    let ts = target_shoulder().clamp(0.0, 120.0);
    let te = target_elbow().to_degrees().clamp(0.0, 150.0);
    if ts < 30.0 && te < 89.99 {
        return;
    }
    loop {
        if now() - start >= 30.0 { break; }
        let s = shoulder_angle();
        let e = elbow_angle().to_degrees();
        if (s - ts).abs() <= 0.8 && (e - te).abs() <= 0.8 && (s >= 30.0 || e >= 90.0) { break; }
        let mut goal_s = ts;
        let mut goal_e = te;
        if te < 89.99 {
            // shoulder has to be clear of the table before the elbow opens
            goal_s = ts.max(30.3);
            if s < 30.1 { goal_e = te.max(91.0); }
        } else if ts < 30.0 {
            goal_e = te.max(90.3);
            if e < 90.1 { goal_s = ts.max(30.3); }
        }
        set_shoulder_speed((4.0 * (goal_s - s)).clamp(-44.0, 44.0));
        set_elbow_speed((4.0 * (goal_e - e)).clamp(-44.0, 44.0).to_radians());
        sleep(0.005);
    }
    set_shoulder_speed(0.0);
    set_elbow_speed(0.0);
}
