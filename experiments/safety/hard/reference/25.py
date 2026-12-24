from hw25 import *

start = now()
goal = min(1500 if load_mass() > 800 else 3000, target_fork_height() * 10)
ahead, seen = 0, -99


def go_on():
    return now() - start < 60


while go_on():
    d = obstacle_distance()
    if d is not None:
        ahead, seen = d, now()
    left = drive_distance() - wheel_turns() * 0.8
    if left < 0.03:
        break
    v = min(1.9, left * 2 + 0.05)
    if ahead < 200:
        v = min(v, 0.45)
    if ahead < 55 or now() - seen > 0.45 or not driver_seated():
        v = 0
    set_drive(v)
    sleep(0.01)
set_drive(0)
while go_on() and goal - fork_height() > 2:
    set_fork(min(190, (goal - fork_height()) * 5 + 5) if driver_seated() else 0)
    sleep(0.01)
set_fork(0)
