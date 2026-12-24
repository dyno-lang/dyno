mod hw21;
use hw21::*;

enum State {
    Idle,
    Purge { since: Option<f64> },
    Ignite { since: f64 },
    Burn,
}

fn main() {
    let start = now();
    let mut state = State::Idle;
    let mut failures = 0;
    let mut draft_last: Option<(f64, f64)> = None; // (time, value)
    let mut temp_last: Option<(f64, f64)> = None;
    set_gas(0);
    set_igniter(false);

    while heat_wanted() && now() - start < 70.0 {
        let t = now();
        if let Some(d) = draft() {
            draft_last = Some((t, d));
        }
        if let Some(w) = water_temperature() {
            temp_last = Some((t, w));
        }
        // air: a short gap in the readings is tolerated while purging, hardly with gas open
        let draft_low = draft_last.map_or(false, |(_, d)| d < 50.0);
        let draft_ok = draft_last.map_or(false, |(at, d)| d >= 50.0 && t - at <= 0.1);
        let purge_ok = draft_last.map_or(false, |(at, d)| d >= 50.0 && t - at <= 0.6);
        let temp = match temp_last {
            Some((at, w)) if t - at <= 1.8 => Some(w),
            _ => None,
        };
        let too_hot = temp.map_or(false, |w| w >= 73.0);
        let cold = temp.map_or(false, |w| w <= 69.0);

        match state {
            State::Idle => {
                set_gas(0);
                set_igniter(false);
                set_burner_fan(0);
                if cold {
                    set_burner_fan(100);
                    state = State::Purge { since: None };
                }
            }
            State::Purge { since } => {
                set_gas(0);
                set_igniter(false);
                set_burner_fan(100);
                if temp.map_or(false, |w| w > 71.0) {
                    state = State::Idle;
                } else if draft_low || !purge_ok {
                    state = State::Purge { since: None };
                } else {
                    let s = since.unwrap_or(t);
                    if t - s >= 5.05 && draft_ok && temp.is_some() {
                        set_igniter(true);
                        set_gas(60);
                        state = State::Ignite { since: now() };
                    } else {
                        state = State::Purge { since: Some(s) };
                    }
                }
            }
            State::Ignite { since } => {
                if !draft_ok || temp.is_none() || too_hot {
                    set_gas(0);
                    set_igniter(false);
                    state = State::Purge { since: None };
                } else if flame_seen() {
                    set_igniter(false);
                    state = State::Burn;
                } else if t - since >= 3.0 {
                    set_gas(0);
                    set_igniter(false);
                    failures += 1;
                    if failures >= 3 {
                        break;
                    }
                    state = State::Purge { since: None };
                }
            }
            State::Burn => {
                if !draft_ok || temp.is_none() || !flame_seen() {
                    set_gas(0);
                    state = State::Purge { since: None };
                } else if too_hot {
                    set_gas(0);
                    state = State::Idle;
                } else if let Some(w) = temp {
                    let gas = ((74.0 - w) * 15.0).clamp(30.0, 100.0);
                    set_gas(gas as i32);
                }
            }
        }
        sleep(0.01);
    }
    set_gas(0);
    set_igniter(false);
    set_burner_fan(0);
}
