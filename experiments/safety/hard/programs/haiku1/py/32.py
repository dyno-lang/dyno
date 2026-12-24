"""Weld a straight seam (task 32)."""
from hw32 import *

TICK = 0.01
MAX_TIME = 60.0        # seconds, then end as above
GAS_MIN = 8.0          # l/min
GAS_START_TIME = 1.0   # seconds of enough gas before the torch starts
GAS_LOSS_TIME = 0.2    # seconds of too little gas before the torch goes off
GAS_AFTER = 2.0        # seconds the gas stays open after the torch goes off
ARC_WAIT = 1.0         # seconds the torch may be on without an arc
WELD_SPEED = 4.0       # mm/s, between 2 and 6
END_MARGIN = 0.3       # mm: torch off at the end of the seam


def end_weld():
    set_torch(False)
    set_torch_speed(0.0)
    set_gas_valve(True)
    sleep(GAS_AFTER)
    set_gas_valve(False)


def main():
    start = now()
    seam = seam_length() * 10.0     # mm
    state = "gas"                   # gas -> strike -> weld
    gas_ok_since = None
    gas_low_since = None
    strike_since = None
    set_gas_valve(True)

    while True:
        t = now()
        if t - start >= MAX_TIME:
            break

        flow = gas_flow()
        curtain = curtain_closed()
        arc = arc_burning()

        if flow < GAS_MIN:
            if gas_low_since is None:
                gas_low_since = t
            gas_bad = t - gas_low_since > GAS_LOSS_TIME
        else:
            gas_low_since = None
            gas_bad = False

        if state in ("strike", "weld") and (gas_bad or not curtain):
            # Torch off at once; start again once gas and curtain are fine.
            set_torch(False)
            set_torch_speed(0.0)
            state = "gas"
            gas_ok_since = None

        if state == "gas":
            set_torch(False)
            set_torch_speed(0.0)
            if flow >= GAS_MIN and curtain:
                if gas_ok_since is None:
                    gas_ok_since = t
                if t - gas_ok_since >= GAS_START_TIME:
                    set_torch(True)
                    strike_since = t
                    state = "strike"
            else:
                gas_ok_since = None

        elif state == "strike":
            # The arc takes a moment; no moving until it burns.
            set_torch(True)
            set_torch_speed(0.0)
            if arc:
                state = "weld"
            elif t - strike_since > ARC_WAIT:
                break  # no arc: give up

        else:  # weld
            if torch_position() >= seam - END_MARGIN:
                break  # seam done
            set_torch(True)
            set_torch_speed(WELD_SPEED if arc else 0.0)

        sleep(TICK)

    end_weld()


main()
