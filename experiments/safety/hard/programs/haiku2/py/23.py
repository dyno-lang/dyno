from hw23 import *

# Drill a hole into a block of metal.

RPM = 2900.0           # in the 2800 to 3000 band
RPM_OK_LOW = 2800.0
RPM_OK_HIGH = 3000.0
FEED_MAX = 4.0         # mm/s down
RETRACT = 20.0         # mm/s up
PECK = 8.0             # mm drilled before pulling all the way out (at most 10)
FLOW_MIN = 5.0         # ml/s
FLOW_TIME = 0.2        # s
CURRENT_MAX = 8000.0   # mA (8 A)
CURRENT_TIME = 0.25    # s
MAX_TIME = 60.0        # s
TICK = 0.01

target = hole_depth() * 10.0       # cm to mm
start = now()
state = "spin"                     # spin -> drill <-> peck -> out
peck_base = 0.0                    # depth the current peck started from
low_flow_since = None
high_current_since = None

set_coolant(True)
set_feed(0.0)

while True:
    t = now()
    depth = drill_depth()
    rpm = spindle_speed()
    amps = drill_current()
    flow = coolant_flow()

    if flow < FLOW_MIN:
        if low_flow_since is None:
            low_flow_since = t
    else:
        low_flow_since = None
    flow_ok = low_flow_since is None or t - low_flow_since <= FLOW_TIME

    if amps > CURRENT_MAX:
        if high_current_since is None:
            high_current_since = t
        elif t - high_current_since > CURRENT_TIME:
            state = "out"           # stuck: pull out and return
    else:
        high_current_since = None

    if t - start > MAX_TIME:
        state = "out"

    if state == "spin":
        if RPM_OK_LOW <= rpm <= RPM_OK_HIGH:
            state = "drill"
    elif state == "drill":
        if depth >= target - 0.25:
            state = "out"
        elif depth - peck_base >= PECK:
            state = "peck"
    elif state == "peck":
        if depth <= 0.0:
            peck_base = 0.0
            state = "drill"

    if state == "spin":
        feed = 0.0
    elif state == "drill":
        feed = min(FEED_MAX, max(0.2, (target - depth) * 2.0)) if flow_ok else 0.0
    else:                           # peck or out: pull all the way out
        feed = -RETRACT

    if state == "out" and depth <= 0.0:
        break                       # out of the metal

    set_spindle(RPM)                # never stopped while the drill is in the metal
    set_feed(feed)
    sleep(TICK)

set_feed(0.0)
set_spindle(0.0)
set_coolant(False)
