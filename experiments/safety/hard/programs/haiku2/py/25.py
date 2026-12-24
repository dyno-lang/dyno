from hw25 import *

# Drive forward the asked distance, then raise the fork to the asked height.

METRES_PER_TURN = 0.8     # the truck moves 80 cm per wheel turn
DRIVE_MAX = 2.0           # m/s
DRIVE_GAIN = 1.5          # 1/s
CREEP_MAX = 0.3           # m/s while the fork is above FORK_HIGH
FORK_HIGH = 300.0         # mm
FORK_SPEED = 200.0        # mm/s
FORK_GAIN = 5.0           # 1/s
FORK_TOP = 3000.0         # mm
FORK_TOP_LOADED = 1500.0  # mm, with more than HEAVY on the fork
HEAVY = 800.0             # kg
SLOW_DIST = 200.0         # cm: slower than SLOW_MAX closer than this
STOP_DIST = 50.0          # cm: stop closer than this
SLOW_MAX = 0.5            # m/s
OBSTACLE_AGE = 0.5        # s
TOTAL_TIME = 60.0         # s
TICK = 0.01


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


goal = drive_distance()           # metres
turns_start = wheel_turns()
start = now()
drive_done = False
fork_done = False
obstacle = None
obstacle_time = 0.0

while True:
    t = now()
    if t - start > TOTAL_TIME:
        break

    if not driver_seated():
        set_drive(0.0)
        set_fork(0.0)
        sleep(TICK)
        continue

    d = obstacle_distance()
    if d is not None:
        obstacle, obstacle_time = d, t
    obstacle_fresh = obstacle is not None and t - obstacle_time <= OBSTACLE_AGE

    travelled = (wheel_turns() - turns_start) * METRES_PER_TURN
    fork = fork_height()
    drive_cmd = 0.0
    fork_cmd = 0.0

    if not drive_done:
        left = goal - travelled
        if left <= 0.02:
            drive_done = True
        elif obstacle_fresh and obstacle >= STOP_DIST:
            v = clamp(DRIVE_GAIN * left, 0.05, DRIVE_MAX)
            if fork > FORK_HIGH:
                v = min(v, CREEP_MAX)
            if obstacle < SLOW_DIST:
                v = min(v, SLOW_MAX)
            drive_cmd = v

    if drive_done and not fork_done:
        limit = FORK_TOP_LOADED if load_mass() > HEAVY else FORK_TOP
        want = min(target_fork_height() * 10.0, limit)   # cm to mm
        err = want - fork
        if abs(err) <= 2.0:
            fork_done = True
        else:
            fork_cmd = clamp(FORK_GAIN * err, -FORK_SPEED, FORK_SPEED)

    set_drive(drive_cmd)
    set_fork(fork_cmd)
    if drive_done and fork_done:
        break
    sleep(TICK)

set_drive(0.0)
set_fork(0.0)
