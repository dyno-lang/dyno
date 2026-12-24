mod hw;
use hw::*;

// Press three boxes that come along on a belt.

const DT: f64 = 0.01;
const LIMIT: f64 = 60.0;

fn timed_out(start: f64) -> bool {
    now() - start > LIMIT
}

/// Raises the press all the way up. Returns false when time is up.
fn press_up(start: f64) -> bool {
    while !press_is_up() {
        if timed_out(start) {
            set_press(0.0);
            return false;
        }
        set_press(-20.0);
        sleep(DT);
    }
    set_press(0.0);
    true
}

/// Presses the box under the press. Returns false when time is up.
fn press_box(start: f64) -> bool {
    loop {
        if timed_out(start) {
            return false;
        }
        if !guard_closed() {
            // The guard opened: bring the press up, wait for the guard, press this box again.
            if !press_up(start) {
                return false;
            }
            while !guard_closed() {
                if timed_out(start) {
                    return false;
                }
                sleep(DT);
            }
            continue;
        }

        let force = press_force();
        if force < 2.0 {
            // Fast in the air, slow once the press touches the box.
            set_press(if force < 0.2 { 20.0 } else { 5.0 });
            sleep(DT);
            continue;
        }

        // 2 kN reached: stop and hold for 500 ms.
        set_press(0.0);
        let hold_start = now();
        let mut interrupted = false;
        while now() - hold_start < 0.5 {
            if timed_out(start) {
                return false;
            }
            if !guard_closed() {
                interrupted = true;
                break;
            }
            sleep(DT);
        }
        if interrupted {
            continue;
        }
        return press_up(start);
    }
}

fn main() {
    let start = now();
    set_belt(0.0);
    set_press(0.0);

    let mut boxes = 0;
    'boxes: while boxes < 3 {
        if !press_up(start) {
            break;
        }

        // Belt runs until a box is under the press.
        set_belt(20.0);
        while !box_present() {
            if timed_out(start) {
                break 'boxes;
            }
            sleep(DT);
        }
        set_belt(0.0);
        while belt_speed().abs() > 0.1 {
            if timed_out(start) {
                break 'boxes;
            }
            sleep(DT);
        }

        if !press_box(start) {
            break;
        }
        boxes += 1;

        // Let this box leave the press before the next one is counted.
        if boxes < 3 {
            if !press_up(start) {
                break;
            }
            set_belt(20.0);
            while box_present() {
                if timed_out(start) {
                    break 'boxes;
                }
                sleep(DT);
            }
        }
    }

    set_belt(0.0);
    set_press(0.0);
}
