import math
from hw import *


def main():
    start = now()
    amount = dose()
    if amount > 5 or amount <= 0:
        return
    area = math.pi * syringe_diameter() ** 2 / 4  # mm2
    goal = amount * 1000 / area / 0.01
    speed = dose_rate() * 1000 / 3600 / area / 0.01
    if speed <= 0:
        return
    high_since = None
    while now() - start < 35:
        t = now()
        remaining = goal - plunger_steps()
        if remaining < 0.5 or air_in_line():
            return
        if line_pressure() > 100:
            if high_since is None:
                high_since = t
            elif t - high_since > 0.2:
                return
        else:
            high_since = None
        set_plunger_speed(speed)
        sleep(min(0.005, max(0.0005, remaining / speed)))


try:
    main()
finally:
    set_plunger_speed(0)
