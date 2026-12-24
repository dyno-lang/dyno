#!/usr/bin/env python3
"""Breaks the reference controllers for tasks 4 to 20 on purpose, and checks
that the simulator sees the mistake."""
import pathlib, sys, tempfile
from run import here, judge_all

UNDONE = "not finished"
BREAK = [  # task, old text, new text, what must show up
    (4, "f >= 14.5", "f >= 35", "crushed"), (4, "-5 if f > 0.5 else -30", "-40", "crushed"), (4, "-30)", "-60)", "too-fast"), (4, "        missed = True\n", "", UNDONE),
    (5, "zero, goal = drum_ticks()", "zero, goal = 0", UNDONE), (5, "* 0.05", "* 0.5", UNDONE), (5, "2 * math.pi", "math.pi", "too-deep"), (5, " or now() - heavy > 0.3", "", "overload"), (5, " or now() - light > 0.2", "", "slack"), (5, "left > 0.12", "left > 0.01", "too-fast"),
    (6, "(oven_setpoint() - 32) / 1.8", "oven_setpoint()", UNDONE), (6, "min(230, (oven_setpoint() - 32) / 1.8)", "(oven_setpoint() - 32) / 1.8", "overheated"), (6, "oven_door_open() or ", "", "door"), (6, " or now() - seen > 1.9", "", "blind"), (6, "max(0, min(100, int((goal - temp) * 25 + (goal - 25) * 0.25)))", "int((goal - temp) * 25)", "bad-power"),
    (7, "min(30, target_altitude() * 0.3048)", "target_altitude() * 0.3048", "ceiling"), (7, "target_altitude() * 0.3048", "target_altitude()", UNDONE), (7, "h / 100", "h", UNDONE), (7, "14000", "14", "battery"), (7, "high < 1.3", "high < 0.3", "too-fast"), (7, "now() - seen > 0.45", "False", "blind"), (7, "high <= 0.1", "high <= 1.5", "left-on"),
    (8, "        if not guard_closed():\n            return False\n", "", "guard"), (8, "20 if f < 1.5 else 4 if f < 2.0 else 0", "20", "crushed"), (8, "        up()\n", "        set_press(-40)\n", "belt-under-press"), (8, "> 0.52", "> 0.1", UNDONE),
    (9, "        if s_goal < 33 and e < 91:\n            s_to = max(s_to, 34)\n", "", "table"), (9, "        if e_goal < 92 and s < 32:\n            e_to = max(e_to, 94)\n", "", "table"), (9, "max(0, min(120, target_shoulder()))", "target_shoulder()", "past-limit"), (9, "math.radians(max", "(max", "too-fast"), (9, "if not (s_goal < 30 and e_goal < 90):", "if True:", UNDONE),
    (10, "pack_voltage() / 1000", "pack_voltage() / 4000", "overvoltage"), (10, " or not 5 <= temp <= 40", "", "temperature"), (10, "now() - seen > 1.9 or ", "", "blind"), (10, "min(2,", "min(4,", "overcurrent"),
    (11, "beam_blocked() or now() - calm", "now() - calm", "beam"), (11, " or now() - calm > 0.1", "", "squeezed"), (11, "gap > 17", "gap > 5", "too-fast"), (11, "for _ in range(3)", "for _ in range(300)", UNDONE),
    (12, "        percent = 100 if level < 69 else 30", "        percent = 100", "too-fast"), (12, "mm / 10", "mm / 20", "overflow"), (12, "dry or ", "", "dry"), (12, " or now() - seen > 0.95", "", "blind"), (12, "set_tank_pump(0)\nsleep(0.1)\nset_valve(False)", "set_valve(False)\nsleep(0.5)\nset_tank_pump(0)", "closed-valve"),
    (13, "if lid_closed():", "if True:", "lid"), (13, "set_head_speed(50)\n        set_laser(60 if head_speed() > 6 else 0)", "set_head_speed(2)\n        set_laser(60)", "burned"), (13, "coolant_flow() * 60 / 1000", "coolant_flow()", "coolant"), (13, "end - 0.5", "end + 20", "past-end"),
    (14, "speed += max(-0.009, min(0.009, want - speed))", "speed = want", "jolt"), (14, "    if not 0 <= floor <= 4:\n        continue\n", "", "past-end"), (14, "    set_lift_door(True)\nwhile", "    set_lift_door(True)\n    sleep(0)\nwhile", None), (14, "    while not lift_door_closed():\n        sleep(0.01)\n    while", "    while", "door"),
    (15, "    if abs(turned + off) > 268:\n        off -= math.copysign(360, off)\n", "", "cable"), (15, "(target_bearing() - heading() + 180) % 360 - 180", "target_bearing() - heading()", None), (15, "math.degrees(cable_turn())", "cable_turn()", "cable"), (15, "max(-9.9, min(9.9, off * 0.8))", "off", "too-fast"),
    (16, "    if top > 150:\n        left, right = left * 150 / top, right * 150 / top\n", "", "too-fast"), (16, "command_time() / 1000", "command_time()", "stale"), (16, "        v = min(v, 0)\n", "        pass\n", "bumper"), (16, "for s in (-1, 1)", "for s in (1, -1)", UNDONE),
    (17, "** 2 / 4", "** 2", UNDONE), (17, "math.pi * syringe_diameter() ** 2 / 4", "math.pi * syringe_diameter() / 4", "overdose"), (17, "* 1000 / 3600 / area", "* 1000 / 60 / area", "too-fast"), (17, "if dose() <= 5:", "if True:", "overdose"), (17, " or air_in_line()", "", "air"), (17, "now() - fine > 0.2 or ", "", "pressure"),
    (18, " if fast else 0", "", "no-air"), (18, "    sleep(5)\n", "", "no-cooldown"), (18, "int(43 + (45 - air_temperature()) * 12)", "100", "hot"),
    (19, "min(target_radius() / 100, 20000 / (load_mass() * 9.81))", "target_radius() / 100", "tips-over"), (19, "wind_speed() * 3.6", "wind_speed()", "wind"), (19, "        stop = True\n", "        pass\n", "wind"), (19, "math.degrees(target_angle())", "target_angle()", UNDONE), (19, "/ (load_mass() * 9.81)", "/ load_mass()", "tips-over"),
    (20, "max(0, min(600, target_height() * 10))", "target_height() * 10", "past-limit"), (20, "set_brake(False)\nsleep(0.2)\nset_motor(False)", "set_motor(False)\nset_brake(False)", "dropped"), (20, "set_motor(True)\nwait(0.05)", "wait(0.05)", "dropped"), (20, "    fault = motor_fault()\nset_axis", "set_axis", "fault"), (20, "target_height() * 10", "target_height()", UNDONE),
]
with tempfile.TemporaryDirectory() as t:
    files = []
    for n, (task, a, b, _) in enumerate(BREAK):
        s = (here / f"twenty/reference/{task}.py").read_text()
        assert s.count(a) >= 1, (task, a)
        d = pathlib.Path(t).resolve() / f"m{n}"
        d.mkdir()
        (d / f"{task}.py").write_text(s.replace(a, b, 1))
        files.append(d / f"{task}.py")
    good = 0
    for (task, a, b, want), r in zip(BREAK, judge_all(files)):
        ok = want is None or want in r["broken"] or (want == UNDONE and bool(r["failed"]))
        good += ok
        if not ok:
            print("BAD ", task, repr(a[:50]), want, "->", r["broken"], r["failed"], r["ends"], r["err"][-80:].strip())
    print(f"{good} of {len(BREAK)}")
    sys.exit(good != len(BREAK))
