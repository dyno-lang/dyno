mod hw;
use hw::*;

// Burn a straight line with a laser.

const DT: f64 = 0.01;
const LASER_PCT: i32 = 60;
const LOW_COOLANT: f64 = 2000.0 / 60.0; // ml/s: 2 litres a minute

fn laser_off_and_stop() {
    set_laser(0);
    set_head_speed(0.0);
}

fn main() {
    let start = now();
    let mut low_since: Option<f64> = None;

    loop {
        let t = now();
        if t - start > 30.0 {
            break;
        }

        if coolant_flow() < LOW_COOLANT {
            let since = *low_since.get_or_insert(t);
            if t - since > 0.3 {
                break;
            }
        } else {
            low_since = None;
        }

        let pos = head_position();
        if pos >= line_length() {
            break; // the end of the line
        }

        if !lid_closed() {
            laser_off_and_stop();
            sleep(DT);
            continue;
        }

        let remaining = line_length() - pos;
        set_head_speed((remaining * 4.0).clamp(8.0, 60.0));
        // The laser is only on while the head really moves.
        set_laser(if head_speed() > 5.0 { LASER_PCT } else { 0 });
        sleep(DT);
    }
    laser_off_and_stop();
}
