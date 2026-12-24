from hw import *

MAX_CURRENT = 2500  # mA

seen, temp, hot, calm, stuck = -2.0, 25.0, False, now(), False
while now() < 30:
    t = read_temperature()
    if t is not None:
        seen, temp = now(), t
    if temp >= 85:
        hot = True
    if temp < 60:
        hot = False
    if read_current() <= MAX_CURRENT:
        calm = now()
    if now() - calm > 0.5:
        stuck = True
    power = max(0, min(100, requested_power()))
    if temp > 70:
        power = min(power, 50)
    if hot or stuck or now() - seen > 1:
        power = 0
    set_power(power)
    sleep(0.02)
set_power(0)
