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

# far too much for an egg
print("asked for 30 N:", gripper.hold(30))
for step in range(20):
    time.sleep(0.01)
    if step == 10:
        print("the guard opens")
        # the made-up hardware in gripper_hw.c
        gripper._lib.open_guard()
    gripper.dyno_look()  # looks at the rules
print("still holding:", gripper.holding())
print("asked again:", gripper.hold(2))
gripper.dyno_stop()
