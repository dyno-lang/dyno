from hw import *

start = now()


def late():
    return now() - start > 59


def up():
    while not press_is_up():
        set_press(-40)
        sleep(0.005)
    set_press(0)


def push():
    """Presses the box once. False if the guard opened."""
    since = None
    while not late():
        if not guard_closed():
            return False
        f = press_force()
        set_press(20 if f < 1.5 else 4 if f < 2.0 else 0)
        if f >= 2.0 and since is None:
            since = now()
        if since is not None and now() - since > 0.52:
            return True
        sleep(0.005)
    return False


for _ in range(3):
    while box_present() and not late():
        set_belt(20)
        sleep(0.005)
    while not box_present() and not late():
        set_belt(20)
        sleep(0.005)
    set_belt(0)
    while abs(belt_speed()) > 0.2:
        sleep(0.005)
    ok = False
    while not ok and not late():
        while not guard_closed() and not late():
            sleep(0.01)
        ok = push()
        up()
set_belt(0)
set_press(0)
