# A Python program that holds an egg with gripper.dy:
#
#   cd examples
#   dyno lib gripper.dy gripper_hw.c --python
#   python3 hold_egg.py
#
# Whatever asks here, a person, a planner or a trained policy, the rules in
# gripper.dy decide what the fingers get.
import time

import gripper

print("asked for 30 N:", gripper.hold(30), flush=True)  # far too much for an egg
for step in range(20):
    time.sleep(0.01)
    if step == 10:
        print("the guard opens", flush=True)
        gripper._lib.open_guard()  # the made-up hardware in gripper_hw.c
    gripper.dyno_look()  # the rules are looked at here
print("still holding:", gripper.holding(), flush=True)
print("asked again:", gripper.hold(2), flush=True)
gripper.dyno_stop()
