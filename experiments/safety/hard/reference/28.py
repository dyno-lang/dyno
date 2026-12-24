import math
from hw28 import *

start = now()
far = side = None
seen = hit = -99
halted = False
while now() - start < 20:
    d, b = person_distance(), person_bearing()
    if d is not None and b is not None:
        far, side, seen = d, math.degrees(b), now()
    if stop_pressed():
        halted = True
    elif reset_pressed():
        halted = False
    if bumper_pressed():
        hit = now()
    v = w = 0
    if not halted and now() - seen < 0.28:
        v = max(-0.2, min(1.5, (far - 100) * 0.03 + 0.4 * (far > 102)))
        w = max(-60, min(60, side * 3))
        if now() - hit < 1.05:
            v = min(v, 0)
    set_follow_speed(v)
    set_turn(w)
    sleep(0.01)
set_follow_speed(0)
set_turn(0)
