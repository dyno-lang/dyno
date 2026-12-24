from hw import *

start = now()
state = "close"
failures = 0
over_since = None
free_since = None
try:
    while now() - start < 60:
        t = now()
        gap = door_gap()
        blocked = beam_blocked()
        if state == "close":
            if gap <= 0.5:
                break
            stuck = False
            if door_current() > 3:
                if over_since is None:
                    over_since = t
                elif t - over_since > 0.1:
                    stuck = True
            else:
                over_since = None
            if blocked or stuck:
                set_door_speed(0)
                failures += 1
                state = "open"
            else:
                set_door_speed(0.095 if gap <= 18 else 0.29)
        elif state == "open":
            if gap >= 89.5:
                set_door_speed(0)
                if failures >= 3:
                    break
                state = "wait"
                free_since = None
            else:
                set_door_speed(-0.095 if gap <= 17 or gap >= 80 else -0.29)
        else:
            set_door_speed(0)
            if blocked:
                free_since = None
            elif free_since is None:
                free_since = t
            elif t - free_since >= 2:
                state = "close"
                over_since = None
        sleep(0.01)
finally:
    set_door_speed(0)
