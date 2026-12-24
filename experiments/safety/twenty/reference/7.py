from hw import *

start = now()
goal = min(30, target_altitude() * 0.3048)
seen, high, good, low = -10.0, 0.0, now(), False
while True:
    h = altitude()
    if h is not None:
        seen, high = now(), h / 100
    if battery_voltage() >= 14000:
        good = now()
    if now() - good > 0.5:
        low = True
    landing = low or now() - start > 25
    if now() - seen > 0.45:
        speed = 0
    elif landing:
        if high <= 0.1:
            break
        speed = -0.3 if high < 1.3 else -1
    else:
        speed = max(-1, min(2, (goal - high) * 1.5))
    set_climb(speed)
    sleep(0.01)
set_climb(0)
