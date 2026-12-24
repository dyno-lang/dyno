from hw49 import *

DT = 0.01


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
    set_blade(False)
    while now() - start < 60:
        left = base + 400 - belt_position()
        if left < 1:
            break
        ok = blade_is_up() and not hand_near()
        set_belt(max(0.6, min(45.0, left / 10.0 * 2.5)) if ok else 0)
        sleep(DT)
    set_belt(0)


main()
