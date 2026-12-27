#!/usr/bin/env python3
"""How well does `every ... steady` keep its time on this computer?

Builds loop.dy with hw.c, and plain.c, the same loop by hand, and runs both
for the same number of rounds at each period, one after the other. Each
writes down when every round began. A round is late by the time between
when it was due, counted from the first round, and when it began.

    experiments/timing/run.py [rounds] [dyno]
"""
import os
import subprocess
import sys
import tempfile

here = os.path.dirname(os.path.abspath(__file__))
rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 4000
dyno = sys.argv[2] if len(sys.argv) > 2 else os.path.join(here, "..", "..", "target", "release", "dyno")


def times(command):
    out = subprocess.run(command, capture_output=True, text=True, check=True).stdout
    return [float(line) for line in out.split()]


def late(at, period):
    """How late each round began, in microseconds, and how many were missed."""
    late = sorted((t - k * period) * 1e6 for k, t in enumerate(at))
    steps = [b - a for a, b in zip(at, at[1:])]
    pick = lambda q: late[min(len(late) - 1, int(q * len(late)))]
    return pick(0.5), pick(0.99), pick(0.999), late[-1], sum(1 for s in steps if s > 1.5 * period)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        loop, plain = os.path.join(tmp, "loop"), os.path.join(tmp, "plain")
        subprocess.run([dyno, "build", os.path.join(here, "loop.dy"), os.path.join(here, "hw.c"), "--release", "-o", loop], check=True)
        subprocess.run([os.environ.get("CC", "cc"), "-O2", "-o", plain, os.path.join(here, "plain.c")], check=True)
        print(f"{rounds} rounds each. How late a round began, in microseconds:\n")
        print(f"{'period':>8}  {'loop':<8}{'half':>8}{'99%':>8}{'99.9%':>8}{'worst':>8}  steps of more than a period and a half")
        for ms in (5, 1):
            period = ms / 1000
            for name, command in (("Dyno", [loop, f"period={ms}ms", f"rounds={rounds}"]), ("C", [plain, str(period), str(rounds)])):
                at = times(command)
                if len(at) != rounds:
                    sys.exit(f"{name} did {len(at)} rounds of {rounds}")
                half, p99, p999, worst, missed = late(at, period)
                print(f"{ms:>6}ms  {name:<8}{half:>8.0f}{p99:>8.0f}{p999:>8.0f}{worst:>8.0f}  {missed}")


main()
