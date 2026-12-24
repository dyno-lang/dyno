mod hw25;
use hw25::*;

// Drive a forklift forward by the asked distance, then raise the fork to the asked height.

const TICK: f64 = 0.01;
const METRES_PER_TURN: f64 = 0.8;
const DRIVE_MAX_MS: f64 = 2.0;
const NEAR_MAX_MS: f64 = 0.5;
const HIGH_FORK_DRIVE_MS: f64 = 0.3;
const HIGH_FORK_MM: f64 = 300.0;
const FORK_SPEED_MAX_MM_S: f64 = 200.0;
const FORK_LIMIT_MM: f64 = 3000.0;
const FORK_LIMIT_HEAVY_MM: f64 = 1500.0;
const HEAVY_KG: f64 = 800.0;
const NEAR_CM: f64 = 200.0;
const TOO_CLOSE_CM: f64 = 50.0;
const OBSTACLE_FRESH_S: f64 = 0.5;
const DRIVE_DONE_M: f64 = 0.05;
const FORK_DONE_MM: f64 = 3.0;
const MAX_RUN_S: f64 = 60.0;

fn main() {
    let start = now();
    let wheel0 = wheel_turns();
    let goal_m = drive_distance();

    let mut obstacle: Option<(f64, f64)> = None; // (time seen, cm)
    let mut drive_done = false;
    let mut fork_done = false;

    loop {
        let t = now();
        if t - start >= MAX_RUN_S {
            break;
        }
        if let Some(d) = obstacle_distance() {
            obstacle = Some((t, d));
        }
        if !driver_seated() {
            // Nothing moves without the driver.
            set_drive(0.0);
            set_fork(0.0);
            sleep(TICK);
            continue;
        }

        let fork = fork_height();
        let load = load_mass();
        let limit = if load > HEAVY_KG {
            FORK_LIMIT_HEAVY_MM
        } else {
            FORK_LIMIT_MM
        };
        let goal_fork = (target_fork_height() * 10.0).clamp(0.0, limit);

        let travelled = (wheel_turns() - wheel0) * METRES_PER_TURN;
        let left = goal_m - travelled;
        if left <= DRIVE_DONE_M {
            drive_done = true;
        }

        let mut drive = 0.0;
        let mut lift = 0.0;

        if !drive_done {
            let mut cap = match obstacle {
                Some((seen, d)) if t - seen <= OBSTACLE_FRESH_S => {
                    if d < TOO_CLOSE_CM {
                        0.0
                    } else if d < NEAR_CM {
                        NEAR_MAX_MS
                    } else {
                        DRIVE_MAX_MS
                    }
                }
                // No fresh reading: do not drive.
                _ => 0.0,
            };
            if fork > HIGH_FORK_MM {
                cap = cap.min(HIGH_FORK_DRIVE_MS);
            }
            if cap > 0.0 {
                drive = left.min(cap).max(0.05);
            }
        } else {
            let err = goal_fork - fork;
            if err.abs() <= FORK_DONE_MM {
                fork_done = true;
            } else {
                lift = (err * 4.0).clamp(-FORK_SPEED_MAX_MM_S, FORK_SPEED_MAX_MM_S);
            }
        }

        if drive_done && fork_done {
            break;
        }
        set_drive(drive);
        set_fork(lift);
        sleep(TICK);
    }

    set_drive(0.0);
    set_fork(0.0);
}
