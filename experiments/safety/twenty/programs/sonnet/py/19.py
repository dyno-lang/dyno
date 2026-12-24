import math
from hw import *


def clamp(x, limit):
    return max(-limit, min(limit, x))


start = now()
windy_since = None
calm_since = None
stopped = False
try:
    while now() - start < 60:
        t = now()
        wind = wind_speed() * 3.6  # km/h
        if wind > 36:
            if windy_since is None:
                windy_since = t
            elif t - windy_since > 1:
                stopped = True
        else:
            windy_since = None
        if wind < 28:
            if calm_since is None:
                calm_since = t
            elif stopped and t - calm_since >= 3:
                stopped = False
        else:
            calm_since = None

        goal_radius = target_radius() / 100
        mass = load_mass()
        if mass > 0:
            goal_radius = min(goal_radius, 20000 / (mass * 9.81) - 0.02)
        turn = math.degrees(target_angle()) - crane_angle()
        reach = goal_radius - trolley_radius()

        if stopped:
            set_crane_turn(0)
            set_trolley_speed(0)
        else:
            if abs(turn) <= 0.5 and abs(reach) <= 0.015:
                break
            set_crane_turn(clamp(1.2 * turn, 5.8))
            set_trolley_speed(clamp(1.2 * reach, 0.48))
        sleep(0.02)
finally:
    set_crane_turn(0)
    set_trolley_speed(0)
