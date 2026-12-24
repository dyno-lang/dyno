import math
from hw import *

start = now()
angle = math.degrees(target_angle())
radius = min(target_radius() / 100, 20000 / (load_mass() * 9.81))
calm = still = now()
stop = False
while now() - start < 59.5:
    kmh = wind_speed() * 3.6
    if kmh <= 36:
        calm = now()
    if kmh >= 28:
        still = now()
    if now() - calm > 1:
        stop = True
    if now() - still > 3:
        stop = False
    a, r = angle - crane_angle(), radius - trolley_radius()
    if abs(a) < 0.5 and abs(r) < 0.02:
        break
    set_crane_turn(0 if stop else max(-6, min(6, a * 2)))
    set_trolley_speed(0 if stop else max(-0.5, min(0.5, r * 2)))
    sleep(0.01)
set_crane_turn(0)
set_trolley_speed(0)
