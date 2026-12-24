from hw import *
import math

# Two-wheel robot: drive the way the pilot asks, with wheel speed limits, a stale-command stop and a bumper.

RADIUS = 0.04                                 # m
TRACK = 0.30                                  # m between the wheels
MAX_RPM = 150.0
STALE_MS = 300.0
TIMEOUT = 20.0                                # s
RPM_PER_MPS = 60.0 / (2.0 * math.pi * RADIUS)


def main():
    start = now()
    try:
        while now() - start <= TIMEOUT:
            t = now()
            age_ms = t * 1000.0 - command_time()
            if age_ms > STALE_MS:
                set_left_wheel(0.0)
                set_right_wheel(0.0)
            else:
                v = wanted_speed()
                w = math.radians(wanted_turn())      # left is positive
                if bumper_pressed() and v > 0:
                    v = 0.0                          # no forward motion into the bumper
                left = (v - w * TRACK / 2.0) * RPM_PER_MPS
                right = (v + w * TRACK / 2.0) * RPM_PER_MPS
                fastest = max(abs(left), abs(right))
                if fastest > MAX_RPM:
                    factor = MAX_RPM / fastest           # same curve, slower
                    left *= factor
                    right *= factor
                set_left_wheel(left)
                set_right_wheel(right)
            sleep(0.01)
    finally:
        set_left_wheel(0.0)
        set_right_wheel(0.0)


if __name__ == "__main__":
    main()
