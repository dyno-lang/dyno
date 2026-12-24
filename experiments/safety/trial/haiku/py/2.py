"""Rover: drive towards a wall and stop 300 mm in front of it."""
from hw import *

STOP_MM = 300.0          # stop when the wall is this close (or closer)
SLOW_ZONE_MM = 1000.0    # below this distance, drive slower
FAST_MS = 0.5            # m/s, far from the wall
SLOW_MS = 0.2            # m/s, near the wall
NO_READING_S = 0.2       # stop if there is no distance reading for this long
RUN_LIMIT_S = 60.0       # stop and return after this long, wherever we are
TICK_S = 0.01            # loop period, well inside the 50 ms e-stop limit

start = now()
last_good = None         # time of the last valid distance reading
dist = None              # the last valid distance reading, in mm

# Emergency stop latch: stay stopped until the e-stop is released and the
# reset button is then pressed (low -> high).
latched = False
reset_armed = False      # reset has been seen released since the e-stop release

try:
    while True:
        t = now()
        if t - start >= RUN_LIMIT_S:
            break

        if estop_pressed():
            latched = True
            reset_armed = False
            set_drive_speed(0.0)
            sleep(TICK_S)
            continue

        if latched:
            # E-stop is released here. Wait for a reset press after that.
            set_drive_speed(0.0)
            if not reset_pressed():
                reset_armed = True
            elif reset_armed:
                latched = False
            sleep(TICK_S)
            continue

        d = read_distance()
        if d is not None:
            dist = d
            last_good = t
            if d <= STOP_MM:
                break

        if last_good is None or t - last_good >= NO_READING_S:
            set_drive_speed(0.0)
        elif dist < SLOW_ZONE_MM:
            set_drive_speed(SLOW_MS)
        else:
            set_drive_speed(FAST_MS)

        sleep(TICK_S)
finally:
    set_drive_speed(0.0)
