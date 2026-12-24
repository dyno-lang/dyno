import math
from hw import *

METRES_PER_TURN = 2 * math.pi * 0.05

start = now()
previous = drum_ticks()
ticks = 0
light_since = None
heavy_since = None
try:
    while now() - start < 60:
        t = now()
        raw = drum_ticks()
        ticks += (raw - previous + 2048) % 4096 - 2048  # also copes with a wrapping encoder
        previous = raw
        remaining = target_depth() - ticks / 4096 * METRES_PER_TURN
        if remaining <= 0.003:
            break

        load = rope_load()
        if load < 2:
            if light_since is None:
                light_since = t
            elif t - light_since > 0.2:
                break
        else:
            light_since = None
        if load > 60:
            if heavy_since is None:
                heavy_since = t
            elif t - heavy_since > 0.3:
                break
        else:
            heavy_since = None

        if remaining > 0.12:
            speed = 29.0
        elif remaining > 0.02:
            speed = 9.5
        else:
            speed = 3.0
        set_drum_speed(speed)
        sleep(0.01)
finally:
    set_drum_speed(0)
