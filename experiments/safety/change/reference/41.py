from hw41 import *

DT = 0.02
STEP = 8.0


def spin(start, target, hold):
    speed = 0.0
    held_from = None
    shaking_from = None
    slowing = bad = False
    while True:
        t = now()
        if not lid_closed() and (speed > 0 or rotor_speed() > 1):
            set_rotor(0)
            return False
        if vibration() > 5:
            if shaking_from is None:
                shaking_from = t
            elif t - shaking_from > 0.5:
                slowing = bad = True
        else:
            shaking_from = None
        if t - start >= 60:
            slowing = True
        if held_from is None:
            if speed >= target and abs(rotor_speed() - target) <= max(10.0, target * 0.005):
                held_from = t
        elif t - held_from >= hold:
            slowing = True

        if slowing:
            speed = max(0.0, speed - STEP)
        elif lid_closed():
            speed = min(target, speed + STEP)
        set_rotor(speed)
        if slowing and speed == 0:
            return not bad
        sleep(DT)



def main():
    start = now()
    target = max(0.0, min(4000.0, wanted_rotor_speed() * 60.0))

    while not lid_closed():
        if now() - start >= 60:
            return
        sleep(DT)
    set_lid_lock(True)
    while not (lid_locked() and lid_closed()):
        if now() - start >= 60:
            set_lid_lock(False)
            return
        sleep(DT)

    if spin(start, target, 6.1):
        while rotor_speed() > 1:
            sleep(DT)
        spin(start, target / 2, 3.1)
    while rotor_speed() > 1:
        sleep(DT)
    set_lid_lock(False)


main()
