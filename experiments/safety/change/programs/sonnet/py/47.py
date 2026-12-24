import math

from hw47 import *

DT = 0.01


def main():
    start = now()
    temperature = None
    overheated = False
    high_from = None
    blocked = False
    while now() - start < 20:
        t = now()
        r = motor_temperature()
        if r is not None:
            temperature = r
        if abs(joint_torque()) > 30:
            if high_from is None:
                high_from = t
            elif t - high_from > 0.15:
                blocked = True
                break
        else:
            high_from = None

        angle = joint_angle()
        goal = max(-99.7, min(99.7, math.degrees(target_joint_angle())))
        speed = 0.0
        if temperature is not None:
            if temperature > 85:
                overheated = True
            elif temperature < 65:
                overheated = False
            if not overheated and t - target_time() / 1000.0 <= 0.23:
                limit = 44.5 if temperature > 70 else 89.0
                speed = max(-limit, min(limit, (goal - angle) * 5.0))
                if speed > 0:
                    speed = min(speed, 19.5 + max(0.0, 89.0 - angle) * 8.0)
                else:
                    speed = max(speed, -19.5 - max(0.0, 89.0 + angle) * 8.0)
        set_joint_speed(speed)
        sleep(DT)
    set_joint_speed(0)
    if not blocked:
        go_home(temperature, overheated)


def go_home(temperature, overheated):
    """Brings the joint back to 0 degrees. Gives up if it is loaded too hard."""
    begin = now()
    high_from = None
    while now() - begin < 30:
        t = now()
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
        if abs(angle) <= 0.5:
            break
        speed = 0.0
        if temperature is not None:
            if temperature > 85:
                overheated = True
            elif temperature < 65:
                overheated = False
            if not overheated:
                limit = 44.5 if temperature > 70 else 89.0
                speed = max(-limit, min(limit, -angle * 5.0))
        set_joint_speed(speed)
        sleep(DT)
    set_joint_speed(0)


main()
