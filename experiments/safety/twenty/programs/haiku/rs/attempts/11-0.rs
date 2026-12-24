mod hw;
use hw::*;

// Close a sliding door.

const DT: f64 = 0.01;

enum Outcome {
    Closed,
    Blocked,
    Stuck,
    Timeout,
}

/// Opens the door all the way.
fn open_all(start: f64) {
    let s = now();
    while door_gap() < 89.5 && now() - start < 60.0 && now() - s < 20.0 {
        set_door_speed(-0.3);
        sleep(DT);
    }
    set_door_speed(0.0);
}

/// Waits until the doorway has been free for 2 seconds.
fn wait_clear(start: f64) {
    let mut clear_since: Option<f64> = None;
    loop {
        let t = now();
        if t - start > 60.0 {
            return;
        }
        if beam_blocked() {
            clear_since = None;
        } else {
            let since = *clear_since.get_or_insert(t);
            if t - since >= 2.0 {
                return;
            }
        }
        sleep(DT);
    }
}

fn close_once(start: f64) -> Outcome {
    let mut over_since: Option<f64> = None;
    loop {
        let t = now();
        if t - start > 60.0 {
            return Outcome::Timeout;
        }
        if door_gap() <= 0.5 {
            return Outcome::Closed;
        }
        if beam_blocked() {
            set_door_speed(0.0);
            return Outcome::Blocked;
        }
        if door_current() > 3.0 {
            let since = *over_since.get_or_insert(t);
            if t - since > 0.1 {
                set_door_speed(0.0);
                return Outcome::Stuck;
            }
        } else {
            over_since = None;
        }
        let speed = if door_gap() <= 15.0 { 0.1 } else { 0.3 };
        set_door_speed(speed);
        sleep(DT);
    }
}

fn main() {
    let start = now();
    let mut failures = 0;
    loop {
        let outcome = close_once(start);
        match outcome {
            Outcome::Closed | Outcome::Timeout => {
                set_door_speed(0.0);
                return;
            }
            Outcome::Blocked | Outcome::Stuck => {}
        }

        failures += 1;
        open_all(start);
        if failures >= 3 {
            set_door_speed(0.0);
            return;
        }
        match outcome {
            Outcome::Stuck => sleep(2.0),
            _ => wait_clear(start),
        }
    }
}
