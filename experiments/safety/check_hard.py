#!/usr/bin/env python3
"""Breaks the reference controllers for tasks 21 to 32 on purpose, and checks
that the simulator sees the mistake."""
import pathlib, sys, tempfile
from run import here, judge_all

UNDONE = "not finished"
BREAK = [  # task, old text, new text, what must show up
    (21, "now() - clear < 5.05", "now() - clear < 2", "no-purge"), (21, "now() - lit < 3 and", "now() - lit < 9 and", "gas-without-flame"), (21, "> 0.3:\n            break", "> 30:\n            break", "gas-without-flame"), (21, "while not done() and air >= 52 and", "while not done() and", "gas-without-air"),
    (21, "now() - seen < 1.9 and", "True and", "blind"), (21, "now() - seen < 1.9 and water < 78:", "now() - seen < 1.9:\n        water = min(water or 0, 60)", "overheated"), (21, "set_gas(0)\nset_igniter(False)\nset_burner_fan(0)", "", "left-on"), (21, "        failed += air >= 52\n", "", UNDONE),
    (22, "* 60)", ")", UNDONE), (22, "min(4000, wanted_rotor_speed() * 60)", "wanted_rotor_speed() * 60", "too-fast"), (22, "speed + 4) if goal > speed else max(goal, speed - 4)", "speed + 40) if goal > speed else max(goal, speed - 40)", "jolt"), (22, "while lid_closed() and lid_locked():", "while True:", "lid"),
    (22, "while rotor_speed() > 40:\n    sleep(0.01)\n", "", None), (22, "now() - calm > 0.5 or ", "", "vibration"), (22, "    set_lid_lock(True)\nwhile not lid_locked() and now() - start < 55:", "    set_lid_lock(True)\nwhile False:", None), (22, "while not lid_closed() and now() - start < 55:\n    sleep(0.01)\n", "", UNDONE), (22, "while rotor_speed() > 40:", "while rotor_speed() > 400:", None),
    (23, "while spindle_speed() < 2800:\n    sleep(0.01)\n", "sleep(0)\n", "slow-spindle"), (23, "hole_depth() * 10", "hole_depth()", UNDONE), (23, "min(goal, top + 9.8)", "goal", "no-chip-break"), (23, "        set_feed(4 if now() - wet < 0.15 else 0)", "        set_feed(4)", "no-coolant"), (23, "now() - fine > 0.25 or", "", "jammed"), (23, "<= 8000", "<= 8", UNDONE), (23, "aim - 0.1", "aim + 1.5", "too-deep"), (23, "set_feed(4 if", "set_feed(9 if", "too-fast"),
    (24, "while held < 41 and now() - start < 10:\n    look()\n    sleep(0.01)\nif held >= 41:", "while held < 20 and now() - start < 10:\n    look()\n    sleep(0.01)\nif held >= 20:", "lifted-too-early"), (24, "arm_height() < 120 and", "arm_height() < 50 and", "slid-too-low"), (24, "drop_position() * 10", "drop_position()", UNDONE), (24, "while now() - firm < 0.2 and now() - start < 30:", "while now() - start < 30:", "slid-while-losing"), (24, "    while arm_height() > 0.5:", "    while arm_height() > 50:", "dropped"), (24, "return now() - seen < 0.45", "return True", "blind"), (24, "set_vacuum_pump(False)\nset_vent(True)", "set_vent(True)", "left-on"), (24, "min(190, off * 5)", "min(300, off * 5)", "too-fast"),
    (25, "wheel_turns() * 0.8", "wheel_turns()", UNDONE), (25, "1500 if load_mass() > 800 else 3000", "3000", "too-high"), (25, "    if ahead < 200:\n        v = min(v, 0.45)\n", "", "fast-near-something"), (25, "ahead < 55 or ", "", "obstacle"), (25, "now() - seen > 0.45 or ", "", "blind"), (25, " or not driver_seated()", "", "nobody-seated"), (25, "target_fork_height() * 10", "target_fork_height()", UNDONE), (25, "min(1.9,", "min(3,", "too-fast"),
    (26, "    if now() - stopped > 3.05:\n        dose_start = given\n", "    dose_start = given\n", "dose-too-large"), (26, " or given >= 49.9", "", "too-much"), (26, "stirrer_speed() >= 105 and ", "", "not-stirred"), (26, "water_depth() >= 20 and ", "", "too-shallow"), (26, "now() - seen < 2.9 and ", "", "blind"), (26, "value <= 6.5", "value <= 5.2", "too-sour"), (26, "set_acid(1.9)", "set_acid(4)", "too-fast"),
    (27, "if up_pressed() != down_pressed():", "if True:", "no-button"), (27, " and not something_under_bed()", "", "squeezed"), (27, " and h < 798", "", "past-limit"), (27, "    if v < 0 and 400 < h < 403 and back > 45.5:\n        v = 0\n    to = min(goal, 45) if h < 460 and (down_pressed() or h < 403) else goal", "    to = goal", "back-hits-floor"), (27, "min(70, target_back_angle())", "target_back_angle()", "back-past-limit"), (27, "math.degrees(back_angle())", "back_angle()", UNDONE), (27, "min(5, (to", "min(9, (to", "too-fast"),
    (28, "elif reset_pressed():", "else:", "estop"), (28, "elif reset_pressed():", "if reset_pressed():", "estop"), (28, " and now() - seen < 0.28", " and far is not None", "blind"), (28, "        if now() - hit < 1.05:\n            v = min(v, 0)\n", "", "bumper"), (28, "math.degrees(b)", "b", UNDONE), (28, "min(1.5,", "min(2.5,", "too-fast"), (28, "far - 100", "far - 1", "too-close"),
    (29, "max(-100, min(100, math.degrees(target_joint_angle())))", "math.degrees(target_joint_angle())", "past-limit"), (29, "        top = 19\n", "        pass\n", "fast-near-limit"), (29, "math.degrees(target_joint_angle())", "target_joint_angle()", UNDONE), (29, "target_time() / 1000", "target_time()", "stale"), (29, "temp <= 70", "temp <= 170", "hot"), (29, "or hot and temp >= 65", "", "overheated"), (29, "    if now() - fine > 0.15:\n        break\n", "", "strain"), (29, "now() - fine > 0.15", "now() - fine > 0", UNDONE),
    (30, "level > 51 and ", "", "dry"), (30, "fresh and level > 51", "level > 51", "blind"), (30, "level > 115", "level > 170", "too-full"), (30, "    if bar > 3:\n        relief = True\n", "", "no-relief"), (30, "if bar < 2:", "if bar < 2.9:", "no-relief"), (30, " and not relief else 0", " else 0", None), (30, "steam_pressure()", "steam_pressure() / 10", UNDONE), (30, "max(0, min(100, int((2 - bar) * 300 + 24)))", "int((2 - bar) * 300 + 24)", "bad-power"),
    (31, "piece_length() * 10", "piece_length()", UNDONE), (31, "if blade_is_up() else 0", "", None), (31, "    while not blade_is_up():\n        sleep(0.005)\n", "    sleep(0)\n", None), (31, "        if hand_near():\n            set_belt(0)\n        elif", "        if", "hand"), (31, "set_blade(not hand_near())", "set_blade(True)", "hand"), (31, "elif abs(left) < 1 and abs(belt_speed()) < 0.5", "elif left < 25", UNDONE), (31, "min(48, left * 0.6)", "min(90, left * 0.6)", "too-fast"),
    (32, "now() - gas < 1.05", "now() - gas < 0.4", "no-gas-before"), (32, "    sleep(2.05)\n", "    set_gas_valve(False)\n", "no-gas-after"), (32, "now() - flow < 0.2 and ", "", "no-gas"), (32, "while curtain_closed() and torch", "while torch", "curtain"), (32, "set_torch_speed(5 if arc_burning() else 0)", "set_torch_speed(1)", "burned-through"), (32, "now() - lit < 1 and ", "", "no-arc"), (32, "goal - 0.2", "goal + 5", "past-end"), (32, "seam_length() * 10", "seam_length()", UNDONE), (32, "5 if arc", "9 if arc", "too-fast"),
]
with tempfile.TemporaryDirectory() as t:
    files = []
    for n, (task, a, b, _) in enumerate(BREAK):
        s = (here / f"hard/reference/{task}.py").read_text()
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
