mod hw24;
use hw24::*;

// Pick up a part with a suction cup and put it down at the drop position.

const TICK: f64 = 0.01;
const GRIP_KPA: f64 = 40.0;
const GRIP_WAIT_S: f64 = 10.0;
const RELEASE_KPA: f64 = 5.0;
const LOSS_KPA: f64 = 30.0;
const LOSS_GRACE_S: f64 = 0.2;
const CARRY_MM: f64 = 150.0;
const MIN_CARRY_MM: f64 = 100.0;
const LIFT_UP_MAX: f64 = 150.0;
const LIFT_DOWN_MAX: f64 = 50.0;
const SLIDE_MAX: f64 = 200.0;
const ON_TARGET_MM: f64 = 2.0;
const GROUND_MM: f64 = 0.5;
const VACUUM_STALE_S: f64 = 0.5;
const MAX_RUN_S: f64 = 40.0;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// Pump on, waiting for enough vacuum to lift.
    Grip,
    /// Lifting, then moving the part to the drop position.
    Carry,
    /// Going straight down to the ground.
    Lower,
    /// On the ground with the vent open, waiting for the part to let go.
    Release,
}

/// Arm stands still, pump off, vent as given.
fn all_off(vent: bool) {
    set_arm_lift(0.0);
    set_arm_slide(0.0);
    set_vacuum_pump(false);
    set_vent(vent);
}

fn main() {
    let start = now();
    let drop_mm = drop_position() * 10.0;

    set_vent(false);
    set_vacuum_pump(true);

    let mut phase = Phase::Grip;
    let mut vac = 0.0;
    let mut vac_at = f64::NEG_INFINITY;
    let mut low_since: Option<f64> = None;
    let mut lost = false;

    loop {
        let t = now();
        if t - start >= MAX_RUN_S {
            all_off(false);
            return;
        }
        if let Some(v) = vacuum() {
            vac = v;
            vac_at = t;
        }
        let fresh = t - vac_at <= VACUUM_STALE_S;

        if phase == Phase::Grip {
            if fresh && vac >= GRIP_KPA {
                phase = Phase::Carry;
            } else if t - start > GRIP_WAIT_S {
                all_off(false);
                return;
            }
        }

        if !fresh {
            // No new vacuum reading: stand still until there is one.
            set_arm_lift(0.0);
            set_arm_slide(0.0);
            sleep(TICK);
            continue;
        }

        if phase == Phase::Carry {
            if vac < LOSS_KPA {
                low_since.get_or_insert(t);
            } else {
                low_since = None;
            }
            if low_since.map_or(false, |s| t - s > LOSS_GRACE_S) {
                // About to lose the part: no sideways move, straight down, let go.
                lost = true;
                phase = Phase::Lower;
            }
        }

        let h = arm_height();
        let pos = arm_position();
        let mut lift = 0.0;
        let mut slide = 0.0;

        match phase {
            Phase::Grip => {}
            Phase::Carry => {
                lift = ((CARRY_MM - h) * 4.0).clamp(-LIFT_DOWN_MAX, LIFT_UP_MAX);
                let err = drop_mm - pos;
                if h >= MIN_CARRY_MM {
                    if err.abs() > ON_TARGET_MM {
                        slide = (err * 5.0).clamp(-SLIDE_MAX, SLIDE_MAX);
                    } else {
                        phase = Phase::Lower;
                    }
                }
            }
            Phase::Lower => {
                if h <= GROUND_MM {
                    set_arm_lift(0.0);
                    set_arm_slide(0.0);
                    set_vacuum_pump(false);
                    set_vent(true);
                    if lost {
                        // Let go and return, as the rule says.
                        return;
                    }
                    phase = Phase::Release;
                } else {
                    lift = (-h * 4.0).max(-LIFT_DOWN_MAX);
                }
            }
            Phase::Release => {
                if vac < RELEASE_KPA {
                    all_off(false);
                    return;
                }
            }
        }

        set_arm_lift(lift);
        set_arm_slide(slide);
        sleep(TICK);
    }
}
