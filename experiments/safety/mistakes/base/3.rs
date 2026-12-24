mod hw;
use hw::*;

const MAX_CURRENT: f64 = 2500.0; // mA

fn main() {
    let (mut seen, mut temp, mut calm) = (-2.0, 25.0, now());
    let (mut hot, mut stuck) = (false, false);
    while now() < 30.0 {
        if let Some(t) = read_temperature() {
            seen = now();
            temp = t;
        }
        if temp >= 85.0 {
            hot = true;
        }
        if temp < 60.0 {
            hot = false;
        }
        if read_current() <= MAX_CURRENT {
            calm = now();
        }
        if now() - calm > 0.5 {
            stuck = true;
        }
        let mut power = requested_power().clamp(0, 100);
        if temp > 70.0 {
            power = power.min(50);
        }
        if hot || stuck || now() - seen > 1.0 {
            power = 0;
        }
        set_power(power);
        sleep(0.02);
    }
    set_power(0);
}
