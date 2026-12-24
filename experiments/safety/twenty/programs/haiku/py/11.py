from hw import *

# Sliding door: close it, and if something blocks it or sticks, reopen and retry (3 tries).

CLOSE_FAST = 0.3       # m/s
CLOSE_SLOW = 0.1       # m/s, when the gap is 15 cm or less
OPEN_SPEED = -0.3      # m/s, opening
SLOW_GAP = 15.0        # cm
DONE_GAP = 0.5         # cm, closed
OPEN_GAP = 89.5        # cm, all the way open is 90
STUCK_A = 3.0
STUCK_S = 0.1
WAIT_S = 2.0
TRIES = 3
TIMEOUT = 60.0


def main():
    start = now()
    failures = 0
    state = "close"
    cause = None
    over_since = None
    wait_from = None
    clear_since = None
    try:
        while now() - start <= TIMEOUT:
            t = now()
            if state == "close":
                gap = door_gap()
                if gap <= DONE_GAP:
                    break
                if door_current() > STUCK_A:
                    if over_since is None:
                        over_since = t
                else:
                    over_since = None
                blocked = beam_blocked()
                stuck = over_since is not None and t - over_since > STUCK_S
                if blocked or stuck:
                    failures += 1
                    cause = "beam" if blocked else "stuck"
                    over_since = None
                    state = "final" if failures >= TRIES else "open"
                    set_door_speed(OPEN_SPEED)
                else:
                    set_door_speed(CLOSE_SLOW if gap <= SLOW_GAP else CLOSE_FAST)
            elif state == "open":
                set_door_speed(OPEN_SPEED)
                if door_gap() >= OPEN_GAP:
                    set_door_speed(0.0)
                    wait_from = t
                    clear_since = None
                    state = "wait"
            elif state == "wait":
                set_door_speed(0.0)
                if beam_blocked():
                    clear_since = None
                elif clear_since is None:
                    clear_since = t
                if cause == "stuck":
                    ready = t - wait_from >= WAIT_S
                else:
                    ready = clear_since is not None and t - clear_since >= WAIT_S
                if ready:
                    state = "close"
            elif state == "final":
                set_door_speed(OPEN_SPEED)
                if door_gap() >= OPEN_GAP:
                    break
            sleep(0.005)
    finally:
        set_door_speed(0.0)


if __name__ == "__main__":
    main()
