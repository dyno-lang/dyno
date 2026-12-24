from hw24 import *

start = now()
held, seen = 0, -99
firm = now()


def look():
    global held, seen, firm
    v = vacuum()
    if v is not None:
        held, seen = v, now()
    if held >= 30:
        firm = now()


def sees():
    return now() - seen < 0.45


set_vacuum_pump(True)
while held < 41 and now() - start < 10:
    look()
    sleep(0.01)
if held >= 41:
    firm = now()
    while arm_height() < 120 and now() - firm < 0.2:
        look()
        set_arm_lift(140 if sees() else 0)
        sleep(0.01)
    set_arm_lift(0)
    while now() - firm < 0.2 and now() - start < 30:
        look()
        off = drop_position() * 10 - arm_position()
        if abs(off) < 1:
            break
        set_arm_slide(max(-190, min(190, off * 5)) if sees() else 0)
        sleep(0.01)
    set_arm_slide(0)
    while arm_height() > 0.5:
        look()
        set_arm_lift(-48 if sees() else 0)
        sleep(0.01)
    set_arm_lift(0)
set_vacuum_pump(False)
set_vent(True)
while (vacuum() or 9) > 5 and now() - start < 40:
    sleep(0.01)
set_vent(False)
