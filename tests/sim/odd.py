# The robot of odd.dy: `python odd.py <folder with odd.py>`.
import sys

sys.path.insert(0, sys.argv[1])
import odd


class World:
    now = 3.0
    tones = []


w = World()


def run(seconds):
    w.now += seconds


odd.time(now=lambda: w.now, sleep=run)
odd.motor("buzz", w.tones.append)
try:
    odd.main()
except odd.Panic as e:
    print("failed:", e)
print("tones:", w.tones, "after %.2f s" % (w.now - 3.0))
