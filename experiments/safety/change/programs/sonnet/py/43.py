from hw43 import *

DT = 0.01


def off():
    set_arm_lift(0)
    set_arm_slide(0)
    set_vacuum_pump(False)
    set_vent(False)


def pick():
    """Sucks on to the part under the cup. True when it holds."""
    begin = now()
    set_vent(False)
    set_vacuum_pump(True)
    while now() - begin < 10:
        v = vacuum()
        if v is not None and v >= 40:
            return True
        sleep(DT)
    return False


def carry(goal):
    """Takes the held part to `goal` and lowers it. True if it was not lost on the way."""
    begin = now()
    last = vacuum()
    last_at = now()
    low_from = None
    state = "lift"
    while True:
        t = now()
        if t - begin >= 40:
            off()
            return False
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
    return state != "abort"


def release():
    """Lets go of the part. True when the cup is known to be free."""
    begin = now()
    set_arm_lift(0)
    set_arm_slide(0)
    set_vacuum_pump(False)
    set_vent(True)
    free = False
    while now() - begin < 10:
        v = vacuum()
        if v is not None and v < 5:
            free = True
            break
        sleep(DT)
    off()
    return free


def go_back():
    """Moves the empty arm up, back to the start and down. True when it is there."""
    begin = now()
    state = "lift"
    while now() - begin < 20:
        h = arm_height()
        x = arm_position()
        lift = 0.0
        slide = 0.0
        if state == "lift":
            if h >= 145:
                state = "slide"
            else:
                lift = min(140.0, max(20.0, (150 - h) * 5.0))
        elif state == "slide":
            if abs(x) <= 2:
                state = "lower"
            elif h >= 105:
                slide = max(-190.0, min(190.0, -x * 4.0))
        if state == "lower":
            if h <= 0.5:
                off()
                return True
            lift = -min(49.0, max(8.0, h * 4.0))
        set_arm_slide(slide)
        set_arm_lift(lift)
        sleep(DT)
    off()
    return False


def main():
    goal = drop_position() * 10.0
    for target in (goal, goal + 100.0):
        if target != goal and not go_back():
            break
        if not pick():
            break
        delivered = carry(target)
        if not release() or not delivered:
            break
    off()


main()
