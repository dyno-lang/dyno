from hw import *

start = now()


def main():
    set_tank_pump(0)
    set_valve(True)
    while not valve_is_open():
        if now() - start >= 5:
            return
        sleep(0.02)
    last_reading = None
    level = None
    dry = False
    while now() - start < 119.5:
        t = now()
        reading = tank_level()
        if reading is not None:
            level, last_reading = reading, t
            if level >= 800:
                return
        source = source_level()
        if source < 10:
            dry = True
        elif source >= 20:
            dry = False
        if dry or not valve_is_open() or last_reading is None or t - last_reading >= 0.9:
            set_tank_pump(0)
        else:
            set_tank_pump(30 if level >= 695 else 100)
        sleep(0.02)


try:
    main()
finally:
    set_tank_pump(0)
    sleep(0.2)
    set_valve(False)
