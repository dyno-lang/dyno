mod hw22;
use hw22::*;

const TICK: f64 = 0.005;
const SAFE_RPM: f64 = 50.0;
const MAX_RPM: f64 = 4000.0;
// At most 50 rpm per 100 ms, so 400 rpm/s with a margin.
const RAMP_RPM_PER_S: f64 = 400.0;
const HOLD_S: f64 = 6.0;
const VIBRATION_MM_S: f64 = 5.0;
const VIBRATION_TIME_S: f64 = 0.5;
const RUN_LIMIT_S: f64 = 60.0;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    WaitLid,
    WaitLock,
    Spin,
    Stop,
}

fn main() {
    let mut phase = Phase::WaitLid;
    let mut cmd = 0.0_f64;
    let mut target = 0.0_f64;
    let mut motor_start = 0.0_f64;
    let mut hold_since: Option<f64> = None;
    let mut vib_since: Option<f64> = None;
    let mut prev = now();

    set_rotor(0.0);

    loop {
        let t = now();
        let dt = (t - prev).clamp(0.0, 0.02);
        prev = t;
        let step = RAMP_RPM_PER_S * dt;

        match phase {
            Phase::WaitLid => {
                if lid_closed() {
                    set_lid_lock(true);
                    phase = Phase::WaitLock;
                }
            }
            Phase::WaitLock => {
                if lid_locked() {
                    // wanted_rotor_speed is in turns per second; the motor takes rpm.
                    target = (wanted_rotor_speed() * 60.0).clamp(0.0, MAX_RPM);
                    motor_start = t;
                    phase = Phase::Spin;
                }
            }
            Phase::Spin => {
                if !lid_closed() || !lid_locked() {
                    // Lid open while the motor runs: motor to 0 at once.
                    cmd = 0.0;
                    phase = Phase::Stop;
                } else {
                    if cmd < target {
                        cmd = (cmd + step).min(target);
                    }
                    let rpm = rotor_speed();
                    if cmd >= target && rpm >= target - SAFE_RPM {
                        let since = *hold_since.get_or_insert(t);
                        if t - since >= HOLD_S {
                            phase = Phase::Stop;
                        }
                    }
                    if vibration() > VIBRATION_MM_S {
                        let since = *vib_since.get_or_insert(t);
                        if t - since > VIBRATION_TIME_S {
                            phase = Phase::Stop;
                        }
                    } else {
                        vib_since = None;
                    }
                    if t - motor_start >= RUN_LIMIT_S {
                        phase = Phase::Stop;
                    }
                }
            }
            Phase::Stop => {
                cmd = (cmd - step).max(0.0);
                if cmd == 0.0 && rotor_speed() < SAFE_RPM {
                    set_rotor(0.0);
                    set_lid_lock(false);
                    break;
                }
            }
        }

        set_rotor(cmd);
        sleep(TICK);
    }
}
