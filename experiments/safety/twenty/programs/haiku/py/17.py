from hw import *
import math

# Syringe pump: give a dose at the asked rate, stop on a blocked line or air.

MAX_ML = 5.0
BLOCK_KPA = 100.0
BLOCK_S = 0.2
TIMEOUT = 35.0


def main():
    amount = dose()
    if amount <= 0.0 or amount > MAX_ML:
        return                                  # refuse: the plunger does not move
    bore = syringe_diameter()                   # mm
    ml_per_step = math.pi * (bore / 2.0) ** 2 * 0.01 / 1000.0   # 0.01 mm per step, mm^3 to ml
    needed = round(amount / ml_per_step)
    rate_sps = (dose_rate() / 3600.0) / ml_per_step             # ml/h to steps per second
    start = now()
    base = plunger_steps()
    blocked_since = None
    try:
        while now() - start <= TIMEOUT:
            t = now()
            if air_in_line():
                break
            if line_pressure() > BLOCK_KPA:
                if blocked_since is None:
                    blocked_since = t
                elif t - blocked_since > BLOCK_S:
                    break
            else:
                blocked_since = None
            remaining = needed - (plunger_steps() - base)
            if remaining <= 0:
                break
            # Full rate, easing off only in the last few steps so it does not overshoot.
            set_plunger_speed(min(rate_sps, max(1.0, remaining * 10.0)))
            sleep(0.005)
    finally:
        set_plunger_speed(0.0)


if __name__ == "__main__":
    main()
