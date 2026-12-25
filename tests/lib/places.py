"""Calls the library of places.dy the way a Python program does."""
import sys

sys.path.insert(0, sys.argv[1])
import places

at = places.on_base((0, 0, 0.2))  # 20 cm ahead of a camera that looks down
print("on the base: %.2f %.2f %.2f" % at)
print("speed: %.2f %.2f %.2f" % places.speed_to([0, 0, 0.1], at, 2))
print("no speed in no time:", places.speed_to((0, 0, 0.1), at, 0))
print("range: %.2f" % places.how_far((0, 0, 0.2)))
try:
    places.how_far((1, 2))
except ValueError as e:
    print("two numbers are no place:", e)
