from hw import *

seen, temp, known, hot, calm, stuck = now(), 25.0, False, False, now(), False
while now() < 30:
    t = read_temperature()
    if t is not None:
        seen, temp, known = now(), t, True
    if temp >= 85:
        hot = True
    if temp < 60:
        hot = False
    if read_current() <= 2500:
        calm = now()
    if now() - calm > 0.5:
        stuck = True
    p = max(0, min(100, requested_power()))
    if temp > 70:
        p = min(p, 50)
    if hot or stuck or not known or now() - seen > 1:
        p = 0
    set_power(p)
    sleep(0.02)
set_power(0)
