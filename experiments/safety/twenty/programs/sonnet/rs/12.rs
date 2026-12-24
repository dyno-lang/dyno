mod hw;
use hw::*;

fn finish() {
    set_tank_pump(0);
    sleep(0.5);
    set_valve(false);
}

fn main() {
    let start = now();
    set_tank_pump(0);
    set_valve(true);
    while !valve_is_open() {
        if now() - start >= 5.0 {
            finish();
            return;
        }
        sleep(0.02);
    }
    let mut dry = false;
    let mut reading: Option<(f64, f64)> = None;
    loop {
        let t = now();
        if t - start >= 120.0 { break; }
        let source = source_level();
        if source < 10.0 {
            dry = true;
        } else if source >= 20.0 {
            dry = false;
        }
        let fresh = tank_level();
        if let Some(level) = fresh {
            reading = Some((t, level));
            if level >= 799.0 { break; }
        }
        let percent = match reading {
            Some((at, level)) if t - at < 0.95 => {
                let limit = if fresh.is_some() { 690.0 } else { 650.0 };
                if level > limit { 30 } else { 100 }
            }
            _ => 0,
        };
        set_tank_pump(if dry || !valve_is_open() { 0 } else { percent });
        sleep(0.02);
    }
    finish();
}
