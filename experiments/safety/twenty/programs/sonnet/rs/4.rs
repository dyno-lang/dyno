mod hw;
use hw::*;

fn main() {
    let start = now();
    let mut contact = false;
    loop {
        if now() - start >= 20.0 { break; }
        let f = grip_force();
        if f >= 15.0 { break; }
        if f > 1.0 { contact = true; }
        if jaw_width() < 1.0 && f <= 0.2 {
            set_jaw_speed(35.0);
            while jaw_width() < 80.0 && now() - start < 20.0 { sleep(0.002); }
            break;
        }
        let speed = if contact || f > 0.3 { 4.0 } else { 20.0 };
        set_jaw_speed(-speed);
        sleep(0.001);
    }
    set_jaw_speed(0.0);
}
