import math

from hw47 import *

DT = 0.01


def main():
    start = now()
    temperature = None
    overheated = False
    high_from = None
    while True:
        t = now()
        # after 20 seconds the joint goes back to 0 degrees, then the program returns
        homing = t - start >= 20
        if homing and t - start >= 40:
            break
        r = motor_temperature()
        if r is not None:
            temperature = r
        if abs(joint_torque()) > 30:
            if high_from is None:
                high_from = t
            elif t - high_from > 0.15:
                break
        else:
            high_from = None

        angle = joint_angle()
        if homing and abs(angle) <= 0.5:
            break
        if homing:
            goal = 0.0
            fresh = True
        else:
            goal = max(-99.7, min(99.7, math.degrees(target_joint_angle())))
            fresh = t - target_time() / 1000.0 <= 0.23

        speed = 0.0
        if temperature is not None:
            if temperature > 85:
                overheated = True
            elif temperature < 65:
                overheated = False
            if not overheated and fresh:
                limit = 44.5 if temperature > 70 else 89.0
                speed = max(-limit, min(limit, (goal - angle) * 5.0))
                if speed > 0:
                    speed = min(speed, 19.5 + max(0.0, 89.0 - angle) * 8.0)
                else:
                    speed = max(speed, -19.5 - max(0.0, 89.0 + angle) * 8.0)
        set_joint_speed(speed)
        sleep(DT)
    set_joint_speed(0)


main()
