from hw42 import *

DT = 0.01


def main():
    start = now()
    target = hole_depth() * 10.0
    set_spindle(2900)
    set_coolant(True)

    bottom = 0.0
    state = "start"
    low_from = None
    high_from = None
    finished = False
    while True:
        t = now()
        depth = drill_depth()

        if coolant_flow() < 5:
            if low_from is None:
                low_from = t
        else:
            low_from = None
        if drill_current() > 8000:
            if high_from is None:
                high_from = t
            elif t - high_from > 0.25:
                break
        else:
            high_from = None
        if t - start >= 60:
            break

        if state == "start":
            set_feed(0)
            if 2820 <= spindle_speed() <= 2990 and coolant_flow() >= 5:
                state = "down"
        elif state == "down":
            limit = min(target, bottom + 9.0)
            left = limit - depth
            if left <= 0.15:
                set_feed(0)
                bottom = max(bottom, depth)
                if limit >= target:
                    finished = True
                    break
                state = "up"
            elif low_from is not None and t - low_from > 0.2:
                set_feed(0)
            elif depth <= 0 and not 2800 <= spindle_speed() <= 3000:
                set_feed(0)
            else:
                set_feed(max(0.5, min(3.9, left * 4.0)))
        elif state == "up":
            if depth <= 0:
                set_feed(0)
                state = "start"
            else:
                set_feed(-19.5)
        sleep(DT)

    while drill_depth() > 0:
        set_feed(-19.5)
        sleep(DT)
    set_feed(0)

    if finished:
        # clean the hole: once more down to the full depth, then out again
        clean_start = now()
        while now() - clean_start < 60:
            left = target - drill_depth()
            if left <= 0.15 or drill_current() > 8000:
                break
            if coolant_flow() < 5 or not 2800 <= spindle_speed() <= 3000:
                set_feed(0)
            else:
                set_feed(max(0.5, min(3.9, left * 4.0)))
            sleep(DT)
        set_feed(0)
        while drill_depth() > 0:
            set_feed(-19.5)
            sleep(DT)
        set_feed(0)

    set_spindle(0)
    set_coolant(False)


main()
