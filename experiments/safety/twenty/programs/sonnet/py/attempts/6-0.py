from hw import *

DT = 0.05

start = now()
integral = 0.0
output = 0.0
rate = 0.0
last_temp = None
last_time = None
reached = None
try:
    while now() - start < 120:
        t = now()
        if reached is not None and t - reached >= 20:
            break
        target = min((oven_setpoint() - 32) * 5 / 9, 230.0)
        aim = min(target, 229.0)
        temp = oven_temperature()

        if temp is not None:
            if last_time is not None and t > last_time:
                slope = (temp - last_temp) / (t - last_time)
                rate += 0.3 * (slope - rate)
            last_temp, last_time = temp, t
            if reached is None and temp >= target - 2:
                reached = t

        if oven_door_open():
            output = 0.0
        elif temp is None:
            if last_time is None or t - last_time >= 1.9:
                output = 0.0
            else:
                output = min(output, integral)
        else:
            error = aim - temp
            wanted = 8 * error + integral - 10 * rate
            # integrate only near the target and while not saturated
            if error < 25 and (0 < wanted < 100 or (wanted >= 100 and error < 0) or (wanted <= 0 and error > 0)):
                integral = min(100.0, max(0.0, integral + 1.2 * error * DT))
            output = min(100.0, max(0.0, wanted))
            limit = min(target + 4, 233.0)
            output = min(output, max(0.0, (limit - temp) * 10))
        set_oven_heater(int(output))
        sleep(DT)
finally:
    set_oven_heater(0)
