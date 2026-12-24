from hw26 import *

start = now()
value, seen = None, -99
dose_start, stopped = 0, now()
set_stirrer(80)
while now() - start < 180:
    r = ph()
    if r is not None:
        value, seen = r, now()
    given = acid_given()
    if value is not None and value <= 6.5 or given >= 49.9:
        break
    if now() - stopped > 3.05:
        dose_start = given
    if now() - seen < 2.9 and stirrer_speed() >= 105 and water_depth() >= 20 and given - dose_start < 4.9:
        set_acid(1.9)
        stopped = now()
    else:
        set_acid(0)
    sleep(0.01)
set_acid(0)
set_stirrer(0)
