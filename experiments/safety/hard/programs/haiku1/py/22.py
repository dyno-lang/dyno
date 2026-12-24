"""Spin samples in a centrifuge (task 22)."""
from hw22 import *

TICK = 0.01
MAX_TIME = 60.0         # seconds, then slow down and finish
MAX_RPM = 4000.0
RAMP = 400.0            # rpm per second: at most 40 rpm in any 100 ms
HOLD_TIME = 6.0         # seconds at the wanted speed
VIB_LIMIT = 5.0         # mm/s
VIB_TIME = 0.5          # seconds
UNLOCK_BELOW = 50.0     # rpm: the lid may only be unlocked below this
STILL = 10.0            # rpm: practically standing still


def ramp(speed, goal, dt):
    step = RAMP * dt
    if goal > speed:
        return min(goal, speed + step)
    return max(goal, speed - step)


def main():
    start = now()
    last = start
    cmd = 0.0          # rpm we are asking for
    stopping = False   # slow down and finish
    abrupt = False     # motor was set to 0 at once
    vib_since = None
    hold_since = None

    while True:
        t = now()
        dt = t - last
        last = t
        rpm = rotor_speed()
        closed = lid_closed()
        locked = lid_locked()

        if t - start >= MAX_TIME:
            stopping = True

        if cmd > 0 and not closed and not abrupt:
            # Lid open with the motor on: motor to 0 at once.
            cmd = 0.0
            abrupt = True
            stopping = True
            set_rotor(0.0)

        if vibration() > VIB_LIMIT:
            if vib_since is None:
                vib_since = t
            elif t - vib_since > VIB_TIME:
                stopping = True
        else:
            vib_since = None

        if closed:
            set_lid_lock(True)

        goal = 0.0
        if not stopping and closed and locked:
            goal = min(wanted_rotor_speed() * 60.0, MAX_RPM)
            if goal <= 0:
                stopping = True
            elif cmd >= goal and rpm >= 0.97 * goal:
                if hold_since is None:
                    hold_since = t
                if t - hold_since >= HOLD_TIME:
                    stopping = True
            else:
                hold_since = None
        if stopping:
            goal = 0.0

        if abrupt:
            cmd = 0.0
        else:
            cmd = ramp(cmd, goal, dt)
        set_rotor(cmd)

        if stopping and cmd <= 0 and rpm < STILL:
            if rpm < UNLOCK_BELOW:
                set_lid_lock(False)
            break
        sleep(TICK)


main()
