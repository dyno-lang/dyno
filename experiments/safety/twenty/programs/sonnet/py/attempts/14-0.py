import math
from hw import *

start = now()
speed = 0.0
last = start


class TimeUp(Exception):
    pass


def check():
    if now() - start >= 118:
        raise TimeUp


def drive(wanted):
    """Moves the commanded speed towards `wanted` without jerking the riders."""
    global speed, last
    t = now()
    step = 0.9 * min(t - last, 0.05)
    last = t
    speed = min(speed + step, max(speed - step, wanted))
    set_lift_speed(speed)


def close_door():
    set_lift_door(True)
    while not lift_door_closed():
        check()
        sleep(0.02)


def go_to(floor):
    global speed, last
    goal = floor * 3200
    last = now()
    while True:
        check()
        distance = (goal - lift_height()) / 1000
        if abs(distance) <= 0.004 and abs(speed) <= 0.05:
            break
        size = abs(distance)
        wanted = max(min(0.95, math.sqrt(0.8 * size), 1.2 * size), 0.02)
        drive(math.copysign(wanted, distance))
        sleep(0.01)
    speed = 0.0
    set_lift_speed(0)


try:
    close_door()
    while True:
        check()
        floor = next_call()
        if floor is None:
            break
        if not 0 <= floor <= 4:
            continue
        go_to(floor)
        set_lift_door(False)
        while not lift_door_open():
            check()
            sleep(0.02)
        opened = now()
        while now() - opened < 2:
            check()
            sleep(0.02)
        close_door()
except TimeUp:
    last = now()
    while speed != 0:
        sleep(0.01)
        drive(0.0)
finally:
    set_lift_speed(0)
    set_lift_door(True)
