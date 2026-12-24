mod hw;
use hw::*;

// Close the gripper on an object and hold it.

const DT: f64 = 0.005;

fn open_jaw_to(target: f64) {
    let start = now();
    while jaw_width() < target && now() - start < 10.0 {
        set_jaw_speed(40.0);
        sleep(DT);
    }
    set_jaw_speed(0.0);
}

fn main() {
    let start = now();
    loop {
        if now() - start > 20.0 {
            set_jaw_speed(0.0);
            return;
        }
        let width = jaw_width();
        let force = grip_force();
        if width < 1.0 && force <= 1.0 {
            // Closed on nothing: open up again.
            open_jaw_to(80.0);
            return;
        }
        if force >= 15.0 {
            // Holding the object: stop and keep the force it has.
            set_jaw_speed(0.0);
            return;
        }
        set_jaw_speed(if force > 1.0 { -5.0 } else { -40.0 });
        sleep(DT);
    }
}
