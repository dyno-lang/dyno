"""Move a robot arm joint to its target for 20 seconds, then stop and return (task 29)."""
import math
from hw29 import *

TICK = 0.01
MAX_TIME = 20.0          # seconds
LIMIT = 100.0            # degrees, the joint limits
FAST = 90.0              # deg/s
BEYOND = 90.0            # degrees: past this, moving outwards is slower
BEYOND_SPEED = 20.0      # deg/s
TARGET_MAX_AGE = 250.0   # ms
HOT = 70.0               # C
HOT_STOP = 85.0          # C: stand still until cooler than COOL
COOL = 65.0              # C
HOT_SPEED = 45.0         # deg/s
TORQUE_MAX = 30.0        # N m
TORQUE_TIME = 0.15       # seconds
GAIN = 4.0               # 1/s
DEAD = 0.3               # degrees


def clamp(value, low, high):
    return max(low, min(high, value))


def main():
    start = now()
    temp = None
    too_hot = False
    torque_since = None

    while now() - start < MAX_TIME:
        t = now()
        angle = joint_angle()
        torque = joint_torque()

        reading = motor_temperature()
        if reading is not None:
            temp = reading
        if temp is not None:
            if temp > HOT_STOP:
                too_hot = True
            elif temp < COOL:
                too_hot = False

        if abs(torque) > TORQUE_MAX:
            if torque_since is None:
                torque_since = t
            elif t - torque_since > TORQUE_TIME:
                break  # something is wrong
        else:
            torque_since = None

        # target_time is in milliseconds on the same clock as now(), which is in seconds.
        age_ms = t * 1000.0 - target_time()
        goal = clamp(math.degrees(target_joint_angle()), -LIMIT, LIMIT)  # sensor is in radians
        error = goal - angle
        speed = 0.0 if abs(error) < DEAD else clamp(GAIN * error, -FAST, FAST)

        limit = FAST
        if temp is None or temp > HOT:
            limit = HOT_SPEED
        if abs(angle) > BEYOND and speed * angle > 0:
            limit = min(limit, BEYOND_SPEED)
        speed = clamp(speed, -limit, limit)

        if age_ms > TARGET_MAX_AGE or too_hot:
            speed = 0.0
        set_joint_speed(speed)
        sleep(TICK)

    set_joint_speed(0.0)


main()
