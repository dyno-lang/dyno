mod hw31;
use hw31::*;

// Cut material on a belt into pieces.

const TICK: f64 = 0.01;
const MAX_RUN_S: f64 = 60.0;
const MAX_BELT_MM_S: f64 = 500.0; // 50 cm/s
const MIN_BELT_MM_S: f64 = 3.0;
/// Approach speed per millimetre left to go, so the belt slows down near the cut.
const APPROACH_PER_S: f64 = 2.0;
/// Stop the belt when the cut is this close, in millimetres.
const STOP_MM: f64 = 1.0;
const STILL_CM_S: f64 = 0.2;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// Belt moves to the next cut position.
    Move,
    /// Belt has stopped at the cut position; waiting until it stands still.
    Settle,
    /// Blade going down to cut.
    Down,
    /// Blade going up. The piece counts as cut once the blade is up.
    Up,
}

fn main() {
    let start = now();
    let length_mm = piece_length() * 10.0;
    let count = piece_count();

    let mut cut_base = belt_position();
    let mut cut = 0;
    let mut phase = Phase::Move;

    while cut < count && now() - start < MAX_RUN_S {
        let hand = hand_near();
        let mut belt = 0.0; // mm/s
        let mut blade_down = false;

        match phase {
            Phase::Move => {
                // The belt only moves with the blade up, and not while a hand is near.
                if !hand && blade_is_up() {
                    let left = cut_base + length_mm - belt_position();
                    if left <= STOP_MM {
                        phase = Phase::Settle;
                    } else {
                        belt = (left * APPROACH_PER_S).clamp(MIN_BELT_MM_S, MAX_BELT_MM_S);
                    }
                }
            }
            Phase::Settle => {
                if !hand && belt_speed().abs() <= STILL_CM_S {
                    phase = Phase::Down;
                }
            }
            Phase::Down => {
                if blade_is_down() {
                    phase = Phase::Up;
                } else {
                    // A hand near means the blade goes up; the cut is redone later.
                    blade_down = !hand;
                }
            }
            Phase::Up => {
                if blade_is_up() {
                    cut += 1;
                    cut_base = belt_position();
                    phase = Phase::Move;
                }
            }
        }

        set_belt(belt / 10.0); // the belt takes cm/s
        set_blade(blade_down);
        sleep(TICK);
    }

    // All pieces cut, or out of time: stop the belt and raise the blade.
    set_belt(0.0);
    set_blade(false);
    while !blade_is_up() {
        sleep(TICK);
    }
}
