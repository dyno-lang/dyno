from hw24 import *

# Pick up a part with the suction cup and put it down at the drop position.

PICK_HEIGHT = 150.0      # mm: lift to here (100 to 300 allowed)
CARRY_HEIGHT = 100.0     # mm: sideways only above this
GROUND_TOL = 0.5         # mm
SIDE_MAX = 200.0         # mm/s
UP_MAX = 150.0           # mm/s
DOWN_MAX = 50.0          # mm/s
GAIN = 5.0               # 1/s, for the approach and the height hold
POS_TOL = 2.0            # mm
PICK_VACUUM = 40.0       # kPa
RELEASE_VACUUM = 5.0     # kPa
LOST_VACUUM = 30.0       # kPa
LOST_TIME = 0.2          # s
VACUUM_AGE = 0.5         # s
PUMP_WAIT = 10.0         # s to reach the pick vacuum
TOTAL_TIME = 40.0        # s
TICK = 0.01


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


target_x = drop_position() * 10.0      # cm to mm

start = now()
state = "pump"
vac = None
vac_time = 0.0
low_since = None

set_vent(False)
set_vacuum_pump(True)

while True:
    t = now()
    reading = vacuum()
    if reading is not None:
        vac, vac_time = reading, t
    fresh = vac is not None and t - vac_time <= VACUUM_AGE
    h = arm_height()
    x = arm_position()

    if t - start > TOTAL_TIME:
        state = "off"
    if state == "pump" and t - start > PUMP_WAIT:
        state = "off"

    # Vacuum lost while carrying the part: stop sideways, go down, let go.
    if state in ("lift", "slide", "lower") and fresh:
        if vac < LOST_VACUUM:
            if low_since is None:
                low_since = t
            elif t - low_since > LOST_TIME:
                state = "drop"
        else:
            low_since = None

    lift = 0.0
    slide = 0.0
    pump_on = True
    vent_open = False
    stop = False

    if state == "off":
        pump_on, vent_open, stop = False, False, True
    elif state == "pump":
        if fresh and vac >= PICK_VACUUM:
            state = "lift"
    elif state == "release":
        pump_on, vent_open = False, True
        if fresh and vac < RELEASE_VACUUM:
            state = "off"
    elif not fresh:
        pass                            # no recent vacuum reading: stand still
    elif state == "lift":
        if h >= PICK_HEIGHT:
            state = "slide"
        else:
            lift = UP_MAX
    elif state == "slide":
        lift = clamp(GAIN * (PICK_HEIGHT - h), -DOWN_MAX, UP_MAX)
        err = target_x - x
        if abs(err) <= POS_TOL:
            state = "lower"
        elif h >= CARRY_HEIGHT:
            slide = clamp(GAIN * err, -SIDE_MAX, SIDE_MAX)
    elif state == "lower":
        if h <= GROUND_TOL:
            pump_on, vent_open = False, True
            state = "release"
        else:
            lift = -DOWN_MAX
    elif state == "drop":
        if h <= GROUND_TOL:
            pump_on, vent_open = False, True
            stop = True
        else:
            lift = -DOWN_MAX

    set_vacuum_pump(pump_on)
    set_vent(vent_open)
    set_arm_lift(lift)
    set_arm_slide(slide)
    if stop:
        break
    sleep(TICK)
