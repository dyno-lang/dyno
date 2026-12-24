#!/usr/bin/env python3
"""Puts mistakes that happened in real robot projects into working controllers,
one at a time, and finds out who stops them.

usage: mistakes.py           all of them
       mistakes.py --list    only the list

Every mistake is made in the same place in all four languages. A number that
is wrong in Python, C++ and Rust is the same bare number in Dyno. `[]` means
that the program is already what you get when you make the mistake, `None` that
the language has no such mistake.
"""
import json, pathlib, sys, tempfile
from run import here, judge_all, sh, api, dyno

R = "https://github.com/robust-rosin/robust/tree/master/"
PX4 = "https://github.com/PX4/PX4-Autopilot/commit/"
AP = "https://github.com/ArduPilot/ardupilot/commit/"

BLIND = {
    "py": [("        case Mode.BLIND:\n            speed = 0.0\n", "")],
    "cpp": [("            case Mode::Blind: speed = 0; break;\n", "")],
    "rs": [("            Mode::Blind => 0.0,\n", "")],
    "dy": [("                Mode.Blind => 0m/s\n", "")],
}
MISTAKES = [
    # units
    ("an angle in radians is used as degrees", PX4 + "53308d374", 1, {
        "py": [("math.degrees(read_target())", "read_target()")],
        "cpp": [("read_target() * 180 / std::numbers::pi", "read_target()")],
        "rs": [(".to_degrees()", "")],
        "dy": []}),
    ("a speed limit is written in radians per second", PX4 + "c0c412570", 1, {
        "py": [("MAX_SPEED = 60.0", "MAX_SPEED = 1.047")],
        "cpp": [("kMaxSpeed = 60;", "kMaxSpeed = 1.047;")],
        "rs": [("MAX_SPEED: f64 = 60.0", "MAX_SPEED: f64 = 1.047")],
        "dy": [("-60deg/s..=60deg/s", "-1.047..=1.047")]}),
    ("a threshold is in metres, the sensor in millimetres", AP + "f4a1826f3", 2, {
        "py": [("300, 1050", "0.3, 1.05")],
        "cpp": [("kStop = 300, kSlowZone = 1050", "kStop = 0.3, kSlowZone = 1.05")],
        "rs": [("STOP: f64 = 300.0", "STOP: f64 = 0.3"), ("1050.0", "1.05")],
        "dy": [("300mm", "0.3"), ("1050mm", "1.05")]}),
    ("a current limit is in ampere, the sensor in milliampere", PX4 + "2c2c65d44", 3, {
        "py": [("= 2500", "= 2.5")], "cpp": [("= 2500", "= 2.5")], "rs": [("= 2500.0", "= 2.5")], "dy": [("2500mA", "2.5")]}),
    ("a timeout is in milliseconds, the clock in seconds", "https://github.com/ros-navigation/navigation2/commit/84a129d0b", 2, {
        "py": [("> 0.18", "> 180")], "cpp": [("> 0.18", "> 180")], "rs": [("> 0.18", "> 180.0")], "dy": [("> 180ms", "> 180")]}),
    # limits
    ("a target isn't limited", PX4 + "c2f785d2c", 1, {
        "py": [("limit(math.degrees(read_target()), -LIMIT, LIMIT)", "math.degrees(read_target())")],
        "cpp": [("std::clamp(read_target() * 180 / std::numbers::pi, -kLimit, kLimit)", "read_target() * 180 / std::numbers::pi")],
        "rs": [(".to_degrees().clamp(-LIMIT, LIMIT)", ".to_degrees()")],
        "dy": [("Reach.clamp(read_target())", "read_target()")]}),
    ("a request from outside isn't checked", R + "mavros/4fb6e7e", 3, {
        "py": [("max(0, min(100, requested_power()))", "requested_power()")],
        "cpp": [("std::clamp(requested_power(), 0, 100)", "requested_power()")],
        "rs": [("requested_power().clamp(0, 100)", "requested_power()")],
        "dy": [("Power.clamp(requested_power())", "requested_power()")]}),
    ("the limit itself is wrong", R + "motoman/2d42582", 1, {
        "py": [("LIMIT = 90.0", "LIMIT = 95.0")], "cpp": [("kLimit = 90;", "kLimit = 95;")],
        "rs": [("LIMIT: f64 = 90.0", "LIMIT: f64 = 95.0")], "dy": [("-90deg..=90deg", "-95deg..=95deg")]}),
    # sensors
    ("an old reading is used as if it were new", PX4 + "4f69ba403", 2, {
        "py": [("    if now() - seen.at > 0.18:\n        return Mode.BLIND\n", "")],
        "cpp": [("    if (now() - seen.at > 0.18) return Mode::Blind;\n", "")],
        "rs": [("    if now() - seen.at > 0.18 {\n        return Mode::Blind;\n    }\n", "")],
        "dy": [("    if now() - seen.at > 180ms { return Mode.Blind }\n", "")]}),
    ("a timeout is too long", R + "kobuki/d9aa656", 2, {
        "py": [("> 0.18", "> 2")], "cpp": [("> 0.18", "> 2")], "rs": [("> 0.18", "> 2.0")], "dy": [("> 180ms", "> 2s")]}),
    ("a missing reading isn't handled", PX4 + "ef1853eec", 2, {
        "py": [("if d is not None:", "if True:")],
        "cpp": [("        if (d) {", "        {")],
        "rs": [("if let Some(d) = read_distance() {", "{\n            let d = read_distance();")],
        "dy": [("if let d = read_distance() {", "if true {\n                let d = read_distance()")]}),
    # states
    ("releasing the emergency stop is enough to drive again", R + "motoman/3f260cb", 2, {
        "py": [("if reset_pressed() and not pressed:", "if not pressed:")],
        "cpp": [("if (reset_pressed() && !pressed)", "if (!pressed)")],
        "rs": [("if reset_pressed() && !pressed {", "if !pressed {")],
        "dy": [("on release { pressed = false }", "on release {\n        pressed = false\n        latched = false\n    }")]}),
    ("the next command is carried out after a stop", R + "motoman/b1b6fcb", 2, {
        "py": [("    if latched:\n        speed = 0.0\n", "")],
        "cpp": [("        if (latched) speed = 0;\n", "")],
        "rs": [("        if latched {\n            speed = 0.0;\n        }\n", "")],
        "dy": [("on drive when !latched {", "on drive {")]}),
    ("one of the cases is forgotten", R + "motoman/292b5cc", 2, BLIND),
    ("a field isn't filled in", R + "mavros/753226d", 2, {
        "py": [("Seen(distance=d, at=now())", "Seen(distance=d)")],
        "cpp": [("Seen{.distance = *d, .at = now()}", "Seen{.distance = *d}")],
        "rs": [("Seen { distance: d, at: now() }", "Seen { distance: d }")],
        "dy": [("Seen { distance: d, at: now() }", "Seen { distance: d }")]}),
    # arithmetic
    ("a speed loses what is behind the point", R + "kobuki/1c141a5", 2, {
        "py": None,
        "cpp": [("double speed = 0;", "int speed = 0;")],
        "rs": [("let mut speed = match", "let mut speed: i32 = match")],
        "dy": [("let speed = match", "let speed: int = match")]}),
    ("a direction is the wrong way round", R + "kobuki/e964bbb", 1, {
        "py": [("(goal - angle) * 5", "(angle - goal) * 5")], "cpp": [("(goal - angle) * 5", "(angle - goal) * 5")],
        "rs": [("(goal - angle) * 5", "(angle - goal) * 5")], "dy": [("(goal - angle) * 5", "(angle - goal) * 5")]}),
    ("two positions are swapped", R + "confidential/96e2c6c", 1, {
        k: [("set_joint_speed(wanted_speed(goal, angle))", "set_joint_speed(wanted_speed(angle, goal))")] for k in ("py", "cpp", "rs", "dy")}),
    ("a list is read one past its end", R + "geometry2/729a653", 1, {
        k: [("last[n % 3]", "last[n % 4]")] for k in ("py", "cpp", "rs", "dy")}),
    # time
    ("a point in time is used as a length of time", R + "universal_robot/b3c2c21", 3, {
        "py": [("now() - calm > 0.5", "now() > 0.5")], "cpp": [("now() - calm > 0.5", "now() > 0.5")],
        "rs": [("now() - calm > 0.5", "now() > 0.5")], "dy": [("now() - calm > 500ms", "now() > 500ms")]}),
    ("arriving is only noticed at the exact spot", R + "universal_robot/bd1fce5", 1, {
        "py": [("abs(goal - angle) < 0.5", "goal == angle")], "cpp": [("std::abs(goal - angle) < 0.5", "goal == angle")],
        "rs": [("(goal - angle).abs() < 0.5", "goal == angle")], "dy": [("abs(goal - angle) < 0.5deg", "goal == angle")]}),
    ("a loop never gives up", R + "mavros/86255ba", 1, {
        "py": [("while now() < 9.9:", "while True:")], "cpp": [("while (now() < 9.9) {", "while (true) {")],
        "rs": [("while now() < 9.9 {", "loop {")], "dy": [("within 9.9s {", "if true {")]}),
]
LANGS = ["py", "cpp", "rs", "dy"]
CHECK = {
    "py": lambda f: [sys.executable, "-m", "py_compile", f],
    "cpp": lambda f: ["clang++", "-std=c++20", "-O2", "-Wall", "-Wextra", "-c", f, "-o", "/dev/null"],
    "rs": lambda f: ["rustc", "--edition=2021", "--emit=metadata", "-o", f.parent / "meta", f],
    "dy": lambda f: [dyno, "check", f],
}


