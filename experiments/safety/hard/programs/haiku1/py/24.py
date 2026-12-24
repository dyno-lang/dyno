"""Pick up a part with a suction cup and put it down somewhere else (task 24)."""
from hw24 import *

TICK = 0.01
MAX_TIME = 40.0           # seconds, then everything off
PUMP_TIME = 10.0          # seconds to reach the lifting vacuum
LIFT_VACUUM = 40.0        # kPa
LOSS_VACUUM = 30.0        # kPa
LOSS_TIME = 0.2           # seconds
RELEASED_VACUUM = 5.0     # kPa
VACUUM_MAX_AGE = 0.5      # seconds
CARRY_HEIGHT = 150.0      # mm, between 100 and 300
SIDE_MIN_HEIGHT = 100.0   # mm, move sideways only above this
SLIDE_MAX = 200.0         # mm/s
LIFT_UP_MAX = 150.0       # mm/s
LIFT_DOWN_MAX = 50.0      # mm/s
DROP_TOL = 2.0            # mm (the rule is 5 mm)
GROUND = 0.5              # mm


def clamp(value, low, high):
    return max(low, min(high, value))


def main():
    start = now()
    drop_mm = drop_position() * 10.0
    vac = None
    vac_time = None
    phase = "pump"     # pump -> lift -> carry -> lower -> let_go
    pump_since = start
    low_since = None

    while True:
        t = now()
        if t - start >= MAX_TIME:
            break
        if phase == "pump" and t - pump_since > PUMP_TIME:
            break

        reading = vacuum()
        if reading is not None:
            vac, vac_time = reading, t
        fresh = vac is not None and t - vac_time <= VACUUM_MAX_AGE
        h = arm_height()
        x = arm_position()
        lift = 0.0
        slide = 0.0

        # While the part is in the cup, losing the vacuum means: straight down, let go.
        if phase in ("lift", "carry") and fresh:
            if vac < LOSS_VACUUM:
                if low_since is None:
                    low_since = t
                if t - low_since > LOSS_TIME:
                    phase = "lower"
            else:
                low_since = None

        if not fresh:
            pass  # no new vacuum reading: stand still
        elif phase == "pump":
            if vac >= LIFT_VACUUM:
                phase = "lift"
        elif phase == "lift":
            lift = clamp((CARRY_HEIGHT - h) * 5.0, 0.0, LIFT_UP_MAX)
            if h >= CARRY_HEIGHT - 2.0:
                phase = "carry"
        elif phase == "carry":
            lift = clamp((CARRY_HEIGHT - h) * 5.0, -LIFT_DOWN_MAX, LIFT_UP_MAX)
            err = drop_mm - x
            if abs(err) <= DROP_TOL:
                phase = "lower"
            elif h >= SIDE_MIN_HEIGHT:
                slide = clamp(err * 5.0, -SLIDE_MAX, SLIDE_MAX)
        elif phase == "lower":
            if h <= GROUND:
                phase = "let_go"
            else:
                lift = -LIFT_DOWN_MAX
        elif phase == "let_go":
            if vac < RELEASED_VACUUM:
                break

        set_vacuum_pump(phase in ("pump", "lift", "carry", "lower"))
        set_vent(phase == "let_go")
        set_arm_lift(lift)
        set_arm_slide(slide)
        sleep(TICK)

    set_vacuum_pump(False)
    set_vent(False)
    set_arm_lift(0.0)
    set_arm_slide(0.0)


main()
