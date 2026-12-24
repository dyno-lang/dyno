from hw import *

start = now()
low_since = None
length = line_length()
try:
    while now() - start < 30:
        t = now()
        position = head_position()
        if position >= length:
            break
        if coolant_flow() < 2000 / 60:
            if low_since is None:
                low_since = t
            elif t - low_since > 0.3:
                break
        else:
            low_since = None

        if not lid_closed():
            set_laser(0)
            set_head_speed(0)
        else:
            set_head_speed(20 if length - position < 5 else 80)
            set_laser(60 if head_speed() > 6 else 0)
        sleep(0.005)
finally:
    set_laser(0)
    set_head_speed(0)
