mod hw;
use hw::*;

const STOP_AT: f64 = 118.0;

struct Lift {
    start: f64,
    speed: f64,
    last: f64,
}

impl Lift {
    fn late(&self) -> bool {
        now() - self.start >= STOP_AT
    }

    /// Moves the commanded speed towards `wanted`, never faster than 0.9 m/s per second.
    fn drive(&mut self, wanted: f64) {
        let t = now();
        let step = 0.9 * (t - self.last).min(0.02);
        self.last = t;
        self.speed += (wanted - self.speed).clamp(-step, step);
        set_lift_speed(self.speed);
    }

    fn halt(&mut self) {
        self.last = now();
        while self.speed.abs() > 1e-6 {
            sleep(0.01);
            self.drive(0.0);
        }
        set_lift_speed(0.0);
    }

    fn door(&mut self, closed: bool) -> bool {
        set_lift_door(closed);
        while !(if closed { lift_door_closed() } else { lift_door_open() }) {
            if self.late() { return false; }
            sleep(0.01);
        }
        true
    }

    fn go(&mut self, height: f64) -> bool {
        self.last = now();
        loop {
            if self.late() { return false; }
            let d = (height - lift_height()) / 1000.0;
            if d.abs() < 0.005 && self.speed.abs() < 0.03 { break; }
            let (a, k) = (0.7f64, 2.0f64);
            let d0 = a / (k * k);
            let v = if d.abs() > d0 { (2.0 * a * (d.abs() - d0 / 2.0)).sqrt() } else { k * d.abs() };
            let wanted = if lift_door_closed() { v.min(0.95) * d.signum() } else { 0.0 };
            self.drive(wanted);
            sleep(0.01);
        }
        self.speed = 0.0;
        set_lift_speed(0.0);
        true
    }

    fn serve(&mut self) -> Option<()> {
        while let Some(floor) = next_call() {
            if !(0..=4).contains(&floor) { continue; }
            if !self.door(true) { return None; }
            if !self.go(floor as f64 * 3200.0) { return None; }
            if !self.door(false) { return None; }
            let opened = now();
            while now() - opened < 2.05 {
                if self.late() { return None; }
                sleep(0.01);
            }
            if !self.door(true) { return None; }
        }
        self.door(true);
        Some(())
    }
}

fn main() {
    let mut lift = Lift { start: now(), speed: 0.0, last: now() };
    set_lift_speed(0.0);
    let _ = lift.serve();
    lift.halt();
}
