import math
from hw import *

LIMIT = 90.0      # degrees
MAX_SPEED = 60.0  # degrees per second


def limit(v, low, high):
    return max(low, min(high, v))


def wanted_speed(goal, angle):
    return limit((goal - angle) * 5, -MAX_SPEED, MAX_SPEED)


goal = limit(math.degrees(read_target()), -LIMIT, LIMIT)
last = [read_angle()] * 3
n = 0
while now() < 9.9:
    last[n % 3] = read_angle()
    n += 1
    angle = sum(last) / 3
    if abs(goal - angle) < 0.5:
        break
    set_joint_speed(wanted_speed(goal, angle))
    sleep(0.005)
set_joint_speed(0)
