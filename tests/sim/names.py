# The robot of names.dy: `python names.py <folder with names.py>`.
import sys

sys.path.insert(0, sys.argv[1])
import names

clock = [0.0]
lamp = []


def run(seconds):
    clock[0] += seconds


names.time(now=lambda: clock[0], sleep=run)
names.motor("lamp", lamp.append)
print(names.look(), names.call(), names.give(), names.time_(), names.sensor_(), names.ran(), names.stop(), lamp)
names.dyno_look()
names.main()
print("a second main:", hasattr(names, "main_"))
names.dyno_stop()
