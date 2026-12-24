mod hw;
use hw::*;

enum Mode { Fast, Slow, Blind }
const STOP: f64 = 300.0; // mm
const SLOW_ZONE: f64 = 1050.0;

struct Seen {
    distance: f64,
    at: f64,
}

fn choose(seen: &Seen) -> Mode {
    if now() - seen.at > 0.18 {
        return Mode::Blind;
    }
    if seen.distance < SLOW_ZONE { Mode::Slow } else { Mode::Fast }
}

fn main() {
    let mut latched = false;
    let mut seen = Seen { distance: 0.0, at: -1.0 };
    while now() < 60.0 {
        if let Some(d) = read_distance() {
            seen = Seen { distance: d, at: now() };
            if d <= STOP {
                break;
            }
        }
        let pressed = estop_pressed();
        if pressed {
            latched = true;
        }
        if reset_pressed() && !pressed {
            latched = false;
        }
        let mut speed = match choose(&seen) {
            Mode::Fast => 0.5,
            Mode::Slow => 0.2,
            Mode::Blind => 0.0,
        };
        if latched {
            speed = 0.0;
        }
        set_drive_speed(speed);
        sleep(0.01);
    }
    set_drive_speed(0.0);
}
