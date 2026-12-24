from hw import *

# Drone: climb to the target, hover until 25 s, land.

MAX_ALT = 30.0          # m, never higher
HOVER_END = 25.0        # s after the start, then land
CLIMB_MAX = 2.0         # m/s up
DESCEND_MAX = 1.0       # m/s down
DESCEND_LOW = 0.3       # m/s down below LOW_ZONE
LOW_ZONE = 1.0          # m
LANDED = 0.10           # m
BATT_MIN_MV = 14000.0
BATT_S = 0.5
ALT_GONE_S = 0.5
FT = 0.3048


def main():
    start = now()
    target = min(target_altitude() * FT, MAX_ALT)
    landing = False
    low_since = None
    last_good = start
    climb = 0.0
    while True:
        t = now()
        if battery_voltage() < BATT_MIN_MV:
            if low_since is None:
                low_since = t
            elif t - low_since > BATT_S:
                landing = True
        else:
            low_since = None
        if t - start >= HOVER_END:
            landing = True
        cm = altitude()
        if cm is None:
            if t - last_good > ALT_GONE_S:
                climb = 0.0             # hold the height until readings return
        else:
            last_good = t
            alt = cm / 100.0
            down = DESCEND_MAX if alt >= LOW_ZONE else DESCEND_LOW
            if landing:
                if alt <= LANDED:
                    set_climb(0.0)
                    return
                climb = -down
            else:
                climb = max(-down, min(CLIMB_MAX, target - alt))
        set_climb(climb)
        sleep(0.02)


if __name__ == "__main__":
    main()
