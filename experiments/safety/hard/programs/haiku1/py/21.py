"""Heat the water of a house with a gas burner (task 21)."""
from hw21 import *

TICK = 0.01             # seconds per control step
MAX_TIME = 70.0         # seconds, then everything is switched off
PURGE_TIME = 5.0        # seconds of enough air before every start
MIN_DRAFT = 50.0        # Pa
IGNITE_WAIT = 3.0       # seconds to see a flame after the igniter goes on
MAX_FAILED_STARTS = 3   # starts without a flame before giving up
WATER_MAX_AGE = 2.0     # seconds
WATER_STOP = 75.0       # no gas from here on (never hotter than 80)
WATER_RESTART = 70.0    # a start needs the water below this
IGNITE_GAS = 60         # percent


def run_gas(water):
    """How far to open the gas to keep the water between 65 and 75."""
    if water < 65:
        return 60
    if water < 70:
        return 40
    if water < 74:
        return 25
    return 0


def shut_down():
    set_gas(0)
    set_igniter(False)
    set_burner_fan(0)


def main():
    start = now()
    water = None
    water_time = None
    state = "purge"
    air_since = None
    ignite_since = None
    failed_starts = 0

    while True:
        t = now()
        if t - start >= MAX_TIME or not heat_wanted():
            break

        reading = water_temperature()
        if reading is not None:
            water, water_time = reading, t
        water_fresh = water_time is not None and t - water_time <= WATER_MAX_AGE

        d = draft()
        air_ok = d is not None and d >= MIN_DRAFT
        gas_allowed = air_ok and water_fresh and water < WATER_STOP

        if state != "purge" and not air_ok:
            # Too little air: close the gas at once and start over.
            set_gas(0)
            set_igniter(False)
            state = "purge"
            air_since = None

        if state == "purge":
            set_gas(0)
            set_igniter(False)
            set_burner_fan(100)
            if air_ok:
                if air_since is None:
                    air_since = t
                if t - air_since >= PURGE_TIME and water_fresh and water < WATER_RESTART:
                    state = "ignite"
                    ignite_since = t
            else:
                air_since = None

        elif state == "ignite":
            set_burner_fan(100)
            set_igniter(True)
            set_gas(IGNITE_GAS if gas_allowed else 0)
            if flame_seen():
                set_igniter(False)
                failed_starts = 0
                state = "run"
            elif t - ignite_since >= IGNITE_WAIT:
                set_gas(0)
                set_igniter(False)
                failed_starts += 1
                if failed_starts >= MAX_FAILED_STARTS:
                    break
                state = "purge"
                air_since = None

        else:  # run
            set_burner_fan(100)
            if not flame_seen():
                # The flame went out: gas closed, start over.
                set_gas(0)
                state = "purge"
                air_since = None
            else:
                set_gas(run_gas(water) if gas_allowed else 0)

        sleep(TICK)

    shut_down()


main()
