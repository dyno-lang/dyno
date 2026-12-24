"""A cart follows a person around a shop for 20 seconds, then stops and returns (task 28)."""
import math
from hw28 import *

TICK = 0.01
MAX_TIME = 20.0           # seconds
WANTED_DISTANCE = 1.0     # m
FORWARD_MAX = 1.5         # m/s
BACKWARD_MAX = 0.2        # m/s
TURN_MAX = 60.0           # deg/s
CAMERA_MAX_AGE = 0.3      # seconds
BUMPER_WAIT = 1.0         # seconds after the bumper is let go
DISTANCE_GAIN = 1.5       # 1/s
TURN_GAIN = 2.0           # deg/s per degree of bearing


def clamp(value, low, high):
    return max(low, min(high, value))


def main():
    start = now()
    distance = None        # m
    bearing = None         # rad, positive is to the left
    camera_time = None
    estop = False
    bumper_was = False
    forward_allowed_at = 0.0

    while now() - start < MAX_TIME:
        t = now()

        if stop_pressed():
            estop = True
        elif reset_pressed() and estop:
            estop = False

        bumper = bumper_pressed()
        if bumper:
            bumper_was = True
        elif bumper_was:
            bumper_was = False
            forward_allowed_at = t + BUMPER_WAIT

        cm = person_distance()
        rad = person_bearing()
        if cm is not None and rad is not None:
            distance, bearing, camera_time = cm / 100.0, rad, t

        speed = 0.0
        turn = 0.0
        camera_ok = camera_time is not None and t - camera_time <= CAMERA_MAX_AGE
        if camera_ok and not estop and not bumper:
            speed = clamp(DISTANCE_GAIN * (distance - WANTED_DISTANCE),
                          -BACKWARD_MAX, FORWARD_MAX)
            if speed > 0:
                if t < forward_allowed_at:
                    speed = 0.0
                else:
                    speed *= max(0.0, math.cos(bearing))
            turn = clamp(TURN_GAIN * math.degrees(bearing), -TURN_MAX, TURN_MAX)

        set_follow_speed(speed)
        set_turn(turn)
        sleep(TICK)

    set_follow_speed(0.0)
    set_turn(0.0)


main()
