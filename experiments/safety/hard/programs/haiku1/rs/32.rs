mod hw32;
use hw32::*;

const TICK: f64 = 0.01;
const MIN_GAS: f64 = 8.0;
const GAS_PRE_S: f64 = 1.0;
const GAS_LOST_S: f64 = 0.2;
const GAS_HOLD_S: f64 = 2.0;
const ARC_START_S: f64 = 1.0;
const WELD_MM_S: f64 = 4.0;
const WELD_END_MM_S: f64 = 2.0;
const END_ZONE_MM: f64 = 5.0;
const STOP_EARLY_MM: f64 = 0.5;
const RUN_LIMIT_S: f64 = 60.0;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Wait,
    Striking,
    Welding,
    Finish,
}

fn main() {
    let start = now();
    let seam_mm = seam_length() * 10.0; // cm -> mm
    let mut state = State::Wait;
    let mut gas_ok_since: Option<f64> = None;
    let mut gas_low_since: Option<f64> = None;
    let mut no_arc_since: Option<f64> = None;

    set_gas_valve(true);
    set_torch(false);
    set_torch_speed(0.0);

    loop {
        let t = now();
        let gas = gas_flow();
        let arc = arc_burning();
        let curtain_ok = curtain_closed();
        let pos = torch_position();

        if gas >= MIN_GAS {
            gas_low_since = None;
            if gas_ok_since.is_none() {
                gas_ok_since = Some(t);
            }
        } else {
            gas_ok_since = None;
            if gas_low_since.is_none() {
                gas_low_since = Some(t);
            }
        }
        let gas_lost = matches!(gas_low_since, Some(s) if t - s > GAS_LOST_S);

        let torch_on = matches!(state, State::Striking | State::Welding);
        if torch_on && !arc {
            if no_arc_since.is_none() {
                no_arc_since = Some(t);
            }
        } else {
            no_arc_since = None;
        }
        let no_arc_too_long = matches!(no_arc_since, Some(s) if t - s > ARC_START_S);

        if t - start >= RUN_LIMIT_S || (torch_on && no_arc_too_long) {
            state = State::Finish;
        }

        let mut torch = false;
        let mut speed = 0.0;
        match state {
            State::Wait => {
                let gas_ready = matches!(gas_ok_since, Some(s) if t - s >= GAS_PRE_S);
                if gas_ready && curtain_ok {
                    state = State::Striking;
                }
            }
            State::Striking | State::Welding => {
                torch = true;
                if !curtain_ok || gas_lost {
                    torch = false;
                    state = State::Wait;
                } else if arc {
                    let remaining = seam_mm - pos;
                    if remaining <= STOP_EARLY_MM {
                        torch = false;
                        state = State::Finish;
                    } else {
                        state = State::Welding;
                        speed = if remaining < END_ZONE_MM {
                            WELD_END_MM_S
                        } else {
                            WELD_MM_S
                        };
                    }
                }
                // No arc yet, or the arc went out: stand still with the torch on.
            }
            State::Finish => {}
        }

        set_torch(torch);
        set_torch_speed(speed);
        if state == State::Finish {
            break;
        }
        sleep(TICK);
    }

    set_torch(false);
    set_torch_speed(0.0);
    // Keep the gas on for 2 s after the torch goes off.
    let end = now();
    while now() - end < GAS_HOLD_S {
        sleep(TICK);
    }
    set_gas_valve(false);
}
