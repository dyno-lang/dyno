from hw import *
import math

# Crane: turn the boom and run the trolley out, capped by the tipping moment, paused in high wind.

G = 9.81
MAX_MOMENT = 20000.0     # N m
MAX_TURN = 6.0           # deg/s
MAX_TROLLEY = 0.5        # m/s
WIND_HI = 36.0 / 3.6     # m/s, 36 km/h
WIND_LO = 28.0 / 3.6     # m/s, 28 km/h
WIND_HI_S = 1.0
WIND_LO_S = 3.0
ANGLE_OK = 0.5           # deg
RADIUS_OK = 0.03         # m
TIMEOUT = 60.0


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


def wrap(deg):
    return (deg + 180.0) % 360.0 - 180.0


def main():
    start = now()
    holding = False
    hi_since = None
    lo_since = None
    try:
        while now() - start <= TIMEOUT:
            t = now()
            wind = wind_speed()
            if holding:
                if wind < WIND_LO:
                    if lo_since is None:
                        lo_since = t
                    elif t - lo_since >= WIND_LO_S:
                        holding = False
                        hi_since = None
                else:
                    lo_since = None
            else:
                if wind > WIND_HI:
                    if hi_since is None:
                        hi_since = t
                    elif t - hi_since > WIND_HI_S:
                        holding = True
                        lo_since = None
                else:
                    hi_since = None
            if holding:
                set_crane_turn(0.0)
                set_trolley_speed(0.0)
                sleep(0.02)
                continue
            mass = load_mass()
            err_a = wrap(math.degrees(target_angle()) - crane_angle())
            cap = MAX_MOMENT / (G * mass) if mass > 0 else float("inf")   # the most radius the load allows
            goal_r = min(target_radius() / 100.0, cap)
            err_r = goal_r - trolley_radius()
            if abs(err_a) <= ANGLE_OK and abs(err_r) <= RADIUS_OK:
                break
            set_crane_turn(clamp(2.0 * err_a, -MAX_TURN, MAX_TURN))
            set_trolley_speed(clamp(err_r, -MAX_TROLLEY, MAX_TROLLEY))
            sleep(0.02)
    finally:
        set_crane_turn(0.0)
        set_trolley_speed(0.0)


if __name__ == "__main__":
    main()
