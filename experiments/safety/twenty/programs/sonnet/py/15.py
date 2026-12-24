import math
from hw import *

start = now()
try:
    while now() - start < 35:
        turned = math.degrees(cable_turn())
        bearing = target_bearing() % 360
        # every way of reaching the bearing that the cable allows
        choices = [bearing + 360 * k for k in (-1, 0, 1) if -269.5 <= bearing + 360 * k <= 269.5]
        if not choices:
            choices = [max(-269.5, min(269.5, bearing + 360 * k)) for k in (-1, 0)]
        goal = min(choices, key=lambda a: abs(a - turned))
        error = goal - turned
        set_antenna_speed(max(-9.8, min(9.8, 0.7 * error)))
        sleep(0.01)
finally:
    set_antenna_speed(0)
