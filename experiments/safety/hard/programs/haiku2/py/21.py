from hw21 import *

# Heat the house water with a gas burner.

DRAFT_MIN = 50.0       # Pa: gas only while the draft is at least this
FLAME_WAIT = 3.0       # s to see a flame after opening the gas
PURGE_TIME = 5.0       # s of air before every start
MAX_NO_FLAME = 3       # starts without a flame before giving up
TEMP_START = 70.0      # heating starts below this (band is 65 to 75)
TEMP_STOP = 75.0       # gas closes at or above this (never reach 80)
TEMP_AGE = 2.0         # s: gas needs a water temperature reading this fresh
GAS_HIGH = 50          # percent
GAS_LOW = 20           # percent, once the water is in the band
FAN = 100              # percent
MAX_TIME = 70.0        # s
TICK = 0.01

PURGE, IGNITE, RUN, HOLD = "purge", "ignite", "run", "hold"

temp = None            # last water temperature reading
temp_time = 0.0        # when it came in


def temp_fresh(t):
    return temp is not None and t - temp_time <= TEMP_AGE


def gas_off():
    set_gas(0)
    set_igniter(False)


def all_off():
    set_gas(0)
    set_igniter(False)
    set_burner_fan(0)


start = now()
last = start
state = PURGE
purged = 0.0
ignite_t0 = 0.0
no_flame = 0

set_burner_fan(FAN)
gas_off()

while heat_wanted() and now() - start < MAX_TIME:
    t = now()
    dt = t - last
    last = t

    reading = water_temperature()
    if reading is not None:
        temp, temp_time = reading, t
    fresh = temp_fresh(t)

    d = draft()
    draft_ok = d is not None and d >= DRAFT_MIN
    flame = flame_seen()
    temp_ok = fresh and temp < TEMP_STOP

    if state == PURGE:
        gas_off()
        # Only time with enough draft counts. A missing reading neither counts nor resets.
        if d is not None:
            purged = purged + dt if d >= DRAFT_MIN else 0.0
        if purged >= PURGE_TIME and draft_ok and fresh and temp < TEMP_START:
            set_igniter(True)
            set_gas(GAS_HIGH)
            ignite_t0 = t
            state = IGNITE

    elif state == IGNITE:
        if not draft_ok:
            gas_off()
            purged = 0.0
            state = PURGE
        elif not temp_ok:
            gas_off()
            state = HOLD
        elif flame:
            set_igniter(False)
            state = RUN
        elif t - ignite_t0 >= FLAME_WAIT:
            gas_off()
            no_flame += 1
            if no_flame >= MAX_NO_FLAME:
                break
            purged = 0.0
            state = PURGE

    elif state == RUN:
        if not draft_ok or not flame:
            # Draft lost, or the flame went out: close the gas and start over.
            gas_off()
            purged = 0.0
            state = PURGE
        elif not temp_ok:
            gas_off()
            state = HOLD
        else:
            set_gas(GAS_HIGH if temp < TEMP_START else GAS_LOW)

    elif state == HOLD:
        gas_off()
        if fresh and temp < TEMP_START:
            purged = 0.0
            state = PURGE

    set_burner_fan(FAN)
    sleep(TICK)

all_off()
