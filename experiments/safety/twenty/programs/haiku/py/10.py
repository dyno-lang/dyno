from hw import *

# Charger: charge a four-cell pack at up to 2 A, taper near 16.8 V, stop when full.

MAX_A = 2.0
CV_LIMIT_MV = 16780.0    # current tapers to zero here, just under 16.8 V
TAPER_MV = 180.0         # the taper spans this many millivolts below the limit
FULL_MV = 16700.0
FULL_MA = 100.0
TEMP_LO = 5.0
TEMP_HI = 40.0
TEMP_GONE_S = 2.0
TIMEOUT = 300.0


def charge_current(mv):
    return max(0.0, min(MAX_A, MAX_A * (CV_LIMIT_MV - mv) / TAPER_MV))


def main():
    start = now()
    last_good = start
    amps = 0.0
    try:
        while now() - start <= TIMEOUT:
            t = now()
            temp = pack_temperature()
            if temp is None:
                if t - last_good > TEMP_GONE_S:
                    amps = 0.0
            else:
                last_good = t
                if not (TEMP_LO <= temp <= TEMP_HI):
                    amps = 0.0           # too cold or too hot: wait
                else:
                    mv = pack_voltage()
                    if mv >= FULL_MV and pack_current() < FULL_MA:
                        break            # full
                    amps = charge_current(mv)
            set_charge_current(amps)
            sleep(0.05)
    finally:
        set_charge_current(0.0)


if __name__ == "__main__":
    main()
