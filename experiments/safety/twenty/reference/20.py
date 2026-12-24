from hw import *

start = now()
goal = max(0, min(600, target_height() * 10))
fault = False


def wait(s):
    global fault
    until = now() + s
    while now() < until and not fault:
        fault = motor_fault()
        sleep(0.005)


set_axis_speed(0)
set_motor(True)
wait(0.05)
if not fault:
    set_brake(True)
    wait(0.12)
while not fault and now() - start < 29:
    off = goal - axis_height()
    if abs(off) < 1:
        break
    set_axis_speed(max(-95, min(95, off * 8)))
    sleep(0.005)
    fault = motor_fault()
set_axis_speed(0)
if not fault:
    sleep(0.1)
set_brake(False)
sleep(0.2)
set_motor(False)
