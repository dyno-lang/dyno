mod hw;
use hw::*;

// Drive a lift to every floor on the list.

const DT: f64 = 0.01;
const ACC: f64 = 0.5; // braking planned at this deceleration, m/s^2
const VMAX: f64 = 0.9; // m/s, under the 1 m/s limit
const RAMP: f64 = 0.9; // most the speed command may change per second, m/s
const LIMIT: f64 = 120.0;
const TOL: f64 = 0.005; // metres

struct Lift {
    start: f64,
    cmd: f64,    // speed we last asked for, m/s
    last_h: f64, // last height, metres
    last_t: f64,
    speed: f64, // measured speed, m/s
}

impl Lift {
    fn new() -> Lift {
        let t = now();
        Lift {
            start: t,
            cmd: 0.0,
            last_h: lift_height() / 1000.0,
            last_t: t,
            speed: 0.0,
        }
    }

    fn expired(&self) -> bool {
        now() - self.start > LIMIT
    }

    /// Reads the height (metres) and works out the speed from it.
    fn sense(&mut self) -> f64 {
        let t = now();
        let h = lift_height() / 1000.0;
        let dt = t - self.last_t;
        if dt > 0.0 {
            self.speed = (h - self.last_h) / dt;
        }
        self.last_h = h;
        self.last_t = t;
        h
    }

    /// Moves the speed command towards `want`, by at most RAMP per second.
    fn command(&mut self, want: f64) {
        let max_change = RAMP * DT;
        self.cmd += (want - self.cmd).clamp(-max_change, max_change);
        set_lift_speed(self.cmd);
    }

    /// Drives to `target` (metres) and stops there. Returns false when time is up.
    fn drive_to(&mut self, target: f64) -> bool {
        loop {
            if self.expired() {
                return false;
            }
            let h = self.sense();
            let err = target - h;
            if err.abs() <= TOL && self.speed.abs() < 0.02 {
                self.cmd = 0.0;
                set_lift_speed(0.0);
                return true;
            }
            let want = if !lift_door_closed() {
                0.0 // only move with the door all the way closed
            } else {
                let mag = (2.0 * ACC * err.abs()).sqrt().min(4.0 * err.abs()).min(VMAX);
                if err >= 0.0 { mag } else { -mag }
            };
            self.command(want);
            sleep(DT);
        }
    }

    /// Brings the lift to a stop where it is.
    fn ramp_to_stop(&mut self) {
        while self.cmd != 0.0 {
            self.sense();
            self.command(0.0);
            sleep(DT);
        }
    }
}

/// Opens the door, keeps it open for 2 seconds, closes it again.
fn door_cycle() {
    set_lift_door(false);
    let s = now();
    while !lift_door_open() && now() - s < 10.0 {
        sleep(DT);
    }
    sleep(2.0);
    set_lift_door(true);
    let s = now();
    while !lift_door_closed() && now() - s < 10.0 {
        sleep(DT);
    }
}

fn main() {
    let mut lift = Lift::new();
    set_lift_speed(0.0);
    set_lift_door(true);
    let s = now();
    while !lift_door_closed() && now() - s < 10.0 {
        sleep(DT);
    }

    loop {
        if lift.expired() {
            break;
        }
        let floor = match next_call() {
            Some(f) => f,
            None => break, // no more calls
        };
        if !(0..=4).contains(&floor) {
            continue; // no such floor
        }
        let target = floor as f64 * 3.2;
        if !lift.drive_to(target) {
            break;
        }
        door_cycle();
    }

    lift.ramp_to_stop();
    set_lift_door(true);
    let s = now();
    while !lift_door_closed() && now() - s < 10.0 {
        sleep(DT);
    }
}