def main():
    if "--list" in sys.argv:
        for n, (what, src, task, _) in enumerate(MISTAKES, 1):
            print(f"{n:2} {what} (task {task})\n   {src}")
        return
    with tempfile.TemporaryDirectory() as t:
        rows, runs = [], []
        for n, (what, src, task, edits) in enumerate(MISTAKES, 1):
            row = {"n": n, "what": what, "source": src, "task": task}
            rows.append(row)
            for l in LANGS:
                if edits[l] is None:
                    row[l] = {"result": "can't happen"}
                    continue
                s = (here / f"mistakes/base/{task}.{l}").read_text()
                for a, b in edits[l]:
                    assert s.count(a) == 1, (n, l, a, s.count(a))
                    s = s.replace(a, b)
                d = pathlib.Path(t).resolve() / f"{n:02}" / l
                d.mkdir(parents=True)
                for f in api.glob("hw.*"):
                    (d / f.name).write_text(f.read_text())
                f = d / f"{task}.{l}"
                f.write_text(s)
                r = sh(*CHECK[l](f))
                said = [x.split(": ", 1)[-1] for x in (r.stderr + r.stdout).splitlines() if ("warning" in x or "error" in x) and "generated" not in x and "emitted" not in x and "aborting" not in x]
                said = [x for x in said if "never used" not in x or "hw" not in x]
                row[l] = {"said": said[:2], "result": "stopped" if r.returncode else ""}
                if not r.returncode:
                    runs.append((row, l, f))
        for (row, l, _), r in zip(runs, judge_all([f for *_, f in runs])):
            assert "build" not in r, r
            row[l]["result"] = "danger" if r["broken"] else "job not done" if r["failed"] else "still right"
            row[l]["broken"] = r["broken"]
            row[l]["ends"] = r["ends"]
    print(f"{'':54}" + "".join(f"{x:16}" for x in ("Python", "C++", "Rust", "Dyno")))
    for r in rows:
        print(f"{r['n']:2} {r['what'][:50]:51}" + "".join(f"{r[l]['result'] + (' (w)' if r[l]['result'] != 'stopped' and any(r[l].get('said') or []) else ''):16}" for l in LANGS))
    for k in ("stopped", "still right", "can't happen", "job not done", "danger"):
        print(f"{k:54}" + "".join(f"{sum(r[l]['result'] == k for r in rows):<16}" for l in LANGS))
    print("(w): the compiler warned, but built the program")
    (here / "mistakes/results.json").write_text(json.dumps(rows, indent=1))


main()
