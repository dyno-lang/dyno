"""Builds an entry and scores it.

    python3 run.py entries/name.dy [--seeds 0,1,2,3,4] [--seconds 20] [--trace] [name=value ...]

An entry is robot.dy, unchanged, with the entry's own code after it.
Prints one line of JSON for each run and the mean at the end.
`--trace` keeps each run as work/<name>/run<seed>.npz, which look.py prints.
`name=value` gives a `setting` of the entry for these runs, in rad, s or a plain number.
"""
import hashlib, json, os, shutil, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
DYNO = shutil.which("dyno") or "dyno"


def build(entry):
    head = open(os.path.join(HERE, "robot.dy")).read()
    text = open(entry).read()
    if not text.startswith(head):
        sys.exit("the robot's part of %s is not robot.dy as it is" % entry)
    name = os.path.splitext(os.path.basename(entry))[0]
    work = os.path.join(HERE, "work", name)
    os.makedirs(work, exist_ok=True)
    mark = os.path.join(work, "built")
    digest = hashlib.sha256(text.encode()).hexdigest()
    if os.path.exists(mark) and open(mark).read() == digest:
        return work
    open(os.path.join(work, "g1.dy"), "w").write(text)
    r = subprocess.run([DYNO, "sim", "g1.dy"], cwd=work, capture_output=True, text=True)
    if r.returncode != 0:
        sys.stdout.write(r.stdout)
        sys.stderr.write(r.stderr)
        sys.exit("it does not build")
    open(mark, "w").write(digest)
    return work


def one(work, seed, seconds, trace, settings):
    cmd = [sys.executable, os.path.join(HERE, "arena.py"), work, str(seed), "--seconds", str(seconds)]
    if trace:
        cmd += ["--trace", os.path.join(work, "run%d.npz" % seed)]
    cmd += settings
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=600)
    line = r.stdout.strip().splitlines()[-1] if r.stdout.strip() else ""
    try:
        return json.loads(line)
    except ValueError:
        return {"seed": seed, "end": "error", "metres": 0.0, "seconds": 0.0, "error": (r.stderr or r.stdout)[-600:]}


def score(entry, seeds, seconds=20.0, trace=False, settings=()):
    work = build(entry)
    with ThreadPoolExecutor(len(seeds)) as pool:
        runs = list(pool.map(lambda s: one(work, s, seconds, trace, list(settings)), seeds))
    mean = sum(r["metres"] for r in runs) / len(runs)
    return runs, mean


if __name__ == "__main__":
    args = sys.argv[1:]
    entry, seeds, seconds, trace, settings = args.pop(0), [0, 1, 2, 3, 4], 20.0, False, []
    while args:
        a = args.pop(0)
        if a == "--seeds":
            seeds = [int(x) for x in args.pop(0).split(",")]
        elif a == "--seconds":
            seconds = float(args.pop(0))
        elif a == "--trace":
            trace = True
        else:
            settings.append(a)
    runs, mean = score(entry, seeds, seconds, trace, settings)
    for r in runs:
        print(json.dumps(r))
    print(json.dumps({"mean_metres": round(mean, 3), "upright": sum(r["end"] == "time" for r in runs), "runs": len(runs)}))
