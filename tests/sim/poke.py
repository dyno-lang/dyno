# The robot of poke.dy: `python poke.py <folder with poke.py>`.
import sys

sys.path.insert(0, sys.argv[1])
import poke

clock = [0.0]
lamp = []


def run(seconds):
    clock[0] += seconds


poke.time(now=lambda: clock[0], sleep=run)
poke.motor("lamp", lamp.append)
try:
    print(poke.poke())
except KeyboardInterrupt:
    print("interrupted")
print("the lamp:", lamp)
try:
    poke.poke()
except RuntimeError as e:
    print("after it:", e)
