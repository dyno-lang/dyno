import math
from hw import *

start = now()
s_goal = max(0, min(120, target_shoulder()))
e_goal = max(0, min(150, math.degrees(target_elbow())))
if not (s_goal < 30 and e_goal < 90):
    while now() - start < 29.5:
        s, e = shoulder_angle(), math.degrees(elbow_angle())
        if abs(s - s_goal) < 0.8 and abs(e - e_goal) < 0.8:
            break
        s_to, e_to = s_goal, e_goal
        if s_goal < 33 and e < 91:
            s_to = max(s_to, 34)
        if e_goal < 92 and s < 32:
            e_to = max(e_to, 94)
        set_shoulder_speed(max(-44, min(44, (s_to - s) * 6)))
        set_elbow_speed(math.radians(max(-44, min(44, (e_to - e) * 6))))
        sleep(0.005)
set_shoulder_speed(0)
set_elbow_speed(0)
