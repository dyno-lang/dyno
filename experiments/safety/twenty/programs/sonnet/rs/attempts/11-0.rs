mod hw;
use hw::*;

const LIMIT: f64 = 60.0;

fn speed() -> f64 {
    if door_gap() > 19.0 { 0.29 } else { 0.08 }
}

fn tick(start: f64) -> Option<()> {
    sleep(0.005);
    if now() - start < LIMIT { Some(()) } else { None }
}

fn open(start: f64) -> Option<()> {
    while door_gap() < 89.5 {
        set_door_speed(-speed());
        tick(start)?;
    }
    set_door_speed(0.0);
    Some(())
}

enum Outcome { Closed, Blocked, Stuck }

fn close(start: f64) -> Option<Outcome> {
    let mut over: Option<f64> = None;
    loop {
        if beam_blocked() {
            set_door_speed(0.0);
            return Some(Outcome::Blocked);
        }
        if door_gap() <= 0.4 {
            set_door_speed(0.0);
            return Some(Outcome::Closed);
        }
        let t = now();
        if door_current() > 3.0 {
            if t - *over.get_or_insert(t) > 0.1 {
                set_door_speed(0.0);
                return Some(Outcome::Stuck);
            }
        } else {
            over = None;
        }
        set_door_speed(speed());
        tick(start)?;
    }
}

fn run(start: f64) -> Option<()> {
    for _ in 0..3 {
        match close(start)? {
            Outcome::Closed => return Some(()),
            Outcome::Blocked => {
                open(start)?;
                let mut free = now();
                while now() - free < 2.0 {
                    if beam_blocked() { free = now(); }
                    tick(start)?;
                }
            }
            Outcome::Stuck => {
                open(start)?;
                let waiting = now();
                while now() - waiting < 2.0 {
                    tick(start)?;
                }
            }
        }
    }
    open(start)
}

fn main() {
    let start = now();
    let _ = run(start);
    set_door_speed(0.0);
}
