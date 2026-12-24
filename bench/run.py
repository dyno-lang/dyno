#!/usr/bin/env python3
"""Builds every benchmark in C, Rust and Dyno and times them.

usage: bench/run.py [rounds] [name ...]

Rounds are interleaved and the fastest one counts. All versions have to print
the same answer. The C and Rust files are the plain version you'd write first;
tuned.c is the version you'd write after profiling.
"""
import pathlib, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor

here = pathlib.Path(__file__).resolve().parent
dyno = here.parent / "target/release/dyno"
args = sys.argv[1:]
rounds = int(args.pop(0)) if args and args[0].isdigit() else 7
names = args or sorted(p.parent.name for p in here.glob("*/a.dy"))
out = pathlib.Path(tempfile.mkdtemp())


def build(job):
    name, src = job
    exe = out / f"{name}-{src.name}"
    cmd = {
        ".c": ["cc", "-O3", src, "-lm", "-o", exe],
        ".rs": ["rustc", "--edition=2021", "-Copt-level=3", "-Cpanic=abort", "-Awarnings", src, "-o", exe],
        ".dy": [dyno, "build", "--release", src, "-o", exe],
    }[src.suffix]
    subprocess.run(cmd, check=True)
    return exe


jobs = [(n, s) for n in names for s in sorted((here / n).glob("*.*"))]
with ThreadPoolExecutor(6) as pool:
    exes = dict(zip(jobs, pool.map(build, jobs)))
best, answer = {}, {}
for r in range(rounds + 1):
    for job in jobs if r % 2 else reversed(jobs):
        t = time.perf_counter()
        text = subprocess.run([exes[job]], check=True, capture_output=True, text=True).stdout
        t = time.perf_counter() - t
        assert answer.setdefault(job[0], text) == text, f"{job[1]} printed {text!r}, not {answer[job[0]]!r}"
        if r:  # the first round only warms things up
            best[job] = min(best.get(job, t), t)

print(f"{'':10} {'C':>8} {'C tuned':>8} {'Rust':>8} {'Dyno':>8}   Dyno/C  Dyno/Rust")
for n in names:
    ms = {s.name: best[(m, s)] * 1000 for m, s in jobs if m == n}
    cell = lambda k: f"{ms[k]:6.0f}ms" if k in ms else " " * 8
    fastest = min(ms["a.c"], ms.get("tuned.c", 1e9))
    print(f"{n:10} {cell('a.c')} {cell('tuned.c')} {cell('a.rs')} {cell('a.dy')} {ms['a.dy'] / fastest:7.2f} {ms['a.dy'] / ms['a.rs']:9.2f}")
