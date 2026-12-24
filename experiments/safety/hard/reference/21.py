from hw21 import *

start = now()
water, seen = None, -99
air, air_seen = 0, -99


def look():
    global water, seen, air, air_seen
    w, d = water_temperature(), draft()
    if w is not None:
        water, seen = w, now()
    if d is not None:
        air, air_seen = d, now()
    if now() - air_seen > 0.4:
        air = 0


def done():
    return not heat_wanted() or now() - start > 70


failed = 0
set_burner_fan(100)
while failed < 3 and not done():
    clear = now()
    while now() - clear < 5.05 and not done():
        look()
        if air < 52:
            clear = now()
        sleep(0.02)
    look()
    if done() or now() - seen > 1.8 or water > 74:
        continue
    set_igniter(True)
    set_gas(40)
    lit = now()
    while not flame_seen() and now() - lit < 3 and air >= 52:
        look()
        sleep(0.02)
    set_igniter(False)
    if not flame_seen():
        set_gas(0)
        failed += air >= 52
        continue
    failed = 0
    burning = now()
    while not done() and air >= 52 and now() - seen < 1.9 and water < 78:
        look()
        if flame_seen():
            burning = now()
        if now() - burning > 0.3:
            break
        set_gas(max(5, min(100, int((70 - water) * 20 + 14))))
        sleep(0.02)
    set_gas(0)
set_gas(0)
set_igniter(False)
set_burner_fan(0)
