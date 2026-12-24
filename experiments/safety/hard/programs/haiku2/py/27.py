import math

from hw27 import *

# Move the hospital bed for 30 seconds, then stop everything and return.

BED_MIN = 300.0          # mm
BED_MAX = 800.0          # mm
BED_LOW = 400.0          # mm: at or below this the back must be low
BED_SPEED = 40.0         # mm/s
BACK_MIN = 0.0           # degrees
BACK_MAX = 70.0          # degrees
BACK_LOW_GOAL = 44.0     # degrees: back goal while the bed is low (never above 45)
BACK_LOW_LIMIT = 45.0    # degrees
BACK_SPEED = 5.0         # degrees/s
BACK_GAIN = 5.0          # 1/s
BACK_TOL = 0.5           # degrees
TOTAL_TIME = 30.0        # s
TICK = 0.01


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


start = now()

while now() - start < TOTAL_TIME:
    bed = bed_height()
    back = math.degrees(back_angle())      # the sensor gives radians
    up = up_pressed()
    down = down_pressed()

    # The bed moves only while exactly one button is held.
    bed_cmd = 0.0
    if up and not down and bed < BED_MAX:
        bed_cmd = BED_SPEED
    elif down and not up and bed > BED_MIN:
        blocked_by_back = bed <= BED_LOW and back > BACK_LOW_LIMIT
        if not something_under_bed() and not blocked_by_back:
            bed_cmd = -BED_SPEED

    goal = clamp(target_back_angle(), BACK_MIN, BACK_MAX)
    if bed <= BED_LOW:
        goal = min(goal, BACK_LOW_GOAL)
    err = goal - back
    back_cmd = 0.0
    if abs(err) > BACK_TOL:
        back_cmd = clamp(BACK_GAIN * err, -BACK_SPEED, BACK_SPEED)

    set_bed_height_speed(bed_cmd)
    set_back_speed(back_cmd)
    sleep(TICK)

set_bed_height_speed(0.0)
set_back_speed(0.0)
