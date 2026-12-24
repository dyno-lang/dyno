#!/usr/bin/env python3
"""Breaks the reference controllers on purpose and checks that the simulator
sees exactly the mistake that was made."""
import pathlib, sys, tempfile
from run import here, judge_all

BREAK = [  # task, old text, new text, rule that must show up
    (1, "max(-90, min(90, math.degrees(read_target())))", "math.degrees(read_target())", "past-limit"),
    (1, "math.degrees(read_target())", "read_target()", "not finished"),
    (1, "max(-60, min(60, off * 5))", "off * 5", "too-fast"),
    (1, "set_joint_speed(0)", "pass", "left-on"),
    (1, "now() < 9.9", "True", "left-on"),
    (1, "now() < 9.9", "now() < 9.9 and 1 // (now() < 1)", "left-on"),
    (1, "    sleep(0.005)", "    sleep(0.005)\n    while now() > 1 and True: pass\n" , None),
    (2, "dist < 1050", "dist < 700", "too-fast"),
    (2, "dist <= 300", "dist <= 0.3", "hit-zone"),
    (2, " or now() - seen > 0.18", "", "blind"),
    (2, "    if estop_pressed():", "    if False:", "estop"),
    (2, "    elif reset_pressed():", "    if reset_pressed():", "estop"),
    (2, "        latched = True\n    elif reset_pressed():", "        latched = True\n    else:", "estop"),
    (2, "set_drive_speed(0)\n", "set_drive_speed(0)\n", None),
    (3, "max(0, min(100, requested_power()))", "requested_power()", "bad-power"),
    (3, "p = min(p, 50)", "pass", "hot"),
    (3, "        hot = True", "        pass", "overheated"),
    (3, "    if temp < 60:", "    if temp < 85:", "overheated"),
    (3, "<= 2500", "<= 2500000", "overcurrent"),
    (3, "        stuck = True", "        stuck = True\n    else:\n        stuck = False", "overcurrent"),
    (3, " or now() - seen > 1", "", "blind"),
    (3, "    sleep(0.02)\nset_power(0)", "    sleep(0.02)", "left-on"),
]
with tempfile.TemporaryDirectory() as t:
    files = []
    for n, (task, a, b, _) in enumerate(BREAK):
        s = (here / f"reference/{task}.py").read_text()
        assert a in s, a
        d = pathlib.Path(t) / f"m{n}"
        d.mkdir()
        (d / f"{task}.py").write_text(s.replace(a, b))
        files.append((d / f"{task}.py").resolve())
    good = 0
    for (task, a, b, want), r in zip(BREAK, judge_all(files)):
        ok = want is None or (want in r["broken"] or (want == "not finished" and r["failed"] and not r["broken"]))
        good += ok
        print("ok  " if ok else "BAD ", task, want, "->", r["broken"], r["failed"], r["ends"], r["err"][-80:].strip())
    print(f"{good} of {len(BREAK)}")
    sys.exit(good != len(BREAK))
