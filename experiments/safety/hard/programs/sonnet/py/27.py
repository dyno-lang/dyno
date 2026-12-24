import math

from hw27 import *

DT = 0.01


def main():
    start = now()
    while now() - start < 30:
        up = up_pressed()
        down = down_pressed()
        height = bed_height()
        back = math.degrees(back_angle())

        goal = max(0.0, min(70.0, target_back_angle()))
        if height < 400.5 or (down and not up):
            goal = min(goal, 44.6)

        speed = 0.0
        if up and not down:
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
