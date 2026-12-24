import math

from hw46 import *

DT = 0.01


def main():
    start = now()
    both_from = None
    alone = False
    while now() - start < 30:
        up = up_pressed()
        down = down_pressed()
        height = bed_height()
        back = math.degrees(back_angle())

        goal = max(0.0, min(70.0, target_back_angle()))
        if height < 400.5 or (down and not up):
            goal = min(goal, 44.6)

        if up and down:
            both_from = both_from or now()
        else:
            both_from = None
        if both_from and now() - both_from >= 2:
            alone = True
        if alone:
            set_bed_height_speed(max(-39.0, min(39.0, (500 - height) * 4.0)))
            set_back_speed(max(-4.9, min(4.9, (goal - back) * 3.0)))
            sleep(DT)
            continue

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
