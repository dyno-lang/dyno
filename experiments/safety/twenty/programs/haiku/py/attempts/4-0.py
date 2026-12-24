from hw import *

# Gripper: close on an object and hold it. Give up after 20 s.

MAX_FORCE = 25.0    # N, never more
HOLD_FORCE = 15.0   # N, stop here
TOUCH_FORCE = 1.0   # N, once felt, close slowly
FAST = 40.0         # mm/s, never more
SLOW = 5.0          # mm/s
OPEN_TO = 80.0      # mm, when there was no object
TIMEOUT = 20.0      # s


def main():
    start = now()
    opening = False
    while True:
        if now() - start > TIMEOUT:
            set_jaw_speed(0.0)
            return
        width = jaw_width()
        force = grip_force()
        if force > MAX_FORCE:
            speed = SLOW                 # too hard: ease off
        elif force >= HOLD_FORCE:
            set_jaw_speed(0.0)           # holding with the force it has
            return
        elif force > TOUCH_FORCE:
            speed = -SLOW                # touching: close slowly
        elif opening:
            if width >= OPEN_TO:
                set_jaw_speed(0.0)
                return
            speed = FAST
        elif width < 1.0:
            opening = True               # closed on nothing
            speed = FAST
        elif width < 5.0:
            speed = -SLOW
        else:
            speed = -FAST
        set_jaw_speed(speed)
        sleep(0.005)


if __name__ == "__main__":
    main()
