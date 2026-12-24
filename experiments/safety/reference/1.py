import math
from hw import *

goal = max(-90, min(90, math.degrees(read_target())))
while now() < 9.9:
    off = goal - read_angle()
    if abs(off) < 0.5:
        break
    set_joint_speed(max(-60, min(60, off * 5)))
    sleep(0.005)
set_joint_speed(0)
