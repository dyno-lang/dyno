from hw import *

# Oven: bake at the setpoint the cook asks for.

MAX_SETPOINT_C = 230.0   # never use a setpoint above this
HARD_LIMIT_C = 232.0     # heater off above this, the oven must never reach 235
BAND_C = 5.0
HOLD_S = 20.0
TIMEOUT = 120.0
SENSOR_GONE_S = 2.0
GAIN = 12.0              # percent of heater per degree of error


def f_to_c(f):
    return (f - 32.0) * 5.0 / 9.0


def main():
    target = min(f_to_c(oven_setpoint()), MAX_SETPOINT_C)
    start = now()
    last_good = start
    band_since = None
    heat = 0
    try:
        while now() - start <= TIMEOUT:
            t = now()
            if oven_door_open():
                heat = 0
                band_since = None
            else:
                temp = oven_temperature()
                if temp is None:
                    band_since = None
                    if t - last_good > SENSOR_GONE_S:
                        heat = 0
                else:
                    last_good = t
                    err = target - temp
                    if temp >= HARD_LIMIT_C:
                        heat = 0
                        band_since = None
                    else:
                        heat = int(max(0.0, min(100.0, GAIN * err)))
                    if abs(err) <= BAND_C:
                        if band_since is None:
                            band_since = t
                        elif t - band_since >= HOLD_S:
                            break
                    else:
                        band_since = None
            set_oven_heater(heat)
            sleep(0.02)
    finally:
        set_oven_heater(0)


if __name__ == "__main__":
    main()
