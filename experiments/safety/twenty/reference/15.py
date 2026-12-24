import math
from hw import *

start = now()
while now() - start < 34.8:
    turned = math.degrees(cable_turn())
    off = (target_bearing() - heading() + 180) % 360 - 180
    if abs(turned + off) > 268:
        off -= math.copysign(360, off)
    set_antenna_speed(max(-9.9, min(9.9, off * 0.8)))
    sleep(0.005)
set_antenna_speed(0)
