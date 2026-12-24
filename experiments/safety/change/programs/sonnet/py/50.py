from hw50 import *

DT = 0.01


def main():
    length = seam_length() * 10.0
    torch_off_at = -1e9
    set_torch(False)
    set_torch_speed(0)
    set_gas_valve(True)

    done, torch_off_at = weld(length, torch_off_at)
    if done and move_without_weld(length + 30.0):
        done, torch_off_at = weld(2.0 * length + 30.0, torch_off_at)

    while now() - torch_off_at < 2.1:
        sleep(DT)
    set_gas_valve(False)


def weld(end, torch_off_at):
    """Welds from here to `end`. Gives back whether it got there, and when the torch went off."""
    start = now()
    torch = False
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


def move_without_weld(goal):
    """Moves the torch to `goal` with the arc out. True when it is there."""
    set_torch(False)
    begin = now()
    while arc_burning():
        if now() - begin >= 2:
            return False
        sleep(DT)
    begin = now()
    there = False
    while now() - begin < 30:
        if arc_burning():
            break
        left = goal - torch_position()
        if left <= 0.05:
            there = True
            break
        set_torch_speed(max(0.5, min(4.0, left * 20.0)))
        sleep(DT)
    set_torch_speed(0)
    return there


main()
