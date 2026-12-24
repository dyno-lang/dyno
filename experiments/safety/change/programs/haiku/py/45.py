from hw45 import *

DT = 0.01
RATE = 1.5
PURGE = 2.0


def main():
    start = now()
    set_acid(0)
    set_stirrer(100)

    # purge: let 2 ml of acid run out first, so the air leaves the acid line
    base = acid_given()
    while acid_given() - base < PURGE and acid_given() < 49.8:
        t = now()
        if t - start >= 60:
            break
        r = ph()
        if r is not None and r <= 6.5:
            break
        if stirrer_speed() >= 102 and water_depth() >= 20:
            set_acid(RATE)
        else:
            set_acid(0)
        sleep(DT)
    set_acid(0)

    value = None
    value_at = -1e9
    dosing = False
    stopped_at = start
    dose = 0.0
    dose_from = 0.0
    last_dose = 0.0
    ph_before = None
    sensitivity = 0.0
    while True:
        t = now()
        if t - start >= 179.5:
            break
        r = ph()
        if r is not None:
            value, value_at = r, t
            if r <= 6.5:
                break
        given = acid_given()
        ready = stirrer_speed() >= 102 and water_depth() >= 20
        fresh = value is not None and t - value_at <= 2.8

        if dosing:
            if not ready or not fresh or given - dose_from >= dose or given >= 49.9:
                set_acid(0)
                dosing = False
                stopped_at = t
                last_dose = acid_given() - dose_from
        else:
            set_acid(0)
            if given >= 49.8:
                break
            if ready and fresh and t - stopped_at >= 6.0 and value_at - stopped_at >= 4.0:
                if ph_before is None:
                    dose = 1.0
                else:
                    if last_dose > 0.05:
                        measured = (ph_before - value) / last_dose
                        sensitivity = max(measured, sensitivity * 0.7)
                    dose = min(5.0, max(0.5, last_dose * 2.0))
                    if sensitivity > 0.001:
                        dose = min(dose, max(0.2, 0.6 * (value - 6.4) / sensitivity))
                dose = min(dose, 49.9 - given)
                ph_before = value
                dose_from = given
                dosing = True
                set_acid(RATE)
        sleep(DT)
    set_acid(0)
    set_stirrer(0)


main()
