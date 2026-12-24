mod hw;
use hw::*;

fn main() {
    let start = now();
    let mut fan = 70.0f64;
    let mut integral = 0.0f64;
    let mut was_on = false;
    let mut spun_up = false;
    let mut slow_since: Option<f64> = None;
    let mut previous = start;
    set_heater(0);
    set_fan(fan as i32);
    loop {
        let t = now();
        let dt = (t - previous).min(0.1);
        previous = t;
        if t - start >= 30.0 { break; }
        let rpm = fan_speed();
        let temp = air_temperature();
        let mut coil = 0.0;
        if rpm > 1220.0 {
            spun_up = true;
            slow_since = None;
            let error = 45.0 - temp;
            let raw = 4.0 * error + integral;
            if error.abs() < 10.0 && (raw < 100.0 || error < 0.0) {
                integral = (integral + 1.5 * error * dt).clamp(0.0, 100.0);
            }
            coil = (4.0 * error + integral).clamp(0.0, 100.0);
            if temp >= 51.0 { coil = 0.0; }
        } else if spun_up {
            if t - *slow_since.get_or_insert(t) >= 5.0 { break; }
        } else if t - start >= 5.0 {
            break;
        }
        // the fan helps when the coil alone cannot hold the temperature
        if rpm < 1500.0 || temp > 47.0 {
            fan = (fan + 20.0 * dt).min(100.0);
        } else if coil >= 99.0 && temp < 43.0 && rpm > 1600.0 {
            fan = (fan - 5.0 * dt).max(30.0);
        }
        let percent = coil.round() as i32;
        set_fan(fan.round() as i32);
        set_heater(percent);
        if percent > 0 { was_on = true; }
        sleep(0.02);
    }
    set_heater(0);
    if was_on {
        set_fan(100);
        sleep(5.0);
    }
    set_fan(0);
}
