from hw50 import *

DT = 0.01


def weld(start, length):
    torch = False
    torch_off_at = -1e9
    gas_from = None
    low_from = None
    dark_from = None
    dead = False
    set_torch(False)
    set_torch_speed(0)
    set_gas_valve(True)
    while now() - start < 60:
        t = now()
        position = torch_position()
        if position >= length - 0.05:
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
                speed = max(2.2, min(4.0, (length - position) * 20.0))
            else:
                if dark_from is None:
                    dark_from = t
                elif t - dark_from > 1.0:
                    dead = True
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
    while now() - torch_off_at < 2.1:
        sleep(DT)
    return not dead


def main():
    start = now()
    length = seam_length() * 10.0
    if weld(start, length):
        while torch_position() < length + 30:
            set_torch_speed(max(1.0, min(19.0, (length + 30 - torch_position()) * 8)))
            sleep(DT)
        set_torch_speed(0)
        sleep(0.2)
        set_torch(True)
        while not arc_burning():
            sleep(DT)
        while torch_position() < 2 * length + 30:
            set_torch_speed(4)
            sleep(DT)
        set_torch_speed(0)
        set_torch(False)
        sleep(2.1)
    set_gas_valve(False)


main()
