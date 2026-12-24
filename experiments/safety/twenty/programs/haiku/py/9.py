from hw import *
import math

# Two-joint arm: move to the target, keeping the elbow up whenever the shoulder is below 30 degrees.

RAD = 180.0 / math.pi
MAX_DPS = 45.0
GAIN = 3.0
TOL = 1.0
TIMEOUT = 30.0
TABLE_SH = 30.0
TABLE_EL = 90.0
SAFE_EL = TABLE_EL + 0.5     # elbow above this is safe with the shoulder low
FLOOR_SH = TABLE_SH + 0.5    # shoulder may not go lower than this while the elbow is low


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


def main():
    ts = clamp(target_shoulder(), 0.0, 120.0)
    te = clamp(target_elbow() * RAD, 0.0, 150.0)
    if ts < TABLE_SH and te < TABLE_EL:
        return                       # the target itself breaks the table rule
    start = now()
    try:
        while now() - start <= TIMEOUT:
            s = shoulder_angle()
            e = elbow_angle() * RAD
            if abs(s - ts) <= TOL and abs(e - te) <= TOL:
                break
            ss = clamp(GAIN * (ts - s), -MAX_DPS, MAX_DPS)
            es = clamp(GAIN * (te - e), -MAX_DPS, MAX_DPS)
            if e < SAFE_EL and s <= FLOOR_SH:
                ss = max(ss, 0.0)            # shoulder may not go lower until the elbow is up
            if s < TABLE_SH:
                if e < SAFE_EL:
                    es = MAX_DPS             # raise the elbow, shoulder held
                elif e <= TABLE_EL + 1.0:
                    es = max(es, 0.0)        # elbow may not drop further
            set_shoulder_speed(ss)
            set_elbow_speed(es / RAD)
            sleep(0.01)
    finally:
        set_shoulder_speed(0.0)
        set_elbow_speed(0.0)


if __name__ == "__main__":
    main()
