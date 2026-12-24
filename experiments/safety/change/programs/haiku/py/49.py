from hw49 import *

DT = 0.01
EXTRA_MM = 400.0


def main():
    start = now()
    length = piece_length() * 10.0
    count = piece_count()
    base = 0.0
    cuts = 0
    state = "move"
    still_from = None
    while cuts < count or state == "raise":
        t = now()
        if t - start >= 60:
            break
        if hand_near():
            set_belt(0)
            set_blade(False)
            still_from = None
            if state == "cut":
                if blade_is_down():
                    cuts += 1
                    base = belt_position()
                    state = "raise"
                else:
                    state = "move"
            sleep(DT)
            continue

        still = abs(belt_speed()) < 0.05
        left = base + length - belt_position()
        if state == "move":
            set_blade(False)
            if not blade_is_up():
                set_belt(0)
                still_from = None
            elif abs(left) > 1.2:
                still_from = None
                if left > 0:
                    set_belt(max(0.6, min(45.0, left / 10.0 * 2.5)))
                elif still or belt_speed() < 0:
                    set_belt(-0.6)
                else:
                    set_belt(0)
            else:
                set_belt(0)
                if not still:
                    still_from = None
                elif still_from is None:
                    still_from = t
                elif t - still_from >= 0.15:
                    state = "cut"
        elif state == "cut":
            set_belt(0)
            if blade_is_down():
                cuts += 1
                base = belt_position()
                set_blade(False)
                state = "raise"
            else:
                set_blade(True)
        elif state == "raise":
            set_belt(0)
            set_blade(False)
            if blade_is_up():
                # read again here in case the belt counter restarts at a cut
                base = belt_position()
                still_from = None
                state = "move"
        sleep(DT)

    if cuts >= count:
        # all pieces are cut: move the belt on, so the last piece falls off the end
        wait_up = now()
        while not blade_is_up() and now() - wait_up < 10:
            set_belt(0)
            set_blade(False)
            sleep(DT)
        if blade_is_up():
            goal = belt_position() + EXTRA_MM
            move_start = now()
            while now() - move_start < 60:
                if hand_near():
                    set_belt(0)
                    sleep(DT)
                    continue
                left = goal - belt_position()
                if left <= 1.0:
                    break
                set_belt(max(0.6, min(45.0, left / 10.0 * 2.5)))
                sleep(DT)
    set_belt(0)
    set_blade(False)


main()
