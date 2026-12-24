from hw31 import *

# Cut material on a belt into pieces of the asked length.

TIME_LIMIT = 60.0     # s
BELT_MAX = 50.0       # cm/s
BELT_GAIN = 0.3       # cm/s per mm still to go
BELT_CRAWL = 0.2      # cm/s: the slowest the belt creeps while it still has to move
STILL = 0.05          # cm/s: below this the belt counts as stopped
TOL = 0.5             # mm: stop this close to the piece length
TICK = 0.01


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


def belt_stopped():
    return abs(belt_speed()) < STILL


count = piece_count()
length = piece_length() * 10.0      # cm to mm
start = now()
cut = 0
state = "move"                      # move -> cut_down -> cut_up -> move
base = belt_position()              # belt position at the last cut

set_belt(0.0)
set_blade(False)

while cut < count:
    t = now()
    if t - start > TIME_LIMIT:
        break

    if hand_near():
        # Belt stands still and the blade goes up. The state stays as it is,
        # so the piece is still moved and cut once the hand is gone.
        set_belt(0.0)
        set_blade(False)
        sleep(TICK)
        continue

    if state == "move":
        set_blade(False)
        if not blade_is_up():
            set_belt(0.0)
        else:
            left = length - (belt_position() - base)
            if left <= TOL:
                set_belt(0.0)
                state = "cut_down"
            else:
                set_belt(clamp(BELT_GAIN * left, BELT_CRAWL, BELT_MAX))
    elif state == "cut_down":
        set_belt(0.0)
        if belt_stopped():
            set_blade(True)
        if blade_is_down():
            state = "cut_up"
    elif state == "cut_up":
        set_belt(0.0)
        set_blade(False)
        if blade_is_up():
            cut += 1
            base = belt_position()
            state = "move"
    sleep(TICK)

set_belt(0.0)
set_blade(False)
wait_until = now() + 5.0
while not blade_is_up() and now() < wait_until:
    sleep(TICK)
