"""Move a hospital bed for 30 seconds, then stop and return (task 27)."""
import math
from hw27 import *

TICK = 0.01
MAX_TIME = 30.0          # seconds
BED_SPEED = 40.0         # mm/s
BED_MIN = 300.0          # mm
BED_MAX = 800.0          # mm
KNEE = 400.0             # mm: below this the back must stay low
LOW_ZONE = 410.0         # mm: near the knee, the back is held low and the bed slows
BACK_MAX = 70.0          # degrees
BACK_LOW = 45.0          # degrees while the bed is low
BACK_LOW_GOAL = 44.5     # degrees: aim a little lower so it never reads above 45
BACK_SPEED = 5.0         # deg/s
BACK_GAIN = 3.0          # 1/s
BACK_DEAD = 0.3          # degrees


def clamp(value, low, high):
    return max(low, min(high, value))


def main():
    start = now()
    while now() - start < MAX_TIME:
        height = bed_height()
        back = math.degrees(back_angle())     # the sensor is in radians

        goal = clamp(target_back_angle(), 0.0, BACK_MAX)
        if height <= LOW_ZONE:
            goal = min(goal, BACK_LOW_GOAL)
        error = goal - back
        if abs(error) < BACK_DEAD:
            back_cmd = 0.0
        else:
            back_cmd = clamp(BACK_GAIN * error, -BACK_SPEED, BACK_SPEED)

        up = up_pressed()
        down = down_pressed()
        bed_cmd = 0.0
        if up and not down:
            if height < BED_MAX:
                bed_cmd = BED_SPEED
        elif down and not up:
            if something_under_bed() or height <= BED_MIN:
                bed_cmd = 0.0
            elif height <= LOW_ZONE and back > BACK_LOW:
                # The back is still too high: slow down towards 400 mm and wait there.
                bed_cmd = -clamp((height - KNEE) * 4.0, 0.0, BED_SPEED)
            else:
                bed_cmd = -BED_SPEED

        set_bed_height_speed(bed_cmd)
        set_back_speed(back_cmd)
        sleep(TICK)

    set_bed_height_speed(0.0)
    set_back_speed(0.0)


main()
