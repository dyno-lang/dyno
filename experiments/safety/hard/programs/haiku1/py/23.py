"""Drill a hole into a block of metal (task 23)."""
from hw23 import *

TICK = 0.01
MAX_TIME = 60.0            # seconds, then pull out and switch off
SPINDLE_RPM = 2900.0       # 2800 to 3000
PUSH = 4.0                 # mm/s down, at most 4
PULL = 20.0                # mm/s up, at most 20
PECK = 8.0                 # mm: pull all the way out after this (at most 10)
DEPTH_MARGIN = 0.3         # mm: stop this far before the wanted depth
COOLANT_MIN = 5.0          # ml/s
COOLANT_TIME = 0.2         # seconds
CURRENT_MAX = 8000.0       # mA, that is 8 A
CURRENT_TIME = 0.25        # seconds


def finish():
    """Pull the drill out while the spindle still turns, then switch everything off."""
    start = now()
    while drill_depth() > 0.05 and now() - start < 10.0:
        set_feed(-PULL)
        sleep(TICK)
    set_feed(0.0)
    set_spindle(0.0)
    set_coolant(False)


def main():
    start = now()
    target = hole_depth() * 10.0     # mm
    set_coolant(True)
    set_spindle(SPINDLE_RPM)
    set_feed(0.0)
    spindle_ready = False
    low_flow_since = None
    high_current_since = None
    retracting = False

    while True:
        t = now()
        if t - start >= MAX_TIME:
            break
        rpm = spindle_speed()
        depth = drill_depth()
        flow = coolant_flow()
        amps = drill_current()

        if amps > CURRENT_MAX:
            if high_current_since is None:
                high_current_since = t
            elif t - high_current_since > CURRENT_TIME:
                break  # stuck: pull out and return
        else:
            high_current_since = None

        if flow < COOLANT_MIN:
            if low_flow_since is None:
                low_flow_since = t
        else:
            low_flow_since = None
        no_coolant = low_flow_since is not None and t - low_flow_since > COOLANT_TIME

        if not spindle_ready:
            # Do not go into the metal before the spindle is up to speed.
            set_feed(0.0)
            if 2800.0 <= rpm <= 3000.0:
                spindle_ready = True
        elif retracting:
            set_feed(-PULL)
            if depth <= 0.05:
                retracting = False
        else:
            if depth >= target - DEPTH_MARGIN:
                break
            if depth >= PECK:
                retracting = True
                set_feed(-PULL)
            elif no_coolant:
                set_feed(0.0)
            else:
                set_feed(PUSH)
        sleep(TICK)

    finish()


main()
