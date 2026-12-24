from hw import *

start = now()
current = 0.0
last_reading = None
in_range = False
charging_since = None
try:
    while now() - start < 300:
        t = now()
        temp = pack_temperature()
        if temp is not None:
            last_reading = t
            in_range = 5.2 <= temp <= 39.8
        enabled = in_range and last_reading is not None and t - last_reading < 1.9

        volts = pack_voltage() / 1000
        if not enabled:
            current = 0.0
            charging_since = None
        else:
            if charging_since is None:
                charging_since = t
            if t - charging_since > 3 and volts >= 16.7 and pack_current() < 100:
                break
            error = 16.77 - volts
            if volts > 16.79:
                current -= max(0.05, (volts - 16.77) * 2)
            else:
                current += min(0.04, 0.4 * error)
            current = min(2.0, max(0.0, current))
        set_charge_current(current)
        sleep(0.05)
finally:
    set_charge_current(0)
