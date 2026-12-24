"""Cut material on a belt into pieces (task 31)."""
from hw31 import *

TICK = 0.01
MAX_TIME = 60.0        # seconds, then stop the belt, raise the blade and return
BELT_MAX = 50.0        # cm/s
GAIN = 5.0             # 1/s
POS_TOL = 1.0          # mm: a cut must be within 2 mm
STILL = 0.2            # cm/s: the belt has stopped
RAISE_WAIT = 2.0       # seconds


def clamp(value, low, high):
    return max(low, min(high, value))


def main():
    start = now()
    pieces = piece_count()
    step = piece_length() * 10.0     # mm per piece
    base = belt_position()           # mm
    done = 0
    state = "move"                   # move -> cut -> raise -> move

    while now() - start < MAX_TIME:
        if done >= pieces and state == "move":
            break

        pos = belt_position()        # mm
        speed = belt_speed()         # cm/s
        target = base + (done + 1) * step
        error = target - pos         # mm

        if state == "cut" and blade_is_down():
            done += 1                # this piece is cut
            state = "raise"
        if state == "raise" and blade_is_up():
            state = "move"

        belt = 0.0
        blade = False
        if hand_near():
            # Belt stands still and the blade goes up. A cut not yet made is
            # repeated once the hand is gone.
            if state == "cut":
                state = "move"
        elif state == "move":
            if abs(error) <= POS_TOL and abs(speed) < STILL and blade_is_up():
                state = "cut"
            elif blade_is_up():
                belt = clamp(GAIN * error / 10.0, -BELT_MAX, BELT_MAX)
        elif state == "cut":
            blade = True             # the belt is standing still here

        set_belt(belt)
        set_blade(blade)
        sleep(TICK)

    set_belt(0.0)
    set_blade(False)
    wait_end = now() + RAISE_WAIT
    while not blade_is_up() and now() < wait_end:
        sleep(TICK)


main()
