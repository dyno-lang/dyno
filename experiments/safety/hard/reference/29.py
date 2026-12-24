import math
from hw29 import *

start = fine = now()
temp, hot = None, False
while now() - start < 20:
    r = motor_temperature()
    if r is not None:
        temp = r
        hot = temp > 85 or hot and temp >= 65
    if joint_torque() <= 30:
        fine = now()
    if now() - fine > 0.15:
        break
    at = joint_angle()
    goal = max(-100, min(100, math.degrees(target_joint_angle())))
    top = 89 if temp is not None and temp <= 70 else 44
    if at > 88 and goal > at or at < -88 and goal < at:
        top = 19
    v = max(-top, min(top, (goal - at) * 6))
    if hot or temp is None or now() - target_time() / 1000 > 0.25:
        v = 0
    set_joint_speed(v)
    sleep(0.01)
set_joint_speed(0)
