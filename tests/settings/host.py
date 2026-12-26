# The same as host.c, from Python: the settings first, then the program.
import sys

sys.path.insert(0, sys.argv[1])
import arm

for values in [{"speed": 0.5}, {"speed": "fast"}, {"speed": float("nan")}, {"sped": 1}, {"rounds": 256}, {"rounds": 1.5}, {"name": 7}]:
    try:
        arm.dyno_set(**values)
        print(values, "taken")
    except ValueError as e:
        print(values, "->", e)
arm.dyno_set(speed=-0.1, rounds=9, name="left")
print("step", arm.step(), "rounds", arm.rounds_left())
arm.dyno_stop()
