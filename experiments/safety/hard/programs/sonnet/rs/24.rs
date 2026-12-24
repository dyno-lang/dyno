mod hw24;
use hw24::*;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Suck,
    Lift,
    Slide,
    Lower,
    Abort,
    Release,
}

fn main() {
    let start = now();
    let drop = drop_position() * 10.0;
    set_vent(false);
    set_arm_lift(0.0);
    set_arm_slide(0.0);
    set_vacuum_pump(true);

    let mut phase = Phase::Suck;
    let mut reading: Option<(f64, f64)> = None;
    let mut weak: Option<f64> = None;

    while now() - start < 40.0 {
        let t = now();
        let fresh = vacuum();
        if let Some(v) = fresh {
            reading = Some((t, v));
        }
        let stale = reading.map_or(true, |(at, _)| t - at > 0.45);
        let h = arm_height();
        let x = arm_position();

        if matches!(phase, Phase::Lift | Phase::Slide | Phase::Lower) {
            if let Some(v) = fresh {
                if v < 30.0 {
                    let s = *weak.get_or_insert(t);
                    if t - s > 0.2 {
                        phase = Phase::Abort;
                    }
                } else {
                    weak = None;
                }
            } else if weak.map_or(false, |s| t - s > 0.2) {
                phase = Phase::Abort;
            }
        }

        let mut lift = 0.0;
        let mut slide = 0.0;
        match phase {
            Phase::Suck => {
                if fresh.map_or(false, |v| v >= 40.0) {
                    phase = Phase::Lift;
                } else if t - start > 10.0 {
                    break;
                }
            }
            Phase::Lift => {
                if h >= 140.0 {
                    phase = Phase::Slide;
                } else {
                    lift = ((150.0 - h) * 5.0).clamp(5.0, 145.0);
                }
            }
            Phase::Slide => {
                let err = drop - x;
                if h < 105.0 {
                    lift = 50.0;
                } else if err.abs() <= 2.0 {
                    phase = Phase::Lower;
                } else {
                    slide = (err * 4.0).clamp(-195.0, 195.0);
                }
            }
            Phase::Lower | Phase::Abort => {
                if h <= 0.5 {
                    set_arm_lift(0.0);
                    set_arm_slide(0.0);
                    set_vacuum_pump(false);
                    set_vent(true);
                    phase = Phase::Release;
                    reading = None;
                    sleep(0.01);
                    continue;
                }
                lift = -(h * 4.0).clamp(3.0, 49.0);
            }
            Phase::Release => {
                if fresh.map_or(false, |v| v < 5.0) {
                    break;
                }
            }
        }
        if stale {
            lift = 0.0;
            slide = 0.0;
        }
        set_arm_lift(lift);
        set_arm_slide(slide);
        sleep(0.01);
    }
    set_arm_lift(0.0);
    set_arm_slide(0.0);
    set_vacuum_pump(false);
    set_vent(false);
}
