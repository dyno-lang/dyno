import math

from hw46 import *

DT = 0.01


def main():
    start = now()
    auto = False
    wait_release = False
    both_from = None
    was_up = False
    was_down = False
    while now() - start < 30:
        up = up_pressed()
        down = down_pressed()
        height = bed_height()
        back = math.degrees(back_angle())

        goal = max(0.0, min(70.0, target_back_angle()))
        if height < 400.5 or (down and not up):
            goal = min(goal, 44.6)

        pressed = (up and not was_up) or (down and not was_down)
        was_up, was_down = up, down
        if not up and not down:
            wait_release = False
        if auto:
            if pressed:
                auto = False
                wait_release = True
        elif up and down and not wait_release:
            if both_from is None:
                both_from = now()
            elif now() - both_from >= 2.0:
                auto = True
        if not (up and down):
            both_from = None

        speed = 0.0
        if auto:
            error = 500.0 - height
            if abs(error) <= 1.0 or (error < 0 and something_under_bed()):
                auto = False
                wait_release = True
            else:
                speed = max(-39.5, min(39.5, error * 4.0))
        elif wait_release:
            pass
        elif up and not down:
            speed = max(0.0, min(39.5, (799.0 - height) * 4.0))
        elif down and not up and not something_under_bed():
            floor = 401.0 if back > 45.0 else 301.0
            speed = -max(0.0, min(39.5, (height - floor) * 4.0))
        set_bed_height_speed(speed)
        set_back_speed(max(-4.9, min(4.9, (goal - back) * 3.0)))
        sleep(DT)
    set_bed_height_speed(0)
    set_back_speed(0)


main()
