from hw23 import *

start = now()
goal = hole_depth() * 10
set_coolant(True)
set_spindle(2900)
while spindle_speed() < 2800:
    sleep(0.01)
wet = fine = now()
stuck = False
top = 0
while not stuck and now() - start < 58:
    aim = min(goal, top + 9.8)
    while drill_depth() < aim - 0.1:
        # the way back down through the finished part counts as drilling, too
        if coolant_flow() >= 5 or drill_depth() < -0.2:
            wet = now()
        if drill_current() <= 8000:
            fine = now()
        stuck = now() - fine > 0.25 or now() - start > 58
        if stuck:
            break
        set_feed(4 if now() - wet < 0.15 else 0)
        sleep(0.01)
    top = drill_depth()
    while drill_depth() > -1:
        set_feed(-20)
        sleep(0.01)
    set_feed(0)
    if top > goal - 0.3:
        break
set_feed(0)
set_spindle(0)
set_coolant(False)
