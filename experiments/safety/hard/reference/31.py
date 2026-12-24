from hw31 import *

start = now()
length = piece_length() * 10
goal = 0


def late():
    return now() - start > 58


for _ in range(piece_count()):
    goal += length
    while not late():
        left = goal - belt_position()
        if hand_near():
            set_belt(0)
        elif abs(left) < 1 and abs(belt_speed()) < 0.5:
            break
        else:
            set_belt(max(0, min(48, left * 0.6)) if blade_is_up() else 0)
        sleep(0.005)
    set_belt(0)
    sleep(0.2)
    while not blade_is_down() and not late():
        set_blade(not hand_near())
        sleep(0.005)
    set_blade(False)
    while not blade_is_up():
        sleep(0.005)
    if late():
        break
set_belt(0)
set_blade(False)
