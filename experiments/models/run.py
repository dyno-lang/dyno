#!/usr/bin/env python3
"""Scores programs that a model wrote for the tasks in this folder.

    experiments/models/run.py folder [dyno]

`folder` has one program for each task, named after it: 1-stopping.dy,
2-battery.dy and so on. Each is checked by itself, and then run with the
tests of its task behind it. `run.py reference` scores the programs that
were written with the tasks.
"""
import os
import re
import subprocess
import sys
import tempfile

here = os.path.dirname(os.path.abspath(__file__))
dyno = sys.argv[2] if len(sys.argv) > 2 else os.path.join(here, "..", "..", "target", "release", "dyno")


def ran(args):
    try:
        r = subprocess.run([dyno] + args, capture_output=True, text=True, timeout=120)
        return r.returncode, r.stdout + r.stderr
    except subprocess.TimeoutExpired:
        return None, "not over after two minutes"


def score(program, tests):
    """Does it build, and how many of the tests of its task does it pass?"""
    wanted = len(re.findall(r'^test "', open(tests).read(), re.M))
    if not os.path.exists(program):
        return "no program", 0, wanted
    builds = ran(["check", program])[0] == 0
    with tempfile.TemporaryDirectory() as tmp:
        both = os.path.join(tmp, "both.dy")
        with open(both, "w") as f:
            f.write(open(program).read().rstrip("\n") + "\n\n" + open(tests).read())
        code, said = ran(["test", both])
    found = re.search(r"^(\d+) passed, (\d+) failed$", said, re.M)
    # the program's own tests count for nothing: only the ones of the task
    names = re.findall(r'^test "(.*)" \{', open(tests).read(), re.M)
    passed = sum(1 for n in names if re.search(r"^ok\s+" + re.escape(n) + "$", said, re.M)) if found else 0
    return ("yes" if builds else "no"), passed, wanted


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    tasks = sorted(os.listdir(os.path.join(here, "tasks")))
    whole = 0
    print(f"{'task':<14}{'builds':<12}tests")
    for t in tasks:
        at = os.path.join(here, "tasks", t)
        program = os.path.join(at, "reference.dy") if sys.argv[1] == "reference" else os.path.join(sys.argv[1], t + ".dy")
        builds, passed, wanted = score(program, os.path.join(at, "tests.dy"))
        whole += passed == wanted
        print(f"{t:<14}{builds:<12}{passed} of {wanted}")
    print(f"\n{whole} of {len(tasks)} programs pass every test of their task")


main()
