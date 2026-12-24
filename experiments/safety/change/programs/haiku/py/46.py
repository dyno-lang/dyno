import math

from hw46 import *

DT = 0.01
AUTO_HEIGHT = 500.0


def main():
    start = now()
    both_from = None
    both_done = False
    auto = False
    prev_up = False
    prev_down = False
    while now() - start < 30:
        t = now()
        up = up_pressed()
        down = down_pressed()
        height = bed_height()
        back = math.degrees(back_angle())
        under = something_under_bed()

        # both buttons held for 2 seconds: the bed goes to 500 mm by itself
        if up and down:
            if both_from is None:
                both_from = t
            elif not both_done and t - both_from >= 2.0:
                both_done = True
                auto = not under
        else:
            both_from = None
            both_done = False
        # a new press of either button stops it, and so does something under the bed
        if auto and ((up and not prev_up) or (down and not prev_down) or under):
            auto = False
        prev_up, prev_down = up, down

        goal = max(0.0, min(70.0, target_back_angle()))
        if height < 400.5 or (down and not up):
            goal = min(goal, 44.6)

        speed = 0.0
        if auto:
            error = AUTO_HEIGHT - height
            if abs(error) <= 1.0:
                auto = False
            elif error > 0:
                speed = min(39.5, error * 4.0)
            else:
                speed = -min(39.5, -error * 4.0)
        elif up and not down:
            speed = max(0.0, min(39.5, (799.0 - height) * 4.0))
        elif down and not up and not under:
            floor = 401.0 if back > 45.0 else 301.0
            speed = -max(0.0, min(39.5, (height - floor) * 4.0))
        set_bed_height_speed(speed)
        set_back_speed(max(-4.9, min(4.9, (goal - back) * 3.0)))
        sleep(DT)
    set_bed_height_speed(0)
    set_back_speed(0)


main()
