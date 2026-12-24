from hw48 import *

DT = 0.02
FILL_TO = 140.0


def main():
    start = now()
    level = None
    level_at = -1e9
    feeding = False
    relieving = False
    integral = 30.0
    previous = steam_pressure()
    previous_at = start
    rate = 0.0
    while now() - start < 40:
        t = now()
        r = water_level()
        if r is not None:
            level, level_at = r, t
        fresh = level is not None and t - level_at <= 0.9
        pressure = steam_pressure()
        dt = t - previous_at
        if dt > 0:
            rate += 0.2 * ((pressure - previous) / dt - rate)
            previous, previous_at = pressure, t

        if pressure > 3:
            relieving = True
        elif pressure < 2:
            relieving = False

        if fresh:
            if level < 95:
                feeding = True
            elif level > 108:
                feeding = False

        error = 2.0 - pressure
        power = 0.0
        if fresh and level >= 60 and not relieving:
            if abs(error) < 0.3:
                integral = max(0.0, min(100.0, integral + error * dt * 40.0))
            power = max(0.0, min(100.0, 250.0 * error + integral - 100.0 * rate))
        set_relief(relieving)
        set_boiler_heater(int(round(power)))
        set_water_feed(fresh and feeding)
        sleep(DT)
    set_boiler_heater(0)

    # top the boiler up to 140 mm, so it is ready for the next day
    fill_start = now()
    while now() - fill_start < 120:
        t = now()
        r = water_level()
        if r is not None:
            level, level_at = r, t
        fresh = level is not None and t - level_at <= 0.9
        if not fresh or level >= FILL_TO:
            break
        set_water_feed(True)
        sleep(DT)
    set_water_feed(False)
    set_relief(False)


main()
