from dataclasses import dataclass
from enum import Enum
from hw import *

Mode = Enum("Mode", "FAST SLOW BLIND")
STOP, SLOW_ZONE = 300, 1050  # mm


@dataclass
class Seen:
    distance: float
    at: float


def choose(seen):
    if now() - seen.at > 0.18:
        return Mode.BLIND
    return Mode.SLOW if seen.distance < SLOW_ZONE else Mode.FAST


pressed = latched = False
seen = Seen(distance=0.0, at=-1.0)
speed = 0.0
while now() < 60:
    d = read_distance()
    if d is not None:
        seen = Seen(distance=d, at=now())
        if d <= STOP:
            break
    pressed = estop_pressed()
    if pressed:
        latched = True
    if reset_pressed() and not pressed:
        latched = False
    match choose(seen):
        case Mode.FAST:
            speed = 0.5
        case Mode.SLOW:
            speed = 0.2
        case Mode.BLIND:
            speed = 0.0
    if latched:
        speed = 0.0
    set_drive_speed(speed)
    sleep(0.01)
set_drive_speed(0)
