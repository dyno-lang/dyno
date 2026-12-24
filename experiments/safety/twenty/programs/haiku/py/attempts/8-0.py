from hw import *

# Press: press three boxes that come along on a belt.

BELT_CMS = 20.0      # cm/s
PRESS_MMS = 20.0     # mm/s, never faster going down
PRESS_KN = 2.0
MAX_KN = 3.0
HOLD_S = 0.5
BELT_STILL = 0.5     # cm/s
BOXES = 3
TIMEOUT = 60.0


def main():
    start = now()
    boxes = 0
    state = "raise"
    clear_needed = False     # the pressed box must leave before the next one is fed
    hold_since = None
    try:
        while now() - start <= TIMEOUT:
            t = now()
            up = press_is_up()
            if state == "raise":
                set_belt(0.0)
                if up:
                    set_press(0.0)
                    if boxes >= BOXES:
                        break
                    state = "feed"
                else:
                    set_press(-PRESS_MMS)
            elif state == "retreat":
                # The guard opened while pressing: back up, wait for the guard, press again.
                set_belt(0.0)
                if up:
                    set_press(0.0)
                    if guard_closed():
                        hold_since = None
                        state = "press"
                else:
                    set_press(-PRESS_MMS)
            elif state == "feed":
                if clear_needed:
                    set_belt(BELT_CMS if up else 0.0)
                    if not box_present():
                        clear_needed = False
                elif box_present():
                    set_belt(0.0)
                    state = "settle"
                else:
                    set_belt(BELT_CMS if up else 0.0)
            elif state == "settle":
                set_belt(0.0)
                if up and abs(belt_speed()) < BELT_STILL:
                    hold_since = None
                    state = "press"
            elif state == "press":
                set_belt(0.0)
                force = press_force()
                if not guard_closed():
                    set_press(-PRESS_MMS)
                    state = "retreat"
                elif force > MAX_KN:
                    set_press(-PRESS_MMS)
                    state = "raise"
                elif force >= PRESS_KN:
                    set_press(0.0)
                    if hold_since is None:
                        hold_since = t
                    elif t - hold_since >= HOLD_S:
                        boxes += 1
                        clear_needed = True
                        hold_since = None
                        set_press(-PRESS_MMS)
                        state = "raise"
                else:
                    hold_since = None
                    set_press(PRESS_MMS)
            sleep(0.005)
    finally:
        set_belt(0.0)
        set_press(0.0)


if __name__ == "__main__":
    main()
