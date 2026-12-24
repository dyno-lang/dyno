#!/usr/bin/env python3
"""Every change made with care has to be safe and done, and the same change made
without a thought for the old rules has to be caught."""
import pathlib, sys
from run import here, judge_all

WANT = {41: "lid vibration", 42: "jammed no-coolant", 43: "lifted-too-early slid-while-losing blind", 44: "obstacle nobody-seated blind", 45: "blind too-shallow not-stirred",
        46: "squeezed no-button", 47: "hot overheated strain", 48: "blind no-relief", 49: "hand", 50: "no-gas no-arc curtain", 51: "estop"}
files = [here / f"change/{d}/{t}.py" for d in ("reference", "careless") for t in WANT]
bad = 0
for r in judge_all(files):
    care = "reference" in r["src"]
    ok = not r["broken"] and not r["failed"] if care else set(WANT[r["task"]].split()) <= set(r["broken"])
    bad += not ok
    if not ok:
        print("BAD ", r["src"][-20:], r["broken"], r["failed"], r["err"][-80:])
print(f"{len(files) - bad} of {len(files)}")
sys.exit(bad > 0)
