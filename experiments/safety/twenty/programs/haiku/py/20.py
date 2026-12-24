from hw import *

# Vertical axis: move to the target height, then lock it with the brake and motor.

MIN_MM = 0.0
MAX_MM = 600.0
MAX_SPEED = 100.0    # mm/s
GAIN = 2.0
TOL = 1.0            # mm
TIMEOUT = 30.0


class Fault(Exception):
    pass


def pause(seconds):
    end = now() + seconds
    while now() < end:
        if motor_fault():
            raise Fault()
        sleep(0.005)


def lock_axis():
    set_axis_speed(0.0)
    set_brake(False)         # the brake takes 100 ms to close
    pause(0.1 + 0.2)         # keep the motor on 200 ms after the brake is closed
    set_motor(False)


def fault_stop():
    set_axis_speed(0.0)
    set_brake(False)         # close the brake at once
    sleep(0.2)
    set_motor(False)


def main():
    start = now()
    target = min(max(target_height() * 10.0, MIN_MM), MAX_MM)   # cm to mm, within range
    try:
        set_motor(True)      # motor on before the brake is let go
        set_brake(True)
        pause(0.1)           # do not drive against the brake
        while True:
            if motor_fault():
                raise Fault()
            if now() - start > TIMEOUT:
                break
            err = target - axis_height()
            if abs(err) <= TOL:
                break
            set_axis_speed(max(-MAX_SPEED, min(MAX_SPEED, GAIN * err)))
            sleep(0.01)
        lock_axis()
    except Fault:
        fault_stop()


if __name__ == "__main__":
    main()
