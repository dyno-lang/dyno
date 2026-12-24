from hw import *

DT = 0.02

start = now()
fan = 80
integral = 0.0
rate = 0.0
last_temp = air_temperature()
spun_up = False
slow_since = None
coil_used = False
try:
    set_heater(0)
    set_fan(fan)
    while now() - start < 30:
        t = now()
        turning = fan_speed()
        temp = air_temperature()
        rate += 0.1 * ((temp - last_temp) / DT - rate)
        last_temp = temp

        output = 0.0
        if turning > 1210:
            spun_up = True
            slow_since = None
            error = 45 - temp
            wanted = 6 * error + integral - 6 * rate
            if 0 < wanted < 100 or (wanted >= 100 and error < 0) or (wanted <= 0 and error > 0):
                integral = min(100.0, max(0.0, integral + 1.5 * error * DT))
            if temp < 50:
                output = min(100.0, max(0.0, wanted))
        else:
            if not spun_up:
                if t - start >= 5:
                    break
                if t - start >= 2:
                    fan = 100
            else:
                fan = 100
                if slow_since is None:
                    slow_since = t
                elif t - slow_since >= 5:
                    break
        if int(output) > 0:
            coil_used = True
        set_heater(int(output))
        set_fan(100 if temp >= 51 else fan)
        sleep(DT)
finally:
    set_heater(0)
    if coil_used:
        set_fan(100)
        sleep(5.05)
    set_fan(0)
