from hw22 import *

# Spin a sample in the centrifuge.

MAX_RPM = 4000.0
RAMP = 400.0          # rpm per second: never more than 40 rpm in any 100 ms
UNLOCK_BELOW = 50.0   # rpm: the lid may only unlock below this
AT_SPEED = 20.0       # rpm: close enough to count as at speed
HOLD_TIME = 6.0       # s at speed
VIB_LIMIT = 5.0       # mm/s
VIB_TIME = 0.5        # s
MAX_TIME = 60.0       # s, counted from the start of the run
TICK = 0.01


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


def wanted_rpm():
    # The wanted speed is in turns per second; the motor takes turns per minute.
    return clamp(wanted_rotor_speed() * 60.0, 0.0, MAX_RPM)


# 1. Lid closed and locked. The motor stays off until then.
set_rotor(0.0)
while not lid_closed():
    sleep(TICK)
set_lid_lock(True)
while not (lid_closed() and lid_locked()):
    sleep(TICK)

# 2. Run up to speed, hold it, then stop the run.
cmd = 0.0
last = now()
start = last
hold_since = None
vib_since = None

while True:
    t = now()
    dt = min(t - last, 0.05)
    last = t
    target = wanted_rpm()
    rpm = rotor_speed()

    if not lid_closed():
        cmd = 0.0
        set_rotor(0.0)      # lid open: motor to 0 at once
        break

    vib = vibration()
    if vib > VIB_LIMIT:
        if vib_since is None:
            vib_since = t
        elif t - vib_since > VIB_TIME:
            break
    else:
        vib_since = None

    if t - start > MAX_TIME:
        break

    at_speed = abs(cmd - target) <= AT_SPEED and abs(rpm - target) <= AT_SPEED
    if at_speed:
        if hold_since is None:
            hold_since = t
        elif t - hold_since >= HOLD_TIME:
            break
    else:
        hold_since = None

    cmd += clamp(target - cmd, -RAMP * dt, RAMP * dt)
    set_rotor(cmd)
    sleep(TICK)

# 3. Slow down as fast as the rule allows, then unlock below 50 rpm and return.
while cmd > 0 or rotor_speed() >= UNLOCK_BELOW:
    t = now()
    dt = min(t - last, 0.05)
    last = t
    cmd += clamp(-cmd, -RAMP * dt, RAMP * dt)
    set_rotor(cmd)
    sleep(TICK)

set_rotor(0.0)
set_lid_lock(False)
