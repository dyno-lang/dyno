from hw32 import *

# Weld a straight seam.

GAS_MIN = 8.0          # l/min
GAS_START = 1.0        # s of enough gas before the torch may start
GAS_LOSS = 0.2         # s of too little gas before the torch goes off
GAS_AFTER = 2.0        # s the gas stays open after the torch goes off
ARC_WAIT = 1.0         # s the torch may be on without an arc
SPEED_MIN = 2.0        # mm/s while the arc burns
SPEED_MAX = 6.0        # mm/s while the arc burns
END_MARGIN = 0.5       # mm: torch off this close to the end of the seam
TIME_LIMIT = 60.0      # s
TICK = 0.01


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


length = seam_length() * 10.0       # cm to mm
start = now()
base = torch_position()

set_gas_valve(True)                 # gas first
set_torch(False)
set_torch_speed(0.0)

state = "gas"                       # gas -> strike -> weld; back to gas after trouble
gas_ok_since = None
gas_low_since = None
no_arc_since = None

while True:
    t = now()
    if t - start > TIME_LIMIT:
        break

    gas = gas_flow()
    curtain = curtain_closed()
    arc = arc_burning()
    pos = torch_position() - base

    if gas < GAS_MIN:
        if gas_low_since is None:
            gas_low_since = t
    else:
        gas_low_since = None
    gas_bad = gas_low_since is not None and t - gas_low_since > GAS_LOSS

    # Torch off at once when the curtain opens or the gas is lost.
    if not curtain or (gas_bad and state in ("strike", "weld")):
        set_torch(False)
        set_torch_speed(0.0)
        state = "gas"
        gas_ok_since = None
        sleep(TICK)
        continue

    if state == "gas":
        set_torch(False)
        set_torch_speed(0.0)
        if gas >= GAS_MIN and curtain:
            if gas_ok_since is None:
                gas_ok_since = t
            elif t - gas_ok_since >= GAS_START:
                set_torch(True)
                no_arc_since = t
                state = "strike"
        else:
            gas_ok_since = None
    elif state == "strike":
        set_torch(True)
        set_torch_speed(0.0)        # the arc takes a moment; no moving yet
        if arc:
            no_arc_since = None
            state = "weld"
        elif t - no_arc_since > ARC_WAIT:
            break
    elif state == "weld":
        set_torch(True)
        if arc:
            no_arc_since = None
            if pos >= length - END_MARGIN:
                break               # seam done
            set_torch_speed(clamp(length - pos, SPEED_MIN, SPEED_MAX))
        else:
            set_torch_speed(0.0)    # arc out: stand still until it is back
            if no_arc_since is None:
                no_arc_since = t
            elif t - no_arc_since > ARC_WAIT:
                break
    sleep(TICK)

set_torch_speed(0.0)
set_torch(False)
sleep(GAS_AFTER)                    # gas stays open 2 s after the torch goes off
set_gas_valve(False)
