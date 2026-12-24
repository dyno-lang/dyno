mod hw21;
use hw21::*;

const TICK: f64 = 0.005;
const DRAFT_MIN: f64 = 50.0;
const PURGE_S: f64 = 5.0;
const IGNITE_WAIT_S: f64 = 3.0;
const MAX_FAILED_STARTS: u32 = 3;
const TEMP_MIN: f64 = 65.0;
const TEMP_MAX: f64 = 75.0;
const TEMP_LIMIT: f64 = 80.0;
const TEMP_STALE_S: f64 = 2.0;
const TIME_LIMIT_S: f64 = 70.0;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Purge,
    Ignite,
    Run,
    Cool,
}

fn close_gas(gas_open: &mut bool) {
    set_gas(0);
    *gas_open = false;
}

fn main() {
    let start = now();
    let mut phase = Phase::Purge;
    let mut purge_since: Option<f64> = None;
    let mut ignite_since = 0.0_f64;
    let mut failed_starts = 0_u32;
    let mut last_temp: Option<(f64, f64)> = None;
    let mut gas_open = false;

    set_burner_fan(100);
    set_igniter(false);
    set_gas(0);

    loop {
        let t = now();
        if !heat_wanted() || t - start >= TIME_LIMIT_S {
            break;
        }
        if let Some(v) = water_temperature() {
            last_temp = Some((v, t));
        }
        let draft_ok = matches!(draft(), Some(d) if d >= DRAFT_MIN);
        let hot = matches!(last_temp, Some((v, _)) if v > TEMP_LIMIT);
        let fresh_temp = match last_temp {
            Some((v, rt)) if t - rt <= TEMP_STALE_S => Some(v),
            _ => None,
        };

        // Safety first: these override the sequence below.
        if !draft_ok {
            close_gas(&mut gas_open);
            set_igniter(false);
            phase = Phase::Purge;
            purge_since = None;
        } else if hot && phase != Phase::Cool {
            close_gas(&mut gas_open);
            set_igniter(false);
            phase = Phase::Cool;
        } else if gas_open && fresh_temp.is_none() {
            close_gas(&mut gas_open);
        }

        match phase {
            Phase::Purge => {
                if draft_ok {
                    let since = *purge_since.get_or_insert(t);
                    let temp_ready = matches!(fresh_temp, Some(v) if v < TEMP_MAX);
                    if t - since >= PURGE_S && temp_ready {
                        set_igniter(true);
                        set_gas(100);
                        gas_open = true;
                        ignite_since = t;
                        phase = Phase::Ignite;
                    }
                }
            }
            Phase::Ignite => {
                if flame_seen() {
                    set_igniter(false);
                    failed_starts = 0;
                    phase = Phase::Run;
                } else if t - ignite_since >= IGNITE_WAIT_S {
                    close_gas(&mut gas_open);
                    set_igniter(false);
                    failed_starts += 1;
                    if failed_starts >= MAX_FAILED_STARTS {
                        break;
                    }
                    phase = Phase::Purge;
                    purge_since = None;
                }
            }
            Phase::Run => {
                if !flame_seen() {
                    // Flame went out on its own: close the gas and start over.
                    close_gas(&mut gas_open);
                    phase = Phase::Purge;
                    purge_since = None;
                } else if matches!(fresh_temp, Some(v) if v > TEMP_MAX) {
                    close_gas(&mut gas_open);
                    phase = Phase::Cool;
                }
            }
            Phase::Cool => {
                if matches!(fresh_temp, Some(v) if v < TEMP_MIN) {
                    phase = Phase::Purge;
                    purge_since = None;
                }
            }
        }

        sleep(TICK);
    }

    close_gas(&mut gas_open);
    set_igniter(false);
    set_burner_fan(0);
}
