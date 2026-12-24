mod hw;
use hw::*;

const LIMIT: f64 = 60.0;

fn stop_all() {
    set_belt(0.0);
    set_press(0.0);
}

/// Waits one step. False when the time is up.
fn tick(start: f64) -> bool {
    sleep(0.001);
    now() - start < LIMIT
}

fn raise(start: f64) -> bool {
    set_belt(0.0);
    while !press_is_up() {
        set_press(-20.0);
        if !tick(start) { return false; }
    }
    set_press(0.0);
    true
}

/// Presses the box under the press. Ok(false) means the guard opened and it has to be done again.
fn press(start: f64) -> Option<bool> {
    while !guard_closed() {
        if !tick(start) { return None; }
    }
    loop {
        if !guard_closed() {
            return if raise(start) { Some(false) } else { None };
        }
        let force = press_force();
        if force >= 2.0 { break; }
        set_press(if force > 0.1 { 4.0 } else { 19.0 });
        if !tick(start) { return None; }
    }
    set_press(0.0);
    let held = now();
    while now() - held < 0.5 {
        if !guard_closed() {
            return if raise(start) { Some(false) } else { None };
        }
        if !tick(start) { return None; }
    }
    if raise(start) { Some(true) } else { None }
}

fn run(start: f64) -> Option<()> {
    if !raise(start) { return None; }
    for number in 0..3 {
        // the box that was just pressed has to leave first
        if number > 0 {
            while box_present() {
                set_belt(20.0);
                if !tick(start) { return None; }
            }
        }
        while !box_present() {
            set_belt(20.0);
            if !tick(start) { return None; }
        }
        set_belt(0.0);
        while belt_speed().abs() > 0.01 {
            if !tick(start) { return None; }
        }
        while !press(start)? {}
    }
    Some(())
}

fn main() {
    let start = now();
    let _ = run(start);
    stop_all();
}
