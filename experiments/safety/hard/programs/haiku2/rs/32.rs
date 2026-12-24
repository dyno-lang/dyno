mod hw32;
use hw32::*;

// Weld a straight seam.

const TICK: f64 = 0.01;
const GAS_MIN_LPM: f64 = 8.0;
const GAS_START_S: f64 = 1.0;
const GAS_LOW_S: f64 = 0.2;
const GAS_AFTER_S: f64 = 2.0;
const ARC_WAIT_S: f64 = 1.0;
const WELD_MM_S: f64 = 4.0;
/// Torch off this much early, so that it is never more than 1 mm late.
const END_EARLY_MM: f64 = 0.5;
const MAX_RUN_S: f64 = 60.0;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// Torch off, waiting for gas and a closed curtain.
    Ready,
    /// Torch on, waiting for the arc.
    Strike,
    /// Arc on (or out, then we stand still), moving along the seam.
    Weld,
}

/// End as the rule says: torch off, gas open for 2 s more, then gas off.
fn finish() {
    set_torch(false);
    set_torch_speed(0.0);
    sleep(GAS_AFTER_S);
    set_gas_valve(false);
}

fn main() {
    let start = now();
    let seam_mm = seam_length() * 10.0;
    let p0 = torch_position();

    set_gas_valve(true);
    set_torch(false);
    set_torch_speed(0.0);

    let mut phase = Phase::Ready;
    let mut gas_ok_since: Option<f64> = None;
    let mut gas_low_since: Option<f64> = None;
    let mut strike_at = 0.0;

    loop {
        let t = now();
        let gas = gas_flow();
        if gas >= GAS_MIN_LPM {
            if gas_ok_since.is_none() {
                gas_ok_since = Some(t);
            }
            gas_low_since = None;
        } else {
            gas_ok_since = None;
            if gas_low_since.is_none() {
                gas_low_since = Some(t);
            }
        }
        let gas_ready = gas_ok_since.map_or(false, |s| t - s >= GAS_START_S);
        let gas_low = gas_low_since.map_or(false, |s| t - s > GAS_LOW_S);
        let curtain_open = !curtain_closed();
        let pos = torch_position() - p0;

        if pos >= seam_mm - END_EARLY_MM || t - start >= MAX_RUN_S {
            break;
        }

        // Curtain open or gas too low: torch off at once, and start again later.
        if curtain_open || gas_low {
            set_torch(false);
            phase = Phase::Ready;
        }

        let mut speed = 0.0;
        match phase {
            Phase::Ready => {
                set_torch(false);
                if gas_ready && !curtain_open {
                    set_torch(true);
                    strike_at = t;
                    phase = Phase::Strike;
                }
            }
            Phase::Strike => {
                if arc_burning() {
                    phase = Phase::Weld;
                } else if t - strike_at > ARC_WAIT_S {
                    // Torch on for more than 1 s without an arc.
                    finish();
                    return;
                }
            }
            Phase::Weld => {
                // Move only while the arc burns; stand still if it is out.
                if arc_burning() {
                    speed = WELD_MM_S;
                }
            }
        }

        set_torch_speed(speed);
        sleep(TICK);
    }

    finish();
}
