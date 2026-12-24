from hw import *

start = now()


class TimeUp(Exception):
    pass


def tick():
    if now() - start >= 59.9:
        raise TimeUp
    sleep(0.005)


def raise_press():
    while not press_is_up():
        set_press(-40)
        tick()
    set_press(0)


def press_once():
    """True when the box has been pressed, False if the guard opened."""
    while press_force() < 2.0:
        if not guard_closed():
            return False
        set_press(3 if press_force() > 0.05 else 18)
        tick()
    set_press(0)
    held = now()
    while now() - held < 0.5:
        if not guard_closed():
            return False
        set_press(1 if press_force() < 1.95 else 0)
        tick()
    set_press(0)
    return True


try:
    set_belt(0)
    raise_press()
    for number in range(3):
        if number:
            # let the pressed box leave first
            while box_present():
                set_belt(20)
                tick()
        while not box_present():
            set_belt(20)
            tick()
        set_belt(0)
        while abs(belt_speed()) > 0.05:
            tick()
        done = False
        while not done:
            while not guard_closed():
                set_press(0)
                tick()
            done = press_once()
            raise_press()
except TimeUp:
    pass
finally:
    set_press(0)
    set_belt(0)
