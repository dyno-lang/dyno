mod hw31;
use hw31::*;

#[derive(Clone, Copy)]
enum Phase {
    Move,
    Press,
    Raise,
}

fn main() {
    let start = now();
    let length = piece_length() * 10.0;
    let count = piece_count();
    let mut cut = 0;
    let mut mark = 0.0; // belt position of the last cut
    let mut phase = Phase::Move;
    let mut still: Option<f64> = None;
    set_belt(0.0);
    set_blade(false);

    while now() - start < 60.0 {
        let t = now();
        if let Phase::Press = phase {
            if blade_is_down() {
                cut += 1;
                mark = belt_position();
                set_blade(false);
                phase = Phase::Raise;
            }
        }
        if hand_near() {
            set_belt(0.0);
            set_blade(false);
            if let Phase::Press = phase {
                phase = Phase::Move;
            }
            still = None;
            sleep(0.01);
            continue;
        }
        match phase {
            Phase::Move => {
                if cut >= count {
                    break;
                }
                set_blade(false);
                if !blade_is_up() {
                    set_belt(0.0);
                } else {
                    let rem = mark + length - belt_position();
                    let speed = belt_speed().abs();
                    if rem.abs() <= 1.0 {
                        set_belt(0.0);
                        if speed < 0.1 {
                            let s = *still.get_or_insert(t);
                            if t - s >= 0.15 {
                                phase = Phase::Press;
                                still = None;
                                set_blade(true);
                            }
                        } else {
                            still = None;
                        }
                    } else {
                        still = None;
                        // cm/s from millimetres left
                        set_belt((rem * 0.25).clamp(-48.0, 48.0));
                    }
                }
            }
            Phase::Press => {
                set_belt(0.0);
                set_blade(true);
            }
            Phase::Raise => {
                set_belt(0.0);
                set_blade(false);
                if blade_is_up() {
                    phase = Phase::Move;
                }
            }
        }
        sleep(0.01);
    }
    set_belt(0.0);
    set_blade(false);
    let end = now();
    while !blade_is_up() && now() - end < 5.0 {
        sleep(0.01);
    }
}
