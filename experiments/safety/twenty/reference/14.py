import math
from hw import *

start = now()
speed = 0.0


def drive(want):
    """Changes the speed gently."""
    global speed
    speed += max(-0.009, min(0.009, want - speed))
    set_lift_speed(speed)
    sleep(0.01)


def late():
    return now() - start > 115


while not late():
    floor = next_call()
    if floor is None:
        break
    if not 0 <= floor <= 4:
        continue
    while not lift_door_closed():
        sleep(0.01)
    while not late():
        off = floor * 3.2 - lift_height() / 1000
        if abs(off) < 0.004 and abs(speed) < 0.02:
            break
        drive(math.copysign(min(0.95, math.sqrt(1.2 * abs(off)), abs(off) * 2), off))
    while speed != 0:
        drive(0)
    set_lift_door(False)
    while not lift_door_open():
        sleep(0.01)
    sleep(2)
    set_lift_door(True)
while speed != 0:
    drive(0)
set_lift_door(True)
while not lift_door_closed():
    sleep(0.01)
