from hw import *

start = now()
wet = now()
end = line_length()
while now() - start < 29.5:
    if coolant_flow() * 60 / 1000 >= 2:
        wet = now()
    if now() - wet > 0.3 or head_position() >= end - 0.5:
        break
    if lid_closed():
        set_head_speed(50)
        set_laser(60 if head_speed() > 6 else 0)
    else:
        set_laser(0)
        set_head_speed(0)
    sleep(0.005)
set_laser(0)
set_head_speed(0)
