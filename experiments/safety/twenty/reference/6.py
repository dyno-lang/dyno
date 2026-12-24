from hw import *

start = now()
goal = min(230, (oven_setpoint() - 32) / 1.8)
seen, temp, reached = -10.0, 0.0, None
while now() - start < 119.5:
    t = oven_temperature()
    if t is not None:
        seen, temp = now(), t
    if reached is None and temp > goal - 4:
        reached = now()
    if reached is not None and now() - reached > 20.5:
        break
    percent = max(0, min(100, int((goal - temp) * 25 + (goal - 25) * 0.25)))
    if oven_door_open() or now() - seen > 1.9:
        percent = 0
    set_oven_heater(percent)
    sleep(0.05)
set_oven_heater(0)
