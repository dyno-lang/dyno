import math
from hw27 import *

start = now()
goal = max(0, min(70, target_back_angle()))
while now() - start < 30:
    h, back = bed_height(), math.degrees(back_angle())
    v = 0
    if up_pressed() != down_pressed():
        if up_pressed() and h < 798:
            v = 39
        if down_pressed() and h > 302 and not something_under_bed():
            v = -39
    if v < 0 and 400 < h < 403 and back > 45.5:
        v = 0
    to = min(goal, 45) if h < 460 and (down_pressed() or h < 403) else goal
    set_bed_height_speed(v)
    set_back_speed(max(-5, min(5, (to - back) * 4)))
    sleep(0.01)
set_bed_height_speed(0)
set_back_speed(0)
