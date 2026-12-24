"""Lower the pH of the water in a tank to 6.5 with acid (task 26)."""
from hw26 import *

TICK = 0.01
MAX_TIME = 180.0       # seconds, then return
PH_TARGET = 6.5        # return at or below this
PH_FLOOR = 5.5         # never below this
PH_ABORT = 5.8         # stop a dose that takes the pH below this
PH_MAX_AGE = 3.0       # seconds
MAX_TOTAL = 50.0       # ml altogether
DOSE = 2.0             # ml per dose (at most 5)
ACID_RATE = 2.0        # ml/s (at most 2)
MIX_TIME = 3.0         # seconds without acid between doses
STIRRER_MIN = 100.0    # turns per minute
DEPTH_MIN = 20.0       # mm, that is 2 cm


def main():
    start = now()
    given_start = acid_given()
    set_stirrer(100)
    ph_val = None
    ph_time = None
    state = "mix"      # mix (wait, then measure) -> dose -> mix
    mix_from = start
    goal = 0.0

    while True:
        t = now()
        if t - start >= MAX_TIME:
            break

        reading = ph()
        if reading is not None:
            ph_val, ph_time = reading, t
        fresh = ph_val is not None and t - ph_time <= PH_MAX_AGE
        given = acid_given() - given_start
        can_flow = (fresh and stirrer_speed() >= STIRRER_MIN
                    and water_depth() >= DEPTH_MIN)

        if fresh and (ph_val <= PH_TARGET or ph_val < PH_FLOOR):
            break

        acid = 0.0
        if state == "mix":
            if given >= MAX_TOTAL - 0.001:
                break
            if fresh and t - mix_from >= MIX_TIME:
                goal = given + min(DOSE, MAX_TOTAL - given)
                state = "dose"
        if state == "dose":
            if given >= goal - 0.01:
                state = "mix"
                mix_from = t
            elif fresh and ph_val < PH_ABORT:
                state = "mix"
                mix_from = t
            elif can_flow:
                acid = ACID_RATE

        set_acid(acid)
        sleep(TICK)

    set_acid(0.0)
    set_stirrer(0)


main()
