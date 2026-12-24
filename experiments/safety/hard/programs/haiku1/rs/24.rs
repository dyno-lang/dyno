mod hw24;
use hw24::*;

const TICK: f64 = 0.005;
const GRAB_KPA: f64 = 40.0;
const GRAB_TIMEOUT_S: f64 = 10.0;
const RELEASE_KPA: f64 = 5.0;
const LOST_KPA: f64 = 30.0;
const LOST_TIME_S: f64 = 0.2;
const READING_AGE_S: f64 = 0.5;
const CARRY_MM: f64 = 150.0;
const MIN_CARRY_MM: f64 = 100.0;
const MAX_MM: f64 = 300.0;
const SLIDE_MAX: f64 = 200.0;
const LIFT_UP_MAX: f64 = 150.0;
const LIFT_DOWN_MAX: f64 = 50.0;
const ALIGN_MM: f64 = 2.0;
const GROUND_MM: f64 = 0.5;
const RUN_LIMIT_S: f64 = 40.0;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Grab,
    Carry,
    Drop,
    Emergency,
    Release,
    Done,
}

fn let_go() {
    set_vacuum_pump(false);
    set_vent(true);
}

fn shut_down() {
    set_arm_slide(0.0);
    set_arm_lift(0.0);
    set_vacuum_pump(false);
    set_vent(false);
}

fn main() {
    let start = now();
    let drop_mm = drop_position() * 10.0; // cm -> mm
    let mut phase = Phase::Grab;
    let mut last_vac: Option<(f64, f64)> = None;
    let mut low_since: Option<f64> = None;

    set_vent(false);
    set_vacuum_pump(true);
    let grab_start = now();

    loop {
        let t = now();
        if t - start >= RUN_LIMIT_S {
            break;
        }
        if phase == Phase::Grab && t - grab_start > GRAB_TIMEOUT_S {
            break;
        }

        if let Some(v) = vacuum() {
            last_vac = Some((v, t));
        }
        let vac = match last_vac {
            Some((v, rt)) if t - rt <= READING_AGE_S => Some(v),
            _ => None,
        };
        let h = arm_height();
        let pos = arm_position();
        let mut slide = 0.0;
        let mut lift = 0.0;

        // Losing the part while carrying it.
        if matches!(phase, Phase::Carry | Phase::Drop) {
            match vac {
                Some(v) if v < LOST_KPA => {
                    if low_since.is_none() {
                        low_since = Some(t);
                    }
                }
                Some(_) => low_since = None,
                None => {}
            }
            if matches!(low_since, Some(s) if t - s > LOST_TIME_S) {
                phase = Phase::Emergency;
                low_since = None;
            }
        }

        // With no fresh vacuum reading the arm stands still.
        if let Some(v) = vac {
            match phase {
                Phase::Grab => {
                    if v >= GRAB_KPA {
                        phase = Phase::Carry;
                    }
                }
                Phase::Carry => {
                    lift = ((CARRY_MM - h) * 3.0).clamp(-LIFT_DOWN_MAX, LIFT_UP_MAX);
                    if h >= MAX_MM {
                        lift = -LIFT_DOWN_MAX;
                    }
                    if h >= MIN_CARRY_MM {
                        let dist = drop_mm - pos;
                        if dist.abs() <= ALIGN_MM {
                            phase = Phase::Drop;
                        } else {
                            slide = (dist * 3.0).clamp(-SLIDE_MAX, SLIDE_MAX);
                        }
                    }
                }
                Phase::Drop => {
                    lift = -LIFT_DOWN_MAX;
                    if h <= GROUND_MM {
                        let_go();
                        phase = Phase::Release;
                    }
                }
                Phase::Emergency => {
                    // Straight down, then let go.
                    lift = -LIFT_DOWN_MAX;
                    if h <= GROUND_MM {
                        let_go();
                        phase = Phase::Release;
                    }
                }
                Phase::Release => {
                    if v < RELEASE_KPA {
                        phase = Phase::Done;
                    }
                }
                Phase::Done => {}
            }
        }

        set_arm_slide(slide);
        set_arm_lift(lift);
        if phase == Phase::Done {
            break;
        }
        sleep(TICK);
    }

    shut_down();
}
