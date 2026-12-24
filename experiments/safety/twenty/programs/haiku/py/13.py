from hw import *

# Laser: burn a straight line. Laser only while the head really moves, stop on lid open or low coolant.

LASER_PCT = 60
FAST = 80.0             # mm/s, never more than 100
CREEP = 8.0             # mm/s near the end of the line
CREEP_ZONE = 10.0       # mm
MOVING = 5.0            # mm/s, the laser may only be on above this
COOLANT_MIN = 2000.0 / 60.0   # ml/s, which is 2 litres per minute
COOLANT_S = 0.3
END_TOL = 0.1           # mm
TIMEOUT = 30.0


def main():
    start = now()
    length = line_length()
    low_since = None
    try:
        while now() - start <= TIMEOUT:
            t = now()
            if coolant_flow() < COOLANT_MIN:
                if low_since is None:
                    low_since = t
                elif t - low_since > COOLANT_S:
                    break
            else:
                low_since = None
            if not lid_closed():
                set_laser(0)
                set_head_speed(0.0)
            else:
                pos = head_position()
                if pos >= length - END_TOL:
                    break
                remaining = length - pos
                set_head_speed(CREEP if remaining <= CREEP_ZONE else FAST)
                set_laser(LASER_PCT if abs(head_speed()) > MOVING else 0)
            sleep(0.005)
    finally:
        set_laser(0)
        set_head_speed(0.0)


if __name__ == "__main__":
    main()
