"""Prints a run that `run.py --trace` kept: python3 look.py work/<name>/run<seed>.npz [every]"""
import math, os, sys
import numpy as np
import mujoco
HERE = os.path.dirname(os.path.abspath(__file__))
m = mujoco.MjModel.from_xml_path(os.environ.get("G1_SCENE") or os.path.join(HERE, "mujoco_menagerie", "unitree_g1", "scene.xml"))
d = mujoco.MjData(m)
z = np.load(sys.argv[1]); Q = z["qpos"]; fps = float(z["fps"])
lf = mujoco.mj_name2id(m, mujoco.mjtObj.mjOBJ_BODY, "left_ankle_roll_link"); rf = mujoco.mj_name2id(m, mujoco.mjtObj.mjOBJ_BODY, "right_ankle_roll_link")
step = int(sys.argv[2]) if len(sys.argv) > 2 else 6
print("  t     x     y     z   fwd  left   yaw |  Lz    Rz   Lx-px Rx-px  Ly-py Ry-py")
for k in range(0, len(Q), step):
    d.qpos[:] = Q[k]; mujoco.mj_forward(m, d)
    r = np.zeros(9); mujoco.mju_quat2Mat(r, d.qpos[3:7]); r = r.reshape(3,3)
    fwd = math.asin(max(-1,min(1,-r[2,0]))); left = -math.asin(max(-1,min(1,r[2,1]))); yaw = math.atan2(r[1,0], r[0,0])
    L = d.xpos[lf]; R = d.xpos[rf]; p = d.qpos[:3]
    print("%5.2f %5.2f %5.2f %5.2f %5.2f %5.2f %5.2f | %4.2f %4.2f  %5.2f %5.2f  %5.2f %5.2f" % (k/fps, p[0], p[1], p[2], fwd, left, yaw, L[2], R[2], L[0]-p[0], R[0]-p[0], L[1]-p[1], R[1]-p[1]))
