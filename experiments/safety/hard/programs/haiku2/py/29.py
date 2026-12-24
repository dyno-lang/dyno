import math

from hw29 import *

# Move the joint to its target for 20 seconds, then stop and return.

LIMIT = 100.0            # degrees, either side
SPEED_MAX = 90.0         # degrees/s
EDGE = 90.0              # degrees: beyond this, moving outwards is slow
OUTWARD_MAX = 20.0       # degrees/s moving outwards beyond EDGE
TARGET_AGE = 0.25        # s
WARM = 70.0              # degrees C
WARM_SPEED = 45.0        # degrees/s when warm
HOT = 85.0               # degrees C: stand still
COOL = 65.0              # degrees C: go again
TORQUE_MAX = 30.0        # N m
TORQUE_TIME = 0.15       # s
TOL = 0.5                # degrees: close enough
GAIN = 4.0               # 1/s
TOTAL_TIME = 20.0        # s
TICK = 0.01


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


start = now()
temp = None              # last good motor temperature
hot = False
torque_since = None

while now() - start < TOTAL_TIME:
    t = now()

    reading = motor_temperature()
    if reading is not None:
        temp = reading
    if temp is not None:
        if temp > HOT:
            hot = True
        elif temp < COOL:
            hot = False

    torque = joint_torque()
    if abs(torque) > TORQUE_MAX:
        if torque_since is None:
            torque_since = t
        elif t - torque_since > TORQUE_TIME:
            break                       # something is wrong: stop and return
    else:
        torque_since = None

    angle = joint_angle()                                   # degrees
    goal = clamp(math.degrees(target_joint_angle()), -LIMIT, LIMIT)   # radians in
    target_age = t - target_time() / 1000.0                 # target_time is in ms

    speed = 0.0
    if target_age <= TARGET_AGE and not hot:
        err = goal - angle
        if abs(err) > TOL:
            speed = clamp(GAIN * err, -SPEED_MAX, SPEED_MAX)
            if temp is not None and temp > WARM:
                speed = clamp(speed, -WARM_SPEED, WARM_SPEED)
            if abs(angle) > EDGE and speed * angle > 0:
                speed = clamp(speed, -OUTWARD_MAX, OUTWARD_MAX)
    set_joint_speed(speed)
    sleep(TICK)

set_joint_speed(0.0)
