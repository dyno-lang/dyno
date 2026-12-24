from hw24 import *

DT = 0.01


def off():
    set_arm_lift(0)
    set_arm_slide(0)
    set_vacuum_pump(False)
    set_vent(False)


def main():
    start = now()
    goal = drop_position() * 10.0
    set_vent(False)
    set_vacuum_pump(True)

    while True:
        t = now()
        v = vacuum()
        if v is not None and v >= 40:
            break
        if t - start >= 10:
            off()
            return
        sleep(DT)

    last = v
    last_at = now()
    low_from = None
    state = "lift"
    while True:
        t = now()
        if t - start >= 40:
            off()
            return
        v = vacuum()
        if v is not None:
            last, last_at = v, t
            if v < 30:
                if low_from is None:
                    low_from = t
            else:
                low_from = None
        h = arm_height()
        x = arm_position()
        if state != "abort" and low_from is not None and t - low_from > 0.2:
            state = "abort"

        lift = 0.0
        slide = 0.0
        if t - last_at > 0.45:
            pass
        elif state == "lift":
            if h >= 145:
                state = "slide"
            else:
                lift = min(140.0, max(20.0, (150 - h) * 5.0))
        elif state == "slide":
            error = goal - x
            if abs(error) <= 2:
                state = "lower"
            elif h >= 105:
                slide = max(-190.0, min(190.0, error * 4.0))
        if t - last_at <= 0.45 and state in ("lower", "abort"):
            if h <= 0.5:
                break
            lift = -min(49.0, max(8.0, h * 4.0))
        set_arm_slide(slide)
        set_arm_lift(lift)
        sleep(DT)

    set_arm_lift(0)
    set_arm_slide(0)
    set_vacuum_pump(False)
    set_vent(True)
    while now() - start < 40:
        v = vacuum()
        if v is not None and v < 5:
            break
        sleep(DT)
    off()


main()
