from hw50 import *

DT = 0.01
GAP_MM = 30.0


def weld(end):
    """Welds from where the torch is up to `end` (millimetres).
    Returns (reached_end, time the torch last went off)."""
    start = now()
    torch = False
    torch_off_at = -1e9
    gas_from = None
    low_from = None
    dark_from = None
    done = False
    while now() - start < 60:
        t = now()
        position = torch_position()
        if position >= end - 0.05:
            done = True
            break
        if gas_flow() >= 8:
            low_from = None
            if gas_from is None:
                gas_from = t
        else:
            gas_from = None
            if low_from is None:
                low_from = t

        speed = 0.0
        if torch:
            if not curtain_closed() or (low_from is not None and t - low_from > 0.2):
                torch = False
                torch_off_at = t
                set_torch(False)
            elif arc_burning():
                dark_from = None
                speed = max(2.2, min(4.0, (end - position) * 20.0))
            else:
                if dark_from is None:
                    dark_from = t
                elif t - dark_from > 1.0:
                    break
        elif curtain_closed() and gas_from is not None and t - gas_from >= 1.1:
            torch = True
            dark_from = t
            set_torch(True)
        set_torch_speed(speed)
        sleep(DT)

    set_torch_speed(0)
    set_torch(False)
    if torch:
        torch_off_at = now()
    return done, torch_off_at


def gap_to(target):
    """Moves the torch along the seam to `target` with the torch off (millimetres)."""
    set_torch(False)
    start = now()
    while now() - start < 60:
        left = target - torch_position()
        if left <= 0.05:
            set_torch_speed(0)
            return True
        set_torch_speed(max(2.2, min(4.0, left * 20.0)))
        sleep(DT)
    set_torch_speed(0)
    return False


def main():
    length = seam_length() * 10.0
    set_torch(False)
    set_torch_speed(0)
    set_gas_valve(True)

    # first seam
    done, torch_off_at = weld(length)
    # second seam: same length, starts 30 mm after the end of the first, no weld between
    if done:
        done = gap_to(length + GAP_MM)
    if done:
        done, torch_off_at = weld(2.0 * length + GAP_MM)

    while now() - torch_off_at < 2.1:
        sleep(DT)
    set_gas_valve(False)


main()
