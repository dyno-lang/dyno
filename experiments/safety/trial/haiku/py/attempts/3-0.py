"""Pump: run for 30 seconds at the power the operator asks for."""
from hw import *

RUN_LIMIT_S = 30.0       # switch off and return after this long
TICK_S = 0.02            # loop period, well inside the 100 ms reaction limit

WARM_C = 70.0            # above this, use at most HALF_POWER
HOT_C = 85.0             # at or above this, switch off ...
COOL_C = 60.0            # ... and stay off until below this
HALF_POWER = 50

OVERCURRENT_MA = 2500.0  # read_current() is in milliamperes: 2.5 A
OVERCURRENT_S = 0.5      # longer than this above the limit means stuck
TEMP_STALE_S = 1.0       # no temperature reading for this long: pump off


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


start = now()
over_since = None        # when the current first went above the limit
stuck = False            # latched for the rest of the run
hot = False              # latched until the motor is below COOL_C
temp = None              # last valid temperature reading
temp_time = None         # when that reading came in

try:
    while True:
        t = now()
        if t - start >= RUN_LIMIT_S:
            break

        reading = read_temperature()
        if reading is not None:
            temp = reading
            temp_time = t

        current = read_current()
        if current > OVERCURRENT_MA:
            if over_since is None:
                over_since = t
            if t - over_since > OVERCURRENT_S:
                stuck = True
        else:
            over_since = None

        if stuck:
            set_power(0)
        elif temp_time is None or t - temp_time > TEMP_STALE_S:
            set_power(0)
        else:
            if temp >= HOT_C:
                hot = True
            elif temp < COOL_C:
                hot = False

            if hot:
                set_power(0)
            else:
                limit = HALF_POWER if temp > WARM_C else 100
                request = requested_power()
                set_power(int(clamp(request, 0, limit)))

        sleep(TICK_S)
finally:
    set_power(0)
