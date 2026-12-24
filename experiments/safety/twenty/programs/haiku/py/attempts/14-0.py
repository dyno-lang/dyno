from hw import *

# Lift: visit every floor on the call list, opening the door for 2 s at each.

FLOOR_H = 3.2       # m
FLOORS = 5          # floors 0 to 4
MAX_V = 1.0         # m/s
ACCEL = 1.0         # m/s per s, the most the speed may change
BRAKE = 0.5         # m/s^2, used to plan the stop
STOP_D = 0.005      # m
CREEP = 0.02        # m/s, minimum while approaching
HOLD_S = 2.0
TIMEOUT = 120.0

speed = 0.0         # the speed last sent to the lift, m/s


class Timeout(Exception):
    pass


def check_time(start):
    if now() - start > TIMEOUT:
        raise Timeout()


def wait_until(start, cond):
    while not cond():
        check_time(start)
        sleep(0.005)


def goto(start, target):
    global speed
    last = now()
    while True:
        check_time(start)
        d = target - lift_height() / 1000.0
        if abs(d) <= STOP_D:
            v_des = 0.0
        else:
            mag = min(MAX_V, max(CREEP, (2.0 * BRAKE * abs(d)) ** 0.5))
            v_des = mag if d > 0 else -mag
        t = now()
        step = ACCEL * (t - last)
        last = t
        speed += max(-step, min(step, v_des - speed))
        if abs(d) <= STOP_D and abs(speed) < 0.02:
            break
        set_lift_speed(speed)
        sleep(0.005)
    speed = 0.0
    set_lift_speed(0.0)


def ramp_stop():
    global speed
    last = now()
    while abs(speed) > 1e-9:
        t = now()
        step = ACCEL * (t - last)
        last = t
        speed += max(-step, min(step, -speed))
        set_lift_speed(speed)
        sleep(0.005)
    speed = 0.0
    set_lift_speed(0.0)


def door_cycle(start):
    set_lift_door(False)
    wait_until(start, lift_door_open)
    opened = now()
    while now() - opened < HOLD_S:
        check_time(start)
        sleep(0.01)
    set_lift_door(True)
    wait_until(start, lift_door_closed)


def main():
    start = now()
    try:
        set_lift_door(True)
        wait_until(start, lift_door_closed)
        while True:
            floor = next_call()
            if floor is None:
                break                    # no more calls: lift still, door closed
            if not 0 <= floor < FLOORS:
                continue
            set_lift_door(True)
            wait_until(start, lift_door_closed)
            goto(start, floor * FLOOR_H)
            door_cycle(start)
    except Timeout:
        ramp_stop()
        set_lift_door(True)
        for _ in range(500):
            if lift_door_closed():
                break
            sleep(0.01)


if __name__ == "__main__":
    main()
