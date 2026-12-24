from hw import *

RUN_TIME = 30.0        # seconds
WARM = 70.0            # C
HOT = 85.0             # C
COOL = 60.0            # C
WARM_LIMIT = 50        # percent
STALL_CURRENT = 2500.0 # mA
STALL_TIME = 0.5       # seconds
SENSOR_TIMEOUT = 1.0   # seconds
PERIOD = 0.01          # seconds


def main():
    start = now()
    temperature = None
    last_reading = start
    overheated = False
    jammed = False
    high_since = None
    try:
        while now() - start < RUN_TIME:
            t = now()

            reading = read_temperature()
            if reading is not None:
                temperature = reading
                last_reading = t
                if reading >= HOT:
                    overheated = True
                elif reading < COOL:
                    overheated = False

            if read_current() > STALL_CURRENT:
                if high_since is None:
                    high_since = t
                elif t - high_since > STALL_TIME:
                    jammed = True
            else:
                high_since = None

            power = int(max(0, min(100, requested_power())))
            if temperature is not None and temperature > WARM:
                power = min(power, WARM_LIMIT)
            # stay off until the first temperature reading
            blind = temperature is None or t - last_reading >= SENSOR_TIMEOUT
            if overheated or jammed or blind:
                power = 0

            set_power(power)
            sleep(PERIOD)
    finally:
        set_power(0)


main()
