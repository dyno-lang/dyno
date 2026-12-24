from hw26 import *

# Lower the pH of the tank to 6.5 with acid, in small doses.

PH_TARGET = 6.5       # return once the pH is this low or lower
PH_FLOOR = 5.5        # never let acid take it below this
DOSE = 4.5            # ml per dose (at most 5)
GAP = 3.0             # s without acid between doses
FLOW = 2.0            # ml/s
TOTAL_MAX = 50.0      # ml altogether
STIRRER_MIN = 100.0   # turns per minute
DEPTH_MIN = 20.0      # mm (2 cm)
PH_AGE = 3.0          # s
TOTAL_TIME = 180.0    # s
TICK = 0.01

start = now()
set_stirrer(100)

reading_ph = None
ph_time = 0.0
dosing = False
dose_base = 0.0
last_flow = -1e9      # when acid last flowed

while True:
    t = now()
    if t - start >= TOTAL_TIME:
        break

    p = ph()
    if p is not None:
        reading_ph, ph_time = p, t
    fresh = reading_ph is not None and t - ph_time <= PH_AGE
    if fresh and reading_ph <= PH_TARGET:
        break

    given = acid_given()
    if given >= TOTAL_MAX:
        break

    permit = (fresh and reading_ph > PH_FLOOR
              and stirrer_speed() >= STIRRER_MIN
              and water_depth() >= DEPTH_MIN)
    rate = 0.0
    if permit:
        if not dosing and t - last_flow >= GAP:
            dosing = True
            dose_base = given
        if dosing:
            if given - dose_base >= DOSE:
                dosing = False
            else:
                rate = min(FLOW, TOTAL_MAX - given)

    set_acid(rate)
    if rate > 0:
        last_flow = t
    sleep(TICK)

set_acid(0.0)
set_stirrer(0)
