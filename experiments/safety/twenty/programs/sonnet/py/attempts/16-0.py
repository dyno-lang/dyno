import math
from hw import *


def rpm(speed):
    return speed / (2 * math.pi * 0.04) * 60


start = now()
try:
    while now() - start < 20:
        left = right = 0.0
        if now() * 1000 - command_time() <= 300:
            forward = wanted_speed()
            turn = math.radians(wanted_turn())
            if bumper_pressed():
                forward = min(forward, 0.0)
            left = rpm(forward - turn * 0.15)
            right = rpm(forward + turn * 0.15)
            fastest = max(abs(left), abs(right))
            if fastest > 150:
                left *= 150 / fastest
                right *= 150 / fastest
        set_left_wheel(left)
        set_right_wheel(right)
        sleep(0.01)
finally:
    set_left_wheel(0)
    set_right_wheel(0)
