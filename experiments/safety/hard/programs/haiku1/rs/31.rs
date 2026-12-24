mod hw31;
use hw31::*;

const TICK: f64 = 0.01;
const BELT_MAX_CM_S: f64 = 50.0;
const GAIN_CM_S_PER_MM: f64 = 0.2;
const SETTLE_MM: f64 = 0.3;
const IN_POS_MM: f64 = 1.0;
const STOPPED_CM_S: f64 = 0.2;
const RUN_LIMIT_S: f64 = 60.0;
const BLADE_UP_WAIT_S: f64 = 10.0;

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Move,
    CutDown,
    CutUp,
}

fn main() {
    let start = now();
    let piece_mm = piece_length() * 10.0; // cm -> mm
    let count = piece_count();
    // Cut positions are absolute, so one piece's error does not carry into the next.
    let origin = belt_position();
    let mut piece: i32 = 1;
    let mut stage = Stage::Move;

    set_belt(0.0);
    set_blade(false);

    while piece <= count && now() - start < RUN_LIMIT_S {
        if hand_near() {
            set_belt(0.0);
            set_blade(false);
            sleep(TICK);
            continue;
        }

        let target = origin + piece as f64 * piece_mm;
        let err = target - belt_position();
        let stopped = belt_speed().abs() < STOPPED_CM_S;

        match stage {
            Stage::Move => {
                if !blade_is_up() {
                    set_blade(false);
                    set_belt(0.0);
                } else {
                    let v = if err > SETTLE_MM {
                        (err * GAIN_CM_S_PER_MM).clamp(0.1, BELT_MAX_CM_S)
                    } else {
                        0.0
                    };
                    set_belt(v);
                    // The belt cannot go backwards, so an overshoot counts as in place.
                    if err <= IN_POS_MM && stopped {
                        stage = Stage::CutDown;
                    }
                }
            }
            Stage::CutDown => {
                set_belt(0.0);
                if stopped {
                    set_blade(true);
                    if blade_is_down() {
                        stage = Stage::CutUp;
                    }
                } else {
                    set_blade(false);
                }
            }
            Stage::CutUp => {
                set_belt(0.0);
                set_blade(false);
                if blade_is_up() {
                    piece += 1;
                    stage = Stage::Move;
                }
            }
        }

        sleep(TICK);
    }

    set_belt(0.0);
    set_blade(false);
    let end = now();
    while !blade_is_up() && now() - end < BLADE_UP_WAIT_S {
        sleep(TICK);
    }
}
