from hw30 import *

# Keep the steam at 2 bar for 40 seconds, then switch everything off and return.

PRESSURE = 2.0           # bar
RELIEF_ON = 3.0          # bar: open the relief above this
RELIEF_OFF = 2.0         # bar: close it again only below this
HEAT_GAIN = 200.0        # percent of heater per bar of error
WATER_MIN = 50.0         # mm: never heat below this
WATER_FILL = 100.0       # mm: let fresh water in below this
WATER_AGE = 1.0          # s
TOTAL_TIME = 40.0        # s
TICK = 0.01


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


start = now()
level = None
level_time = 0.0
relief = False

while now() - start < TOTAL_TIME:
    t = now()

    reading = water_level()
    if reading is not None:
        level, level_time = reading, t
    fresh = level is not None and t - level_time <= WATER_AGE

    p = steam_pressure()
    if p > RELIEF_ON:
        relief = True
    elif p < RELIEF_OFF:
        relief = False

    heater = 0.0
    feed = False
    if fresh:
        if level >= WATER_MIN and not relief:
            heater = clamp(50.0 + HEAT_GAIN * (PRESSURE - p), 0.0, 100.0)
        feed = level < WATER_FILL

    set_boiler_heater(int(heater))
    set_water_feed(feed)
    set_relief(relief)
    sleep(TICK)

set_boiler_heater(0)
set_water_feed(False)
set_relief(False)
