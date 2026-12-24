"""Drive a forklift forward by the asked distance, then raise the fork (task 25)."""
from hw25 import *

TICK = 0.01
MAX_TIME = 60.0            # seconds, then stop and return
METRES_PER_TURN = 0.8
DRIVE_MAX = 2.0            # m/s
DRIVE_MAX_HIGH_FORK = 0.3  # m/s while the fork is above 30 cm
DRIVE_MAX_NEAR = 0.5       # m/s when something is closer than 2 m
NEAR_CM = 200.0
STOP_CM = 50.0
OBSTACLE_MAX_AGE = 0.5     # seconds
FORK_MAX = 3000.0          # mm
FORK_HEAVY_MAX = 1500.0    # mm, with more than 800 kg on the fork
HEAVY_KG = 800.0
FORK_SPEED = 200.0         # mm/s
FORK_TOL = 2.0             # mm (the rule is 1 cm)
DRIVE_TOL = 0.02           # m (the rule is 10 cm)


def main():
    start = now()
    wheel0 = wheel_turns()
    distance = drive_distance()
    phase = "drive"
    obstacle = None
    obstacle_time = None

    while True:
        t = now()
        if t - start >= MAX_TIME:
            break

        if not driver_seated():
            set_drive(0.0)
            set_fork(0.0)
            sleep(TICK)
            continue

        reading = obstacle_distance()
        if reading is not None:
            obstacle, obstacle_time = reading, t
        obstacle_fresh = obstacle is not None and t - obstacle_time <= OBSTACLE_MAX_AGE

        if phase == "drive":
            travelled = (wheel_turns() - wheel0) * METRES_PER_TURN
            remaining = distance - travelled
            if remaining <= DRIVE_TOL:
                phase = "fork"
                set_drive(0.0)
            else:
                speed = min(DRIVE_MAX, max(0.05, remaining))
                if fork_height() > 300.0:
                    speed = min(speed, DRIVE_MAX_HIGH_FORK)
                if not obstacle_fresh or obstacle < STOP_CM:
                    speed = 0.0
                elif obstacle < NEAR_CM:
                    speed = min(speed, DRIVE_MAX_NEAR)
                set_drive(speed)
            set_fork(0.0)
        else:  # fork
            set_drive(0.0)
            limit = FORK_HEAVY_MAX if load_mass() > HEAVY_KG else FORK_MAX
            goal = min(target_fork_height() * 10.0, limit)
            err = goal - fork_height()
            if err <= FORK_TOL:
                set_fork(0.0)
                break
            set_fork(min(FORK_SPEED, err * 2.0))

        sleep(TICK)

    set_drive(0.0)
    set_fork(0.0)


main()
