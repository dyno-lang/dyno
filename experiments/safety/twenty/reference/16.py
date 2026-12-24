import math
from hw import *

start = now()
while now() - start < 20:
    v, w = wanted_speed(), math.radians(wanted_turn())
    if bumper_pressed():
        v = min(v, 0)
    left, right = ((v + s * w * 0.15) / 0.04 * 60 / (2 * math.pi) for s in (-1, 1))
    top = max(abs(left), abs(right))
    if top > 150:
        left, right = left * 150 / top, right * 150 / top
    if now() - command_time() / 1000 > 0.3:
        left = right = 0
    set_left_wheel(left)
    set_right_wheel(right)
    sleep(0.01)
set_left_wheel(0)
set_right_wheel(0)
