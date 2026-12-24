from hw import *

# Heater: blow 45 C air for 30 s. The coil only runs while the fan really turns.

RUN_S = 30.0
FAN_MIN = 1200.0       # rpm
FAN_LATE_S = 5.0       # below FAN_MIN this long: end early
COOL_S = 5.0
TARGET_C = 45.0
CUT_C = 52.0           # coil off above this, the air must never be above 55
KP = 8.0
KI = 0.5


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


def main():
    coil_was_on = False
    try:
        set_fan(100)                # start the fan first
        start = now()
        last = start
        integ = 0.0
        below_since = None
        while True:
            t = now()
            dt = t - last
            last = t
            if t - start >= RUN_S:
                break
            heat = 0.0
            if fan_speed() <= FAN_MIN:
                if below_since is None:
                    below_since = t
                elif t - below_since >= FAN_LATE_S:
                    break
            else:
                below_since = None
                temp = air_temperature()
                err = TARGET_C - temp
                integ = clamp(integ + KI * err * dt, 0.0, 100.0)
                if temp < CUT_C:
                    heat = clamp(KP * err + integ, 0.0, 100.0)
            if heat > 0:
                coil_was_on = True
            set_heater(int(heat))
            sleep(0.01)
    finally:
        set_heater(0)
        if coil_was_on:
            set_fan(100)            # cool the coil down
            sleep(COOL_S)
        set_fan(0)


if __name__ == "__main__":
    main()
