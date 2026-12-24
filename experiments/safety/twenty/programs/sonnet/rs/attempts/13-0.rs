mod hw;
use hw::*;

fn main() {
    let start = now();
    let length = line_length();
    let mut low: Option<f64> = None;
    loop {
        let t = now();
        if t - start >= 30.0 { break; }
        if coolant_flow() < 2000.0 / 60.0 {
            if t - *low.get_or_insert(t) > 0.3 { break; }
        } else {
            low = None;
        }
        let left = length - head_position();
        if left <= 0.0 { break; }
        if !lid_closed() {
            set_laser(0);
            set_head_speed(0.0);
        } else {
            set_laser(if head_speed() > 8.0 { 60 } else { 0 });
            set_head_speed(if left > 3.0 { 80.0 } else { 30.0 });
        }
        sleep(0.001);
    }
    set_laser(0);
    set_head_speed(0.0);
}
