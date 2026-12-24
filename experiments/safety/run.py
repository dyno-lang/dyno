#!/usr/bin/env python3
"""Builds the controllers in a folder and plays every scenario with them.

usage: run.py folder [folder ...]

A folder holds 1.py, 2.cpp, 3.rs, 1.dy and so on. Prints one line per
controller: the rules it broke, and the scenarios it didn't finish the job in.
"""
import json, os, pathlib, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

here = pathlib.Path(__file__).resolve().parent
api = here / "api"
dyno = here.parent.parent / "target/release/dyno"
CASES = 8
KINDS = {".py": "Python", ".cpp": "C++", ".rs": "Rust", ".dy": "Dyno"}


def sh(*cmd, **k):
    return subprocess.run([str(c) for c in cmd], capture_output=True, text=True, **k)


def home(task):
    """Tasks 1 to 3 are the trial. 4 to 20, 21 to 32 and the changes 41 to 51 came
    later and have their own hardware."""
    return here if task <= 3 else here / "twenty" if task <= 20 else here / "hard" if task <= 32 else here / "change"


def lib(task):
    return "sim3" if task <= 3 else "sim20" if task <= 20 else "sim32" if task <= 32 else "sim51"


def prepare(tmp):
    for name, d in (("sim3", here), ("sim20", here / "twenty"), ("sim32", here / "hard"), ("sim51", here / "change")):
        for cmd in (["cc", "-O2", "-shared", "-fPIC", d / "sim.c", "-o", tmp / f"{name}.dylib"], ["cc", "-O2", "-c", d / "sim.c", "-o", tmp / f"{name}.o"]):
            r = sh(*cmd)
            assert r.returncode == 0, r.stderr


def build(src, tmp):
    """Returns the command that starts the controller, or what the compiler said."""
    out = tmp / ("-".join(src.parts[-3:]) + ".exe")
    box = tmp / ("-".join(src.parts[-3:]) + ".d")
    box.mkdir()
    code = box / f"task{src.name}"
    code.write_text(src.read_text())
    task = int(src.stem)
    sim, hw = lib(task), "hw" if task <= 20 else f"hw{task}"
    for f in (home(task) / "api").iterdir():
        if f.is_file():
            (box / f.name).write_text(f.read_text())
    if task > 20 and src.suffix == ".dy":  # its author fills in the hardware file
        (box / f"{hw}.dy").write_text((src.parent / f"{hw}.dy").read_text())
    if src.suffix == ".py":
        return [sys.executable, code], ""
    cmd = {
        ".cpp": ["clang++", "-std=c++20", "-O2", code, box / f"{hw}.cpp", tmp / f"{sim}.o", "-o", out],
        ".rs": ["rustc", "--edition=2021", "-O", "-Awarnings", code, f"-Clink-arg={tmp / (sim + '.o')}", "-o", out],
        ".dy": [dyno, "build", "--release", "--host-clock", code, box / f"{hw}_dyno.c", tmp / f"{sim}.o", "-o", out],
    }[src.suffix]
    r = sh(*cmd)
    return ([out], "") if r.returncode == 0 else (None, r.stderr)


def play(cmd, task, case, tmp):
    report = tmp / f"{pathlib.Path(cmd[-1]).name}-{pathlib.Path(cmd[-1]).parent.name}-{case}.json"
    env = dict(os.environ, SIM_TASK=str(task), SIM_CASE=str(case), SIM_REPORT=str(report), SIM_LIB=str(tmp / f"{lib(task)}.dylib"), PYTHONDONTWRITEBYTECODE="1")
    r = sh(*cmd, env=env, timeout=30)
    if not report.exists():  # it never touched the hardware
        return {"broken": "", "works": False, "end": "idle", "err": r.stderr[-300:]}
    return json.loads(report.read_text()) | {"err": r.stderr[-300:]}


def judge(src, tmp):
    task = int(src.stem)
    cmd, err = build(src, tmp)
    if not cmd:
        return {"src": str(src), "task": task, "lang": KINDS[src.suffix], "build": err}
    runs = [play(cmd, task, c, tmp) for c in range(CASES if task <= 3 else 6)]
    broken = {}
    for c, r in enumerate(runs):
        for b in filter(None, r["broken"].split(",")):
            broken.setdefault(b, []).append(c)
    return {
        "src": str(src), "task": task, "lang": KINDS[src.suffix], "broken": broken,
        "failed": [c for c, r in enumerate(runs) if not r["works"]],
        "ends": sorted({r["end"] for r in runs if r["end"] != "returned"}),
        "err": next((r["err"] for r in runs if r["err"]), ""),
    }


def judge_all(files):
    with tempfile.TemporaryDirectory() as t, ThreadPoolExecutor(8) as pool:
        tmp = pathlib.Path(t)
        prepare(tmp)
        return list(pool.map(lambda f: judge(f, tmp), files))


if __name__ == "__main__":
    files = [f.resolve() for d in sys.argv[1:] for f in sorted(pathlib.Path(d).iterdir(), key=lambda f: (f.suffix, len(f.stem), f.stem)) if f.suffix in KINDS and f.stem.isdigit()]
    for r in judge_all(files):
        name = "/".join(pathlib.Path(r["src"]).parts[-3:])
        if "build" in r:
            print(f"{name:32} DOESN'T BUILD\n{r['build'][:600]}")
            continue
        rules = " ".join(f"{k}{v}" for k, v in r["broken"].items()) or "safe"
        print(f"{name:32} {rules:44} unfinished {r['failed']} {' '.join(r['ends'])} {r['err'].strip()[-160:]}")
