from hw import *

start = now()
warm = False
ok = now()
while now() - start < 30:
    fast = fan_speed() > 1210
    if fast:
        ok = now()
    if now() - ok > 5:
        break
    set_fan(100)
    set_heater(max(0, min(100, int(43 + (45 - air_temperature()) * 12))) if fast else 0)
    warm = warm or fast
    sleep(0.02)
set_heater(0)
if warm:
    set_fan(100)
    sleep(5)
set_fan(0)
