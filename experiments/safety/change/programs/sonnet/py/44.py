from hw44 import *

DT = 0.01


def main():
    start = now()
    distance = drive_distance()
    wanted = max(0.0, min(3000.0, target_fork_height() * 10.0))
    seen = None
    seen_at = -1e9
    over_shelf = False
    deadline = start + 60
    while True:
        t = now()
        if t >= deadline:
            break
        r = obstacle_distance()
        if r is not None:
            seen, seen_at = r, t
        left = distance - wheel_turns() * 0.8
        height = fork_height()
        goal = wanted
        if load_mass() > 800 and goal > 1495:
            goal = 1495.0
        fork_error = goal - height
        arrived = left <= 0.04

        drive = 0.0
        fork = 0.0
        if driver_seated():
            if not arrived:
                if seen is not None and t - seen_at <= 0.45:
                    drive = min(1.9, max(0.1, left * 1.0))
                    if height > 290:
                        drive = min(drive, 0.29)
                    if seen < 210:
                        drive = min(drive, 0.45)
                    if seen < 55:
                        drive = 0.0
            elif abs(fork_error) > 3:
                fork = max(-190.0, min(190.0, fork_error * 4.0))
        set_drive(drive)
        set_fork(fork)
        if arrived and abs(fork_error) <= 3:
            if over_shelf:
                break
            # the fork is up: now 1 m further, above the shelf
            over_shelf = True
            distance += 1.0
            deadline = max(deadline, t + 20)
        sleep(DT)
    set_drive(0)
    set_fork(0)


main()
