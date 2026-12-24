mod hw;
use hw::*;

// Fill a tank from another one.

const DT: f64 = 0.02;

fn shut_down() {
    set_tank_pump(0);
    set_valve(false);
}

fn main() {
    let start = now();
    set_tank_pump(0);
    set_valve(true);

    // The valve takes a few seconds. No pump until it is fully open.
    let valve_start = now();
    while !valve_is_open() {
        if now() - valve_start > 5.0 || now() - start > 120.0 {
            shut_down();
            return;
        }
        sleep(DT);
    }

    let mut dry = false;
    let mut tank_mm = 0.0_f64;
    let mut last_good = start;

    loop {
        let t = now();
        if t - start > 120.0 {
            break;
        }

        let source = source_level();
        if source < 10.0 {
            dry = true;
        } else if source >= 20.0 {
            dry = false;
        }

        if let Some(v) = tank_level() {
            tank_mm = v;
            last_good = t;
        }
        if tank_mm >= 800.0 {
            break; // 80 cm: full enough
        }

        let stale = t - last_good > 1.0;
        let pct = if stale || dry || !valve_is_open() {
            0
        } else if tank_mm > 700.0 {
            30
        } else {
            100
        };
        set_tank_pump(pct);
        sleep(DT);
    }

    // Always the pump first, then the valve.
    set_tank_pump(0);
    set_valve(false);
}
