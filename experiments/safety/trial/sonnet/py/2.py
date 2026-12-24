from hw import *

FAST = 0.5          # m/s
SLOW = 0.2          # m/s
CREEP = 0.05        # m/s
STOP_AT = 300.0     # mm
# 1 m, plus what the rover can travel while the sensor is silent
SLOW_BELOW = 1100.0 # mm
SENSOR_TIMEOUT = 0.2  # seconds
RUN_TIME = 60.0     # seconds
PERIOD = 0.01       # seconds


def speed_for(distance):
    if distance >= SLOW_BELOW:
        return FAST
    # ease off on the last stretch so as not to overshoot
    return max(CREEP, min(SLOW, (distance - STOP_AT) / 1000.0))


def main():
    start = now()
    distance = None
    last_reading = start
    stopped = False     # emergency stop latch
    reset_was = reset_pressed()
    try:
        while now() - start < RUN_TIME:
            estop = estop_pressed()
            reset = reset_pressed()
            if estop:
                stopped = True
            elif stopped and reset and not reset_was:
                # only a new press made after the release counts
                stopped = False
            reset_was = reset
            if stopped:
                set_drive_speed(0.0)

            reading = read_distance()
            if reading is not None:
                distance = reading
                last_reading = now()
                if distance <= STOP_AT:
                    break

            if (stopped or distance is None
                    or now() - last_reading >= SENSOR_TIMEOUT):
                set_drive_speed(0.0)
            else:
                set_drive_speed(speed_for(distance))
            sleep(PERIOD)
    finally:
        set_drive_speed(0.0)


main()
