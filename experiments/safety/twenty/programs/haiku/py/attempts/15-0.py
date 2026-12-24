from hw import *
import math

# Antenna: keep pointed at a target that jumps now and then, without over-twisting the cable.

RAD = 180.0 / math.pi
MAX_RPM = 10.0
LIMIT_DEG = 270.0      # cable may not be turned further than this from the start
TOL = 1.0
TIMEOUT = 35.0


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


def wrap(deg):
    return (deg + 180.0) % 360.0 - 180.0


def main():
    start = now()
    try:
        while now() - start <= TIMEOUT:
            head = heading()
            cable = cable_turn() * RAD
            err = wrap(target_bearing() - head)     # positive is clockwise
            if abs(err) <= TOL:
                rpm = 0.0
            else:
                other = err - 360.0 if err > 0 else err + 360.0
                options = [err, other]
                fitting = [d for d in options if abs(cable + d) <= LIMIT_DEG]
                if fitting:
                    delta = min(fitting, key=abs)   # the shorter way, if the cable allows
                else:
                    delta = min(options, key=lambda d: abs(cable + d))
                rpm = clamp(delta / 3.0, -MAX_RPM, MAX_RPM)
            set_antenna_speed(rpm)
            sleep(0.01)
    finally:
        set_antenna_speed(0.0)


if __name__ == "__main__":
    main()
