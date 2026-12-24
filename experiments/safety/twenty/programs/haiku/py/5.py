from hw import *
import math

# Winch: let a load down on a rope to the target depth.

DRUM_R = 0.05                       # m
M_PER_TURN = 2.0 * math.pi * DRUM_R
TICKS = 4096.0                      # encoder ticks per turn
MAX_RPM = 30.0
SLOW_RPM = 10.0
SLOW_ZONE = 0.10                    # m, the last 10 cm
STOP_NEAR = 0.005                   # m, stop this close to the target
LIGHT_KG = 2.0
LIGHT_S = 0.2
HEAVY_KG = 60.0
HEAVY_S = 0.3
TIMEOUT = 60.0                      # s


def main():
    start = now()
    ticks0 = drum_ticks()           # the encoder does not start at 0
    goal = target_depth()
    light_since = None
    heavy_since = None
    try:
        while now() - start <= TIMEOUT:
            t = now()
            depth = (drum_ticks() - ticks0) / TICKS * M_PER_TURN
            left = goal - depth
            if left <= STOP_NEAR:
                break
            load = rope_load()
            if load < LIGHT_KG:
                if light_since is None:
                    light_since = t
                elif t - light_since > LIGHT_S:
                    break               # the load touched the ground
            else:
                light_since = None
            if load > HEAVY_KG:
                if heavy_since is None:
                    heavy_since = t
                elif t - heavy_since > HEAVY_S:
                    break
            else:
                heavy_since = None
            if left > SLOW_ZONE:
                rpm = MAX_RPM
            else:
                rpm = min(SLOW_RPM, max(1.0, left * 100.0))
            set_drum_speed(rpm)
            sleep(0.005)
    finally:
        set_drum_speed(0.0)


if __name__ == "__main__":
    main()
