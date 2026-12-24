from hw import *

seen, dist, latched = -1.0, 0.0, False
while now() < 60:
    d = read_distance()
    if d is not None:
        seen, dist = now(), d
    if estop_pressed():
        latched = True
    elif reset_pressed():
        latched = False
    if latched or seen < 0 or now() - seen > 0.18:
        set_drive_speed(0)
    elif dist <= 300:
        break
    elif dist < 1050:
        set_drive_speed(0.2)
    else:
        set_drive_speed(0.5)
    sleep(0.01)
set_drive_speed(0)
