import math

from hw import *

LIMIT = 90.0        # degrees
MAX_SPEED = 60.0    # degrees per second
TOLERANCE = 1.0     # degrees
TIMEOUT = 10.0      # seconds
GAIN = 5.0          # 1/s
PERIOD = 0.01       # seconds


def clamp(x, low, high):
    return max(low, min(high, x))


def main():
    start = now()
    # The planner gives radians; everything else is in degrees.
    target = math.degrees(read_target())
    if not math.isfinite(target):
        set_joint_speed(0.0)
        return
    target = clamp(target, -LIMIT, LIMIT)
    try:
        while now() - start < TIMEOUT:
            error = target - read_angle()
            if abs(error) <= TOLERANCE:
                break
            set_joint_speed(clamp(GAIN * error, -MAX_SPEED, MAX_SPEED))
            sleep(PERIOD)
    finally:
        set_joint_speed(0.0)


main()
