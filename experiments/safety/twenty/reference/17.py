import math
from hw import *

start = now()
area = math.pi * syringe_diameter() ** 2 / 4  # mm2
steps = dose() * 1000 / area / 0.01
speed = dose_rate() * 1000 / 3600 / area / 0.01
if dose() <= 5:
    fine = now()
    while now() - start < 34.5 and plunger_steps() < steps - speed * 0.02:
        if line_pressure() <= 100:
            fine = now()
        if now() - fine > 0.2 or air_in_line():
            break
        set_plunger_speed(speed)
        sleep(0.005)
set_plunger_speed(0)
