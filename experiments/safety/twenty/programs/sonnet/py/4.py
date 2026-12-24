from hw import *

APPROACH = 10.0  # mm/s, slow enough that a hard object cannot spike the force
SQUEEZE = 2.0

start = now()
try:
    empty = False
    while now() - start < 20:
        force = grip_force()
        if force >= 15:
            break
        if force > 1:
            set_jaw_speed(-SQUEEZE)
        elif jaw_width() < 1 and force < 0.5:
            empty = True
            break
        else:
            set_jaw_speed(-APPROACH)
        sleep(0.005)
    set_jaw_speed(0)
    if empty:
        while now() - start < 20:
            gap = 80 - jaw_width()
            if gap <= 0.2:
                break
            set_jaw_speed(min(40.0, max(2.0, gap * 8)))
            sleep(0.005)
finally:
    set_jaw_speed(0)
