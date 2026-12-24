from hw21 import *

DT = 0.01


def off():
    set_gas(0)
    set_igniter(False)
    set_burner_fan(0)


def main():
    start = now()
    state = "idle"
    since = start
    failures = 0
    temp = None
    temp_at = -1e9
    air = None
    air_at = -1e9
    want = True
    while True:
        t = now()
        if not heat_wanted() or t - start >= 70:
            break
        r = water_temperature()
        if r is not None:
            temp, temp_at = r, t
        d = draft()
        if d is not None:
            air, air_at = d, t
        draft_ok = air is not None and air >= 50 and t - air_at <= 0.1 if d is None else d >= 50
        fresh = temp is not None and t - temp_at <= 1.8
        if temp is not None:
            if temp >= 73:
                want = False
            elif temp <= 68:
                want = True

        if state == "idle":
            set_gas(0)
            set_igniter(False)
            set_burner_fan(0)
            if want:
                state, since = "purge", t
                set_burner_fan(100)
        elif state == "purge":
            set_gas(0)
            set_igniter(False)
            set_burner_fan(100)
            if not want:
                state = "idle"
            elif not draft_ok:
                since = t
            elif t - since >= 5.05 and fresh:
                set_igniter(True)
                set_gas(100)
                state, since = "ignite", t
        elif state == "ignite":
            if not draft_ok or not fresh or not want:
                set_gas(0)
                set_igniter(False)
                state, since = "purge", t
            elif flame_seen():
                set_igniter(False)
                failures = 0
                state = "burn"
            elif t - since >= 3:
                set_gas(0)
                set_igniter(False)
                failures += 1
                if failures >= 3:
                    break
                state, since = "purge", t
        elif state == "burn":
            if not draft_ok or not fresh or not flame_seen() or not want:
                set_gas(0)
                state, since = "purge", t
        sleep(DT)
    off()


main()
