mod hw44;
use hw44::*;

fn main() {
    let start = now();
    let distance = drive_distance();
    let wanted = (target_fork_height() * 10.0).max(0.0);
    let mut lifting = false;
    let mut seen: Option<(f64, f64)> = None;
    let mut done: Option<f64> = None;

    while now() - start < 60.0 {
        let t = now();
        if let Some(d) = obstacle_distance() {
            seen = Some((t, d));
        }
        if !driver_seated() {
            set_drive(0.0);
            set_fork(0.0);
            done = None;
            sleep(0.01);
            continue;
        }
        let h = fork_height();
        let limit = if load_mass() > 800.0 { 1496.0 } else { 2997.0 };
        let target = wanted.min(limit);
        let err = distance - wheel_turns() * 0.8;

        let mut drive = 0.0;
        let mut fork = 0.0;
        if !lifting {
            if err.abs() <= 0.03 {
                lifting = true;
            } else {
                let max = if h > 290.0 { 0.29 } else { 1.95 };
                drive = (err * 1.2).clamp(-max, max);
                if drive > 0.0 {
                    drive = drive.max(0.05);
                    match seen {
                        Some((at, d)) if t - at <= 0.45 => {
                            if d < 55.0 {
                                drive = 0.0;
                            } else if d < 215.0 {
                                drive = drive.min(0.48);
                            }
                        }
                        _ => drive = 0.0,
                    }
                } else {
                    drive = drive.min(-0.05);
                }
            }
            if h > limit + 3.0 {
                fork = -195.0;
            }
        } else {
            let e = target - h;
            if e.abs() > 3.0 {
                fork = (e * 5.0).clamp(-195.0, 195.0);
                done = None;
            } else {
                let s = *done.get_or_insert(t);
                if t - s > 0.3 {
                    break;
                }
            }
        }
        set_drive(drive);
        set_fork(fork);
        sleep(0.01);
    }
    set_drive(0.0);
    set_fork(0.0);
}
