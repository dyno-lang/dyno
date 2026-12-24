from hw import *

start = now()
seen, temp, amps = -10.0, 0.0, 0.0
while now() - start < 299:
    t = pack_temperature()
    if t is not None:
        seen, temp = now(), t
    v = pack_voltage() / 1000
    if now() - seen > 1.9 or not 5 <= temp <= 40:
        amps = 0
        set_charge_current(0)
        sleep(0.05)
        continue
    if v >= 16.7 and amps > 0 and pack_current() < 100:
        break
    amps = max(0, min(2, amps + (16.79 - v) * 0.8))
    set_charge_current(amps)
    sleep(0.05)
set_charge_current(0)
