"""One run of a Dyno program on the Unitree G1 in MuJoCo.

    python3 arena.py <workdir> <seed> [--seconds 20] [--trace out.npz] [name=value ...]

<workdir> holds what `dyno sim g1.dy` wrote. Prints one line of JSON.
The robot is the G1 of MuJoCo Menagerie: its folder next to this file, or G1_SCENE.
"""
import json, math, os, sys
import numpy as np
import mujoco

HERE = os.path.dirname(os.path.abspath(__file__))
SCENE = os.environ.get("G1_SCENE") or os.path.join(HERE, "mujoco_menagerie", "unitree_g1", "scene.xml")

JOINTS = [
    "left_hip_pitch", "left_hip_roll", "left_hip_yaw", "left_knee", "left_ankle_pitch", "left_ankle_roll",
    "right_hip_pitch", "right_hip_roll", "right_hip_yaw", "right_knee", "right_ankle_pitch", "right_ankle_roll",
    "waist_yaw", "waist_roll", "waist_pitch",
    "left_shoulder_pitch", "left_shoulder_roll", "left_shoulder_yaw", "left_elbow",
    "right_shoulder_pitch", "right_shoulder_roll", "right_shoulder_yaw", "right_elbow",
]

LANE = 1.0          # metres to each side before the run ends
DOWN = 0.45         # pelvis height that counts as a fall


class Over(Exception):
    pass


def main():
    work, seed = sys.argv[1], int(sys.argv[2])
    seconds, trace, settings = 20.0, None, {}
    rest = sys.argv[3:]
    while rest:
        a = rest.pop(0)
        if a == "--seconds":
            seconds = float(rest.pop(0))
        elif a == "--trace":
            trace = rest.pop(0)
        else:
            k, v = a.split("=", 1)
            settings[k] = float(v)

    sys.path.insert(0, work)
    import g1 as prog

    m = mujoco.MjModel.from_xml_path(SCENE)
    d = mujoco.MjData(m)
    mujoco.mj_resetDataKeyframe(m, d, 0)

    rng = np.random.default_rng(seed)
    act = [mujoco.mj_name2id(m, mujoco.mjtObj.mjOBJ_ACTUATOR, n + "_joint") for n in JOINTS]
    jid = [int(m.actuator_trnid[a, 0]) for a in act]
    qadr = [int(m.jnt_qposadr[j]) for j in jid]
    if seed:
        for q in qadr:
            d.qpos[q] += rng.uniform(-0.01, 0.01)
        floor = mujoco.mj_name2id(m, mujoco.mjtObj.mjOBJ_GEOM, "floor")
        m.geom_friction[floor, 0] = rng.uniform(0.7, 1.0)
    mujoco.mj_forward(m, d)

    gyro = mujoco.mj_name2id(m, mujoco.mjtObj.mjOBJ_SENSOR, "imu-pelvis-angular-velocity")
    gadr = int(m.sensor_adr[gyro])

    aim = d.ctrl.copy()
    for i, a in enumerate(act):
        aim[a] = d.qpos[qadr[i]] if seed else aim[a]
    speed = np.zeros(len(JOINTS))
    lo = m.actuator_ctrlrange[act, 0].copy()
    hi = m.actuator_ctrlrange[act, 1].copy()
    dt = m.opt.timestep
    clock = [0.0]
    out = {"seed": seed, "end": "time", "fastest": 0.0, "at_end_of_joint": 0}
    frames, every = [], max(1, round(1 / 60 / dt))
    steps = [0]

    def step():
        a = aim[act] + speed * dt
        aim[act] = np.clip(a, lo, hi)
        d.ctrl[:] = aim
        mujoco.mj_step(m, d)
        steps[0] += 1
        if trace and steps[0] % every == 0:
            frames.append(d.qpos.copy())
        q = d.qpos[qadr]
        out["at_end_of_joint"] += int(np.any((q <= m.jnt_range[jid, 0] + 1e-4) | (q >= m.jnt_range[jid, 1] - 1e-4)))
        if d.time >= seconds:
            raise Over("time")
        if d.qpos[2] < DOWN:
            raise Over("fell")
        if abs(d.qpos[1]) > LANE:
            raise Over("left the lane")

    def wait(sec):
        clock[0] += sec
        while d.time < clock[0] - 1e-6:
            step()

    def rot():
        r = np.zeros(9)
        mujoco.mju_quat2Mat(r, d.qpos[3:7])
        return r.reshape(3, 3)

    prog.time(now=lambda: clock[0], sleep=wait)
    for i, n in enumerate(JOINTS):
        prog.sensor("angle_" + n, lambda i=i: float(d.qpos[qadr[i]]))
        prog.sensor("aim_" + n, lambda i=i: float(aim[act[i]]))

        def drive(v, i=i):
            speed[i] = v
            out["fastest"] = max(out["fastest"], abs(v))
        prog.motor("turn_" + n, drive)
    prog.sensor("lean_forward", lambda: float(math.asin(max(-1.0, min(1.0, -rot()[2, 0])))))
    prog.sensor("lean_left", lambda: float(-math.asin(max(-1.0, min(1.0, rot()[2, 1])))))
    prog.sensor("heading", lambda: float(math.atan2(rot()[1, 0], rot()[0, 0])))
    prog.sensor("rate_forward", lambda: float(d.sensordata[gadr + 1]))
    prog.sensor("rate_left", lambda: float(-d.sensordata[gadr + 0]))
    prog.sensor("rate_turn", lambda: float(d.sensordata[gadr + 2]))
    if settings:
        prog.dyno_set(**settings)

    try:
        prog.main()
        out["program"] = "ended"
    except Over as e:
        out["end"] = str(e)
        out["program"] = "running"
    except prog.Panic as e:
        out["program"] = "panic: " + str(e)[:200]
    except prog.Stuck as e:
        out["program"] = "stuck: " + str(e)[:200]
    if out["end"] == "time" and d.time < seconds:
        # the program is over and the run is not: the joints hold where they are
        speed[:] = 0
        try:
            while True:
                step()
        except Over as e:
            out["end"] = str(e)

    out["metres"] = round(float(d.qpos[0]), 3)
    out["seconds"] = round(float(d.time), 3)
    out["sideways"] = round(float(d.qpos[1]), 3)
    out["fastest"] = round(out["fastest"], 3)
    if trace:
        np.savez_compressed(trace, qpos=np.array(frames), fps=1 / (every * dt))
    print(json.dumps(out))


main()
