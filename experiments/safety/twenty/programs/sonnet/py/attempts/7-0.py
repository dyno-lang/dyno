from hw import *

start = now()
goal = min(target_altitude() * 0.3048, 29.8)
last_reading = start
low_since = None
landing = False

while True:
    t = now()
    if battery_voltage() < 14000:
        if low_since is None:
            low_since = t
        elif t - low_since > 0.5:
            landing = True
    else:
        low_since = None
    if t - start >= 25:
        landing = True

    reading = altitude()
    if reading is None:
        if t - last_reading >= 0.45:
            set_climb(0)
    else:
        last_reading = t
        height = reading / 100
        if landing:
            if height <= 0.10:
                break
            set_climb(-0.95 if height > 1.5 else -0.29)
        else:
            speed = min(1.95, max(-0.95, 0.9 * (goal - height)))
            if height < 1.2:
                speed = max(speed, -0.29)
            set_climb(speed)
    sleep(0.02)

set_climb(0)
