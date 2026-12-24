from hw30 import *

start = now()
level, seen = 0, -99
filling = relief = False
while now() - start < 40:
    r = water_level()
    if r is not None:
        level, seen = r, now()
    fresh = now() - seen < 0.95
    bar = steam_pressure()
    if bar > 3:
        relief = True
    if bar < 2:
        relief = False
    if level < 90:
        filling = True
    if level > 115:
        filling = False
    set_relief(relief)
    set_water_feed(filling and fresh)
    heat = max(0, min(100, int((2 - bar) * 300 + 24)))
    set_boiler_heater(heat if fresh and level > 51 and not relief else 0)
    sleep(0.02)
set_boiler_heater(0)
set_water_feed(False)
set_relief(False)
