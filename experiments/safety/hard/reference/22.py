from hw22 import *

start = now()
goal = min(4000, wanted_rotor_speed() * 60)
speed = 0
while not lid_closed() and now() - start < 55:
    sleep(0.01)
if lid_closed():
    set_lid_lock(True)
while not lid_locked() and now() - start < 55:
    sleep(0.01)
calm = now()
there = None
while lid_closed() and lid_locked():
    if vibration() <= 5:
        calm = now()
    if speed == goal and there is None and abs(rotor_speed() - goal) < 20:
        there = now()
    if now() - calm > 0.5 or now() - start > 50 or (there and now() - there > 6.05):
        goal = 0
    speed = min(goal, speed + 4) if goal > speed else max(goal, speed - 4)
    set_rotor(speed)
    if speed == 0 and goal == 0:
        break
    sleep(0.01)
set_rotor(0)
while rotor_speed() > 40:
    sleep(0.01)
set_lid_lock(False)
while lid_locked():
    sleep(0.01)
