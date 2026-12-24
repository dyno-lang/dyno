from hw import *

start = now()


def late():
    return now() - start > 59


def open_up():
    while door_gap() < 89.5 and not late():
        set_door_speed(-0.3 if door_gap() > 15 else -0.1)
        sleep(0.01)
    set_door_speed(0)


def close():
    calm = now()
    while not late():
        gap = door_gap()
        if gap <= 0.5:
            return True
        if door_current() <= 3:
            calm = now()
        if beam_blocked() or now() - calm > 0.1:
            return False
        set_door_speed(0.28 if gap > 17 else 0.1)
        sleep(0.01)
    return False


for _ in range(3):
    if close():
        break
    set_door_speed(0)
    open_up()
    free = now()
    while now() - free < 2 and not late():
        if beam_blocked():
            free = now()
        sleep(0.01)
set_door_speed(0)
