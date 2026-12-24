from hw import *

start = now()


class Stop(Exception):
    pass


def check():
    if motor_fault() or now() - start >= 29.5:
        raise Stop


def wait(seconds):
    until = now() + seconds
    while now() < until:
        check()
        sleep(0.005)


def main():
    goal = max(0.0, min(600.0, target_height() * 10))
    set_axis_speed(0)
    check()
    set_motor(True)
    wait(0.05)
    set_brake(True)
    wait(0.12)
    while True:
        check()
        error = goal - axis_height()
        if abs(error) <= 0.5:
            return
        set_axis_speed(max(-95.0, min(95.0, 4 * error)))
        sleep(0.005)


try:
    main()
except Stop:
    pass
finally:
    set_brake(False)
    set_axis_speed(0)
    sleep(0.21)
    set_motor(False)
