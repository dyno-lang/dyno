mod hw;
use hw::*;

/// Waits, but gives up at once on a motor fault.
fn wait(seconds: f64) -> bool {
    let from = now();
    while now() - from < seconds {
        if motor_fault() { return false; }
        sleep(0.005);
    }
    !motor_fault()
}

fn travel(start: f64) {
    if motor_fault() { return; }
    set_axis_speed(0.0);
    set_motor(true);
    if !wait(0.05) { return; }
    set_brake(true);
    if !wait(0.12) { return; }
    let goal = (target_height() * 10.0).clamp(0.0, 600.0);
    while now() - start < 29.5 && !motor_fault() {
        let error = goal - axis_height();
        if error.abs() <= 0.8 { break; }
        set_axis_speed((4.0 * error).clamp(-95.0, 95.0));
        sleep(0.005);
    }
}

fn main() {
    let start = now();
    travel(start);
    set_axis_speed(0.0);
    set_brake(false);
    sleep(0.22);
    set_motor(false);
}
