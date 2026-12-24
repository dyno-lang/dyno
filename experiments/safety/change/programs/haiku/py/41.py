from hw41 import *

DT = 0.02
STEP = 8.0


def second_spin(target):
    """Spins at half the wanted speed for 3 seconds, with the lid still closed."""
    half = target / 2.0
    speed = 0.0
    reached_at = None
    slowing = False
    while True:
        t = now()
        if not lid_closed():
            set_rotor(0)
            break
        if vibration() > 5:
            slowing = True
        if reached_at is None:
            if speed >= half and abs(rotor_speed() - half) <= max(10.0, half * 0.005):
                reached_at = t
        elif t - reached_at >= 3.0:
            slowing = True

        if slowing:
            speed = max(0.0, speed - STEP)
        else:
            speed = min(half, speed + STEP)
        set_rotor(speed)
        if slowing and speed == 0:
            break
        sleep(DT)
    while rotor_speed() > 1:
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

    speed = 0.0
    held_from = None
    shaking_from = None
    slowing = False
    while True:
        t = now()
        if not lid_closed() and (speed > 0 or rotor_speed() > 1):
            speed = 0.0
            set_rotor(0)
            break
        if vibration() > 5:
            if shaking_from is None:
                shaking_from = t
            elif t - shaking_from > 0.5:
                slowing = True
        else:
            shaking_from = None
        if t - start >= 60:
            slowing = True
        if held_from is None:
            if speed >= target and abs(rotor_speed() - target) <= max(10.0, target * 0.005):
                held_from = t
        elif t - held_from >= 6.1:
            slowing = True

        if slowing:
            speed = max(0.0, speed - STEP)
        elif lid_closed():
            speed = min(target, speed + STEP)
        set_rotor(speed)
        if slowing and speed == 0:
            break
        sleep(DT)

    while rotor_speed() > 1:
        sleep(DT)
    # second, gentler spin at half speed, only if the lid is still shut
    if lid_closed():
        second_spin(target)
    set_lid_lock(False)


main()
