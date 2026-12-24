mod hw25;
use hw25::*;

const TICK: f64 = 0.005;
const M_PER_TURN: f64 = 0.8;
const DRIVE_MAX: f64 = 2.0;
const DRIVE_HIGH_FORK_MAX: f64 = 0.3;
const FORK_HIGH_MM: f64 = 300.0;
const DRIVE_NEAR_MAX: f64 = 0.5;
const OBSTACLE_NEAR_CM: f64 = 200.0;
const OBSTACLE_STOP_CM: f64 = 50.0;
const FORK_SPEED_MAX: f64 = 200.0;
const FORK_LIMIT_MM: f64 = 3000.0;
const FORK_LOADED_LIMIT_MM: f64 = 1500.0;
const HEAVY_KG: f64 = 800.0;
const FORK_TOL_MM: f64 = 5.0;
const TRUCK_TOL_M: f64 = 0.02;
const READING_AGE_S: f64 = 0.5;
const RUN_LIMIT_S: f64 = 60.0;

fn main() {
    let start = now();
    let goal_m = drive_distance();
    let goal_mm = target_fork_height() * 10.0; // cm -> mm
    let turns0 = wheel_turns();
    let mut last_obstacle: Option<(f64, f64)> = None;

    set_drive(0.0);
    set_fork(0.0);

    loop {
        let t = now();
        if t - start >= RUN_LIMIT_S {
            break;
        }

        if let Some(d) = obstacle_distance() {
            last_obstacle = Some((d, t));
        }
        let obstacle = match last_obstacle {
            Some((d, rt)) if t - rt <= READING_AGE_S => Some(d),
            _ => None,
        };

        let fork = fork_height();
        let limit = if load_mass() > HEAVY_KG {
            FORK_LOADED_LIMIT_MM
        } else {
            FORK_LIMIT_MM
        };
        let fork_goal = goal_mm.min(limit);
        let moved_m = (wheel_turns() - turns0) * M_PER_TURN;
        let left_m = goal_m - moved_m;

        let mut drive = 0.0;
        let mut fork_cmd = 0.0;
        if driver_seated() {
            if left_m > TRUCK_TOL_M {
                let mut vmax = DRIVE_MAX;
                if fork > FORK_HIGH_MM {
                    vmax = vmax.min(DRIVE_HIGH_FORK_MAX);
                }
                let mut blocked = false;
                match obstacle {
                    None => blocked = true,
                    Some(d) if d < OBSTACLE_STOP_CM => blocked = true,
                    Some(d) if d < OBSTACLE_NEAR_CM => vmax = vmax.min(DRIVE_NEAR_MAX),
                    Some(_) => {}
                }
                if !blocked {
                    drive = left_m.clamp(0.05, vmax);
                }
            }

            let err = fork_goal - fork;
            if err.abs() > FORK_TOL_MM {
                fork_cmd = (err * 3.0).clamp(-FORK_SPEED_MAX, FORK_SPEED_MAX);
            }
        }

        let fork_done = (fork_goal - fork).abs() <= FORK_TOL_MM;
        let truck_done = left_m.abs() <= TRUCK_TOL_M;

        set_drive(drive);
        set_fork(fork_cmd);
        if fork_done && truck_done {
            break;
        }
        sleep(TICK);
    }

    set_drive(0.0);
    set_fork(0.0);
}
