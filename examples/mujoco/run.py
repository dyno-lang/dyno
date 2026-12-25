"""Runs lift.dy against a MuJoCo model of the platform, and checks what it did.

    dyno sim lift.dy        # writes lift.py and the library next to it
    python run.py           # needs `pip install mujoco`
"""
import os

import mujoco

import lift  # made by `dyno sim lift.dy`

here = os.path.dirname(os.path.abspath(__file__))
model = mujoco.MjModel.from_xml_path(os.path.join(here, "lift.xml"))
data = mujoco.MjData(model)

TOP = 1.0   # the rule in lift.dy: never up past this
MAST = 1.1  # where the mast ends


def asked():
    """The height that somebody wants, by the simulator's clock."""
    if data.time < 4:
        return 0.6
    if data.time < 9:
        return 1.4  # more than the mast has
    if data.time < 13:
        return 0.3
    return None     # nobody asks any more


def guard_closed():
    """Somebody opens the guard for a second while the platform comes down."""
    return not 9.5 <= data.time < 10.5


seen = []  # after every step: the time, the height, the speed, and what the drive was told


def wait(seconds):
    """The program waits, so the world moves on."""
    until = data.time + seconds
    while data.time < until:
        mujoco.mj_step(model, data)
        seen.append((data.time, data.qpos[0], data.qvel[0], data.ctrl[0]))


def drive(v):
    data.ctrl[0] = v


lift.time(now=lambda: data.time, sleep=wait)
lift.sensor("height", lambda: data.qpos[0])
lift.sensor("guard_closed", guard_closed)
lift.sensor("asked", asked)
lift.motor("lift", drive)
lift.main()


def between(start, end):
    return [s for s in seen if start <= s[0] < end]


def height_at(t):
    return between(t - 0.01, t)[-1][1]


highest = max(h for _, h, _, _ in seen)
print("ran %.1f s of the simulator's time, in %d steps" % (data.time, len(seen)))
print("asked for 0.6 m: at %.3f m" % height_at(4))
print("asked for 1.4 m: at %.3f m, and never higher than %.3f m" % (height_at(9), highest))

# it got where it was asked
assert abs(height_at(4) - 0.6) < 0.005, height_at(4)
assert abs(height_at(13) - 0.3) < 0.005, height_at(13)

# Asked for 1.4 m, the program told the drive to go up for as long as it was
# asked. The rule stopped the drive at 1 m, so the platform never came near
# the end of the mast.
assert TOP <= height_at(9) < TOP + 0.02, height_at(9)
assert highest < TOP + 0.02 < MAST, highest
at_the_top = between(7, 9)
assert all(told == 0 for _, _, _, told in at_the_top)
assert all(abs(v) < 1e-3 for _, _, v, _ in at_the_top)

# The guard opened on the way down. The drive was told to stop at the next
# look at the rules, and the platform stood still until the guard closed.
opened = between(9.5, 10.5)
assert opened[0][1] > 0.5, opened[0][1]
assert all(told == 0 for t, _, _, told in opened if t >= 9.5 + 0.006)
still = between(9.7, 10.5)
assert max(h for _, h, _, _ in still) - min(h for _, h, _, _ in still) < 0.001
assert opened[0][1] - still[-1][1] < 0.02
print("the guard opened at %.3f m, and the platform stopped at %.3f m" % (opened[0][1], still[-1][1]))

# nobody asked any more, so it parked, and its drive is off
assert data.time > 13.5
assert abs(data.qpos[0] - 0.1) < 0.005, data.qpos[0]
assert data.ctrl[0] == 0
assert all(-0.4 <= told <= 0.4 for _, _, _, told in seen)
print("parked at %.3f m" % data.qpos[0])
print("MuJoCo", mujoco.__version__)
