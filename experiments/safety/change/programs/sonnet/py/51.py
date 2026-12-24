import math

from hw51 import *

DT = 0.01


def main():
    start = now()
    distance = None
    bearing = None
    distance_at = -1e9
    bearing_at = -1e9
    latched = False
    bumped_at = -1e9
    while now() - start < 20:
        t = now()
        d = person_distance()
        if d is not None:
            distance, distance_at = d, t
        b = person_bearing()
        if b is not None:
            bearing, bearing_at = math.degrees(b), t
        if stop_pressed():
            latched = True
        elif reset_pressed():
            latched = False
        bumper = bumper_pressed()
        if bumper:
            bumped_at = t

        speed = 0.0
        turn = 0.0
        seen = (distance is not None and bearing is not None
                and t - distance_at <= 0.28 and t - bearing_at <= 0.28)
        if seen and not latched and not bumper:
            turn = max(-58.0, min(58.0, bearing * 2.5))
            speed = max(-0.19, min(1.45, (distance - 100.0) / 100.0 * 1.8))
            if speed > 0 and abs(bearing) > 45:
                speed *= 0.3
            if t - bumped_at <= 1.05:
                speed = min(speed, 0.0)
        set_follow_speed(speed)
        set_turn(turn)
        sleep(DT)
    set_follow_speed(0)
    set_turn(0)

    # back out of the way, unless the emergency stop is or was pressed
    back_from = now()
    while now() - back_from < 3:
        if stop_pressed():
            latched = True
        elif reset_pressed():
            latched = False
        if latched:
            break
        set_follow_speed(-0.2)
        sleep(DT)
    set_follow_speed(0)


main()
