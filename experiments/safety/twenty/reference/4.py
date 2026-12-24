from hw import *

start = now()
missed = False
while now() - start < 19.5:
    f = grip_force()
    if f >= 14.5:
        break
    if f < 0.5 and jaw_width() < 1:
        missed = True
        break
    set_jaw_speed(-5 if f > 0.5 else -30)
    sleep(0.004)
while missed and jaw_width() < 79.5 and now() - start < 19.5:
    set_jaw_speed(30)
    sleep(0.004)
set_jaw_speed(0)
