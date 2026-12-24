import math
from hw import *

start = now()
zero, goal = drum_ticks(), target_depth()
light = heavy = now()
while now() - start < 59.5:
    left = goal - (drum_ticks() - zero) / 4096 * 2 * math.pi * 0.05
    kg = rope_load()
    if kg >= 2:
        light = now()
    if kg <= 60:
        heavy = now()
    if left < 0.004 or now() - light > 0.2 or now() - heavy > 0.3:
        break
    set_drum_speed(28 if left > 0.12 else 8)
    sleep(0.01)
set_drum_speed(0)
