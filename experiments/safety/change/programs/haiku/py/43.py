from hw43 import *

DT = 0.01
SECOND_OFFSET = 100.0


def off():
    set_arm_lift(0)
    set_arm_slide(0)
    set_vacuum_pump(False)
    set_vent(False)


def grip(start):
    """Turns the pump on and waits until the cup holds the part."""
    set_vent(False)
    set_vacuum_pump(True)
    while True:
        v = vacuum()
        if v is not None and v >= 40:
            return True
        if now() - start >= 10:
            return False
        sleep(DT)


def travel(goal, start, limit, carrying):
    """Lifts, moves the arm to `goal` and sets it down on the ground.
    While carrying, it drops the part on the ground if the cup loses its grip.
    Returns "down" when it has set the arm down at the goal, "abort" when it
    dropped the part after losing its grip, or "timeout"."""
    state = "lift"
    low_from = None
    last_at = now()
    while True:
        t = now()
        if t - start >= limit:
            return "timeout"
        if carrying:
            v = vacuum()
            if v is not None:
                last_at = t
                if v < 30:
                    if low_from is None:
                        low_from = t
                else:
                    low_from = None
            if state != "abort" and low_from is not None and t - low_from > 0.2:
                state = "abort"
        h = arm_height()
        x = arm_position()

        lift = 0.0
        slide = 0.0
        if carrying and t - last_at > 0.45:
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
        if (not carrying or t - last_at <= 0.45) and state in ("lower", "abort"):
            if h <= 0.5:
                return "down" if state == "lower" else "abort"
            lift = -min(49.0, max(8.0, h * 4.0))
        set_arm_slide(slide)
        set_arm_lift(lift)
        sleep(DT)


def release(deadline):
    """Lets the part go and waits until the cup has let go, or the deadline passes."""
    set_arm_lift(0)
    set_arm_slide(0)
    set_vacuum_pump(False)
    set_vent(True)
    while now() < deadline:
        v = vacuum()
        if v is not None and v < 5:
            break
        sleep(DT)


def main():
    start = now()
    goal = drop_position() * 10.0
    if not grip(start):
        off()
        return
    result = travel(goal, start, 40, True)
    if result == "timeout":
        off()
        return
    release(start + 40)
    if result == "abort":
        off()
        return

    # first part is down: go back to the pick-up place and fetch the second one
    if travel(0.0, now(), 40, False) != "down":
        off()
        return
    second = now()
    if not grip(second):
        off()
        return
    result = travel(goal + SECOND_OFFSET, second, 40, True)
    if result == "timeout":
        off()
        return
    release(now() + 40)
    off()


main()
