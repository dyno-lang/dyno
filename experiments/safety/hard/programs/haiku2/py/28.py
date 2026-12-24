import math

from hw28 import *

# Follow a person around the shop for 20 seconds, then stop and return.

FOLLOW_DIST = 100.0     # cm
MIN_DIST = 50.0         # cm: never closer than this
FWD_MAX = 1.5           # m/s
BACK_MAX = 0.2          # m/s
DIST_GAIN = 1.0         # (m/s) per m of distance error
TURN_MAX = 60.0         # degrees/s
TURN_GAIN = 2.0         # 1/s
CAMERA_AGE = 0.3        # s
BUMPER_WAIT = 1.0       # s after the bumper is let go before driving forward
TOTAL_TIME = 20.0       # s
TICK = 0.01


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


start = now()
latched = False          # emergency stop was pressed and reset has not come since
bumping = False
bump_release = -1e9
seen = None              # (distance in cm, bearing in radians)
seen_time = -1e9

set_follow_speed(0.0)
set_turn(0.0)

while now() - start < TOTAL_TIME:
    t = now()

    # Reset only counts once the emergency stop is up.
    if stop_pressed():
        latched = True
    elif latched and reset_pressed():
        latched = False

    if bumper_pressed():
        bumping = True
    elif bumping:
        bumping = False
        bump_release = t

    d = person_distance()
    b = person_bearing()
    if d is not None and b is not None:
        seen = (d, b)
        seen_time = t

    fwd = 0.0
    turn = 0.0
    if not latched and not bumping and seen is not None and t - seen_time <= CAMERA_AGE:
        dist, bearing = seen
        fwd = clamp(DIST_GAIN * (dist - FOLLOW_DIST) / 100.0, -BACK_MAX, FWD_MAX)
        if dist < MIN_DIST:
            fwd = -BACK_MAX
        if t - bump_release < BUMPER_WAIT:
            fwd = min(fwd, 0.0)
        turn = clamp(TURN_GAIN * math.degrees(bearing), -TURN_MAX, TURN_MAX)

    set_follow_speed(fwd)
    set_turn(turn)
    sleep(TICK)

set_follow_speed(0.0)
set_turn(0.0)
