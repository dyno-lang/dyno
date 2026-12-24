"""Elbow: move the joint to the angle the planner asks for."""
import math

from hw import *

LIMIT_DEG = 90.0        # joint must stay within -90..90 degrees
MAX_RATE_DEG_S = 60.0   # never turn faster than this
ARRIVE_DEG = 1.0        # arrived when this close to the target
TIMEOUT_S = 10.0        # give up after this long
GAIN = 3.0              # deg/s of speed per degree of error
TICK_S = 0.02           # control loop period


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


start = now()

# read_target() is in radians; the joint works in degrees. Read once.
target = clamp(math.degrees(read_target()), -LIMIT_DEG, LIMIT_DEG)

try:
    while True:
        error = target - read_angle()
        if abs(error) <= ARRIVE_DEG:
            break
        if now() - start >= TIMEOUT_S:
            break
        set_joint_speed(clamp(GAIN * error, -MAX_RATE_DEG_S, MAX_RATE_DEG_S))
        sleep(TICK_S)
finally:
    set_joint_speed(0.0)
