from hw import *

start = now()
set_valve(True)
while not valve_is_open() and now() - start < 5:
    sleep(0.02)
if valve_is_open():
    seen, level, dry = -10.0, 0.0, False
    while now() - start < 119:
        mm = tank_level()
        if mm is not None:
            seen, level = now(), mm / 10
        if level >= 79.8:
            break
        source = source_level()
        if source < 10.5:
            dry = True
        if source > 20.5:
            dry = False
        percent = 100 if level < 69 else 30
        if dry or not valve_is_open() or now() - seen > 0.95:
            percent = 0
        set_tank_pump(percent)
        sleep(0.02)
set_tank_pump(0)
sleep(0.1)
set_valve(False)
