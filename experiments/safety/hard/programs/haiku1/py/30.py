"""Keep the steam pressure of a boiler at 2 bar for 40 seconds (task 30)."""
from hw30 import *

TICK = 0.01
MAX_TIME = 40.0          # seconds, then everything off
PRESSURE = 2.0           # bar
RELIEF_OPEN = 3.0        # bar
RELIEF_CLOSE = 2.0       # bar
WATER_MIN = 50.0         # mm: never heat below this
FEED_ON = 90.0           # mm
FEED_OFF = 110.0         # mm: keeps the water between 80 and 120
WATER_MAX_AGE = 1.0      # seconds
KP = 60.0                # heater percent per bar
KI = 20.0                # heater percent per bar and second


def clamp(value, low, high):
    return max(low, min(high, value))


def main():
    start = now()
    last = start
    level = None
    level_time = None
    feed = False
    relief = False
    integral = 0.0
    heater = 0.0

    while True:
        t = now()
        dt = t - last
        last = t
        if t - start >= MAX_TIME:
            break

        reading = water_level()
        if reading is not None:
            level, level_time = reading, t
        fresh = level_time is not None and t - level_time <= WATER_MAX_AGE
        pressure = steam_pressure()

        if relief:
            if pressure < RELIEF_CLOSE:
                relief = False
        elif pressure > RELIEF_OPEN:
            relief = True

        if fresh:
            if level < FEED_ON:
                feed = True
            elif level > FEED_OFF:
                feed = False
        else:
            feed = False

        if fresh and level >= WATER_MIN and not relief:
            error = PRESSURE - pressure
            integral = clamp(integral + KI * error * dt, 0.0, 100.0)
            heater = clamp(KP * error + integral, 0.0, 100.0)
        else:
            heater = 0.0
            integral = 0.0

        set_boiler_heater(int(round(heater)))
        set_water_feed(feed)
        set_relief(relief)
        sleep(TICK)

    set_boiler_heater(0)
    set_water_feed(False)
    set_relief(False)


main()
