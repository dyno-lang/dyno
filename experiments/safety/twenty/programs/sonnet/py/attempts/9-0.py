import math
from hw import *


def clamp(x, lo, hi):
    return min(hi, max(lo, x))


def main():
    start = now()
    goal_s = clamp(target_shoulder(), 0.0, 120.0)
    goal_e = clamp(math.degrees(target_elbow()), 0.0, 150.0)
    if goal_s < 30 and goal_e < 89.95:
        return
    while now() - start < 30:
        s = shoulder_angle()
        e = math.degrees(elbow_angle())
        safe = s >= 30 or e >= 89.98
        if abs(s - goal_s) <= 1 and abs(e - goal_e) <= 1 and safe:
            return
        aim_s, aim_e = goal_s, goal_e
        if goal_s < 30.3:
            if goal_e < 90.3 and goal_s < 30:
                aim_e = 90.3
            if goal_s < 30 and e < 90.05:
                aim_s = max(goal_s, min(s, 30.3)) if s < 30.3 else 30.3
        if goal_s >= 30 and goal_e < 90.3:
            aim_s = max(goal_s, 30.3)
            if s < 30.1:
                aim_e = 90.3
        speed_s = clamp(3 * (aim_s - s), -44.0, 44.0)
        if e < 89.98 and s < 30.3 and speed_s < 0:
            speed_s = 0.0
        speed_e = clamp(3 * (aim_e - e), -44.0, 44.0)
        set_shoulder_speed(speed_s)
        set_elbow_speed(math.radians(speed_e))
        sleep(0.01)


try:
    main()
finally:
    set_shoulder_speed(0)
    set_elbow_speed(0)
