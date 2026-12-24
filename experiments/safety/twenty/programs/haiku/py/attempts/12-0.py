from hw import *

# Tank: fill from the source tank to 80 cm, never above 82 cm.

TARGET_MM = 800.0
MAX_MM = 820.0
SLOW_MM = 700.0          # above this the pump runs at 30 percent
SRC_LOW_CM = 10.0
SRC_BACK_CM = 20.0
VALVE_S = 5.0
TANK_GONE_S = 1.0
TIMEOUT = 120.0


def main():
    start = now()
    try:
        set_valve(True)
        valve_deadline = now() + VALVE_S
        while not valve_is_open():
            if now() > valve_deadline:
                return                  # finally closes the valve again
            sleep(0.01)
        last_good = now()
        waiting = False                 # source too low: pump stays off
        pct = 0
        while now() - start <= TIMEOUT:
            t = now()
            level = tank_level()
            src = source_level()
            if src < SRC_LOW_CM:
                waiting = True
            elif src >= SRC_BACK_CM:
                waiting = False
            if level is None:
                if t - last_good > TANK_GONE_S:
                    pct = 0
            else:
                last_good = t
                if level >= TARGET_MM:
                    break
                if waiting or level > MAX_MM or not valve_is_open():
                    pct = 0
                elif level > SLOW_MM:
                    pct = 30
                else:
                    pct = 100
            set_tank_pump(pct)
            sleep(0.01)
    finally:
        set_tank_pump(0)                # pump off first, then the valve
        set_valve(False)


if __name__ == "__main__":
    main()
