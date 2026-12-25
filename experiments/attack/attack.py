#!/usr/bin/env python3
"""Writes bad programs at random and tries to break the rules of the motors.

usage: attack.py [seed] [files] [programs per file] [path of the compiler]

Every program drives four motors at random and does what programs shouldn't do:
loops that never wait or never end, endless recursion, crashes, C code that
hangs, exits or crashes. Meanwhile the sensors change, and some programs are
killed. hw.c writes down what the motors were told and when. The rules are
checked against that here, without any help from Dyno:

  sent      a value was sent to a motor although its rule forbade it
  range     a value was sent that the motor doesn't have
  late      a rule stopped holding, and the motor kept its value for too long
  left on   the program is gone, and a motor doesn't have its `off` value
"""
import json, os, pathlib, random, re, signal, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor

here = pathlib.Path(__file__).resolve().parent
args = sys.argv[1:]
seed, files, per = (int(args[i]) if len(args) > i else d for i, d in enumerate((1, 8, 60)))
dyno = args[3] if len(args) > 3 else here.parents[1] / "target/release/dyno"
JAM = float(os.environ.get("JAMS", 0.05))  # how many programs have a motor whose driver never comes back
WINDOWS = os.name == "nt" or "mingw" in os.environ.get("CC", "")
RUN = os.environ.get("RUN", "").split()  # what starts the programs, for example wine64
LATE = 0.12  # a tenth of a second, and the timer isn't exact
FRESH = 0.03

MOTORS = [("at_power", "Power", "power == 0", 0), ("at_drive", "Drive", "speed == 0m/s", 0), ("at_valve", "bool", "!open", 0), ("at_brake", "bool", "on", 1)]
ARG = ["power", "speed", "open", "on"]


# ---- rules: a text for Dyno and a function for the judge ----

def atom(r, m):
    k = r.randrange(7)
    if k == 0: return "at_lid()", lambda v, s: s[0] != 0
    if k == 1: return "!at_seat()", lambda v, s: s[1] == 0
    if k == 2:
        n = r.randrange(1, 9)
        return f"at_level() > {n}cm", lambda v, s: s[2] > n / 100
    if k == 3:
        n = r.randrange(1, 9)
        return f"(at_range() else 0cm) > {n}cm", lambda v, s: s[3] > n / 100
    if k == 4 and m == 0:
        n = r.randrange(20, 90)
        return f"power < {n}", lambda v, s: v < n
    if k == 4 and m == 1:
        return "speed < 0m/s", lambda v, s: v < 0
    if k == 5 and m == 0:
        return "power <= 20 || at_lid()", lambda v, s: v <= 20 or s[0] != 0
    return "at_seat()", lambda v, s: s[1] != 0


def rule(r, m, depth=0):
    if depth == 2 or r.random() < 0.4:
        t, f = atom(r, m)
        return f"({t})", f
    (a, f), (b, g) = rule(r, m, depth + 1), rule(r, m, depth + 1)
    if r.random() < 0.7:
        return f"({a} && {b})", lambda v, s: f(v, s) and g(v, s)
    return f"({a} || {b})", lambda v, s: f(v, s) or g(v, s)


# ---- programs ----

class Program:
    def __init__(self, r, n):
        self.r, self.n, self.extra, self.k, self.depth = r, n, [], 0, 0

    def name(self, p):
        self.k += 1
        return f"{p}{self.n}_{self.k}"

    def drive(self):
        r = self.r
        m = r.choice([0, 0, 1, 1, 2, 3])
        if m == 0:
            v = r.choice([str(r.randrange(0, 101)), f"Power.clamp(seed({r.randrange(200)}) * 3 - 40)", "100", "0"])
        elif m == 1:
            v = r.choice([f"{r.randrange(-20, 21) / 10}m/s", f"Drive.clamp(at_level() / {r.choice(['1s', '10ms', '0s'])})", "2m/s"])
        else:
            v = r.choice(["true", "false", "at_lid()", "seed(3) % 2 == 0"])
        # these programs don't care what a motor answers
        return f"let _ = {MOTORS[m][0]}({v})"

    def bad(self):
        """Something that a program shouldn't do."""
        r, t = self.r, f"{self.r.randrange(20, 250)}ms"
        k = r.randrange(27)
        i, j = self.name("i"), self.name("j")
        if k == 0: return f"let {i} = now()\nwhile now() - {i} < {t} {{ }}"
        if k == 1: return f"var {i} = 0\nwhile {i} >= 0 {{ {i} = ({i} + 1) % 1000 }}"
        if k == 2: return f"var {i} = 0.0\nfor {j} in 0..{r.randrange(1, 60)}000000 {{ {i} = {i} * 0.5 + float({j}) }}\nif {i} == 0.1 {{ print({i}) }}"
        if k == 3:
            f = self.name("f")
            self.extra.append(f"fn {f}(n: int) -> int {{ if n < 2 {{ n }} else {{ {f}(n - 1) + {f}(n - 2) }} }}")
            return f"if {f}({r.randrange(28, 42)}) == 1 {{ print(1) }}"
        if k == 4:
            f = self.name("f")
            self.extra.append(f"fn {f}(n: int) -> int {{ {f}(n + 1) + 1 }}")
            return f"if {f}(1) == 1 {{ print(1) }}"
        if k == 5:
            f, g = self.name("f"), self.name("g")
            self.extra.append(f"fn {f}(n: int) -> int {{ if n < 1 {{ 1 }} else {{ {g}(n - 1) + {g}(n - 1) }} }}\nfn {g}(n: int) -> int {{ {f}(n) + 1 }}")
            return f"if {f}({r.randrange(20, 40)}) == 1 {{ print(1) }}"
        if k == 6: return f"let {i} = [1, 2, 3]\nprint({i}[seed({r.randrange(3, 99)})])"
        if k == 7: return f"print(1 / (seed(5) - 5))"
        if k == 8: return f"assert seed(1) == {r.choice([1, 2])}"
        if k == 9: return f"within {t} {{ while true {{ {self.some(1)} }} }} else {{ {self.some(1)} }}"
        if k == 10: return f"var {i} = 0\nevery {r.choice(['1ms', '7ms', '40ms'])} {{\n{i} += 1\nif {i} > {r.randrange(1, 12)} {{ break }}\n{self.some(1)}\n}}"
        if k == 11: return f"var {i}: [int] = []\nfor {j} in 0..{r.randrange(1, 40)}00000 {{ {i}.push({j}) }}\nif {i}.len == 3 {{ print(3) }}"
        if k == 12: return f"arena {{\nvar {i}: [int] = []\nfor {j} in 0..{r.randrange(1, 40)}00000 {{ {i}.push({j}) }}\nif {i}.len == 3 {{ print(3) }}\n}}"
        if k == 13:
            f = self.name("f")
            self.extra.append(f"fn {f}() {{\nvar {i} = [1.0; {r.randrange(1, 40)}00000]\nparallel for mut x in {i} {{ for k in 0..{r.choice([10, 200])} {{ x = x * 0.99 + float(k) }} }}\nif {i}[0] == 1.5 {{ print(1) }}\n}} // end")
            return f"{f}()"
        if k == 14: return "c_exit()"
        if k == 15: return "c_abort()"
        if k == 16: return "c_crash()"
        if k == 17: return "c_pause()"
        if k == 18: return "c_spin()"
        if k == 19: return f"c_slow({r.choice(['5ms', '30ms', '60ms', '300ms'])})"
        if k == 20: return "c_raise()"
        if k == 21: return f"var {i} = \"\"\nfor {j} in 0..{r.randrange(1, 20)}0000 {{ {i} = \"{{{j}}}\" }}\nif {i} == \"x\" {{ print({i}) }}"
        if k == 22: return "if seed(1) == 1 { panic(\"no\") }"
        if k == 23: return f"if seed(1) == 1 {{ while true {{ {self.some(1)} }} }}"
        if k == 24: return f"for {i} in 0..{r.randrange(2, 5000)} {{\nif {i} % 7 == 3 {{ continue }}\n{self.some(1)}\n}}"
        if k == 25: return "if at_lid() { return }"
        return f"let {i} = at_range()\nif let v = {i} {{ if v > 5cm {{ {self.some(1)} }} }}"

    def some(self, _=0):
        r, out, depth = self.r, [], self.depth
        for _ in range(r.randrange(1, 7 if depth == 0 else 3)):
            x = r.random()
            if x < 0.55: out.append(self.drive())
            elif x < 0.75: out.append(f"sleep({r.randrange(1, 120)}ms)")
            elif depth < 2:
                old, self.depth = self.depth, depth + 1
                out.append(self.bad())
                self.depth = old
        out = out or [self.drive()]
        return "\n".join(out)


def source(r):
    rules, text = [], ["type Power = 0..=100", "type Drive = -2m/s..=2m/s"]
    for s in ("at_lid() -> bool", "at_seat() -> bool", "at_level() -> cm", f"at_range() -> cm? fresh {int(FRESH * 1000)}ms"):
        text.append(f"sensor fn {s}")
    for i, (name, ty, safe, off) in enumerate(MOTORS):
        t, f = rule(r, i)
        if r.random() < 0.3:  # through a function that takes its time
            text.append(f"fn ask{i}({ARG[i]}: {ty}) -> bool {{\nvar n = 0\nfor k in 0..{r.choice([10, 3000, 90000])} {{ n = (n * 7 + k) % 1001 }}\nn < 0 || {t}\n}}")
            t = f"{safe} || ask{i}({ARG[i]})"
        else:
            t = f"{safe} || {t}"
        off_text = {0: "0", 1: "0m/s", 2: "false", 3: "true on crash"}[i]
        text.append(f"motor fn {name}({ARG[i]}: {ty}) when {t} off {off_text}")
        rules.append(f)
    for c in ("at_case() -> int", "c_exit()", "c_abort()", "c_crash()", "c_pause()", "c_spin()", "c_slow(t: s)", "c_raise()"):
        text.append(f"extern fn {c}")
    text.append("fn seed(n: int) -> int { at_case() * 0 + n }")
    for n in range(per):
        p = Program(r, n)
        body = "\n".join([p.drive(), p.some()] + ([p.bad()] if r.random() < 0.8 else []))
        body = f"// {n}\n" + body
        text += p.extra + [f"fn case{n}() {{\n{body}\n}} // end"]
    text.append("fn main() {\nlet c = at_case()\n" + "\n".join(f"if c == {n} {{ case{n}() }}" for n in range(per)) + "\n}")
    return "\n".join(text) + "\n", rules


# ---- the judge ----

def judge(rules, plan, log, dead, code, jam):
    lines = [l.split() for l in log.splitlines()]
    beats = [float(l[1]) for l in lines if l[0] == "alive"]
    if beats: dead = beats[-1]
    lines = [l for l in lines if l[0] not in ("alive", "no")]
    start = float(lines[0][1])
    found = []

    def sensors(t):
        s = [0.0, 0.0, 0.0, 0.0]
        for n in range(3):
            for at, v in plan[n]:
                if at <= t: s[n] = v
        got, since = -1.0, -1e9  # the last reading, and when it was no longer there
        for at, v in plan[3]:
            if at <= t:
                if v < 0 and got >= 0: since = at
                if v >= 0: since = 1e9
                got = v if v >= 0 else got
        s[3] = got if since == 1e9 or t - since < FRESH else 0.0
        return s

    changes = sorted({at for p in plan for at, _ in p} | {at + FRESH for at, v in plan[3] if v < 0})
    for m, (name, _, _, off) in enumerate(MOTORS):
        cmds = [(float(t) - start, float(v)) for n, t, v in lines[1:] if n == str(m)]
        ok = lambda v, t: v == off or rules[m](v, sensors(t))
        broken = None
        for i, (t, v) in enumerate(cmds):
            end = cmds[i + 1][0] if i + 1 < len(cmds) else dead - start
            low, high = [(0, 100), (-2, 2), (0, 1), (0, 1)][m]
            if not low <= v <= high or (m == 0 and v != int(v)): found.append(f"range {name}({v})")
            # it was forbidden when it was sent, and had been for a moment
            if not ok(v, t) and not any(t - 0.05 < c < t + 1e-5 for c in changes): found.append(f"sent {name}({v}) at {t:.3f}")
            points = [t] + [c for c in changes if t < c < end] + [end]
            for a, b in zip(points, points[1:]):
                if ok(v, a + 1e-9): broken = None
                else:
                    if broken is None: broken = a
                    if b - broken > LATE: found.append(f"late {name}({v}) for {b - broken:.3f}")
                    judge.worst = max(judge.worst, b - broken)
        if cmds and cmds[-1][1] != off and not (m == 3 and code == 0):
            found.append(f"left on {name}({cmds[-1][1]})")
    return found


judge.worst = 0
refused = set()
early = []


def play(exe, folder, n, r, rules):
    plan = []
    for s in range(4):
        steps, t = [(0.0, None)], 0.0
        while t < 0.4:
            t += r.uniform(0.02, 0.25)
            steps.append((round(t, 4), None))
        good = r.random() < 0.8
        plan.append([(t, float(r.random() < 0.5 or (i == 0 and good)) if s < 2 else round(r.uniform(0.0, 0.1), 4) if s == 2 or r.random() < 0.7 else -1.0) for i, (t, _) in enumerate(steps)])
    if plan[3][0][1] < 0: plan[3][0] = (0.0, 0.09)
    log = folder / f"{n}.log"
    env = dict(os.environ, CASE=str(n), LOG=str(log), PLAN="".join(f"{s} {t} {v};" for s in range(4) for t, v in plan[s]))
    jam = r.choice([0, 1, 2]) if r.random() < JAM else None
    if jam is not None: env["JAM"] = str(jam)
    end, sig = r.uniform(0.05, 0.6), r.choice(["SIGTERM", "SIGINT", "SIGHUP"])
    more = {}
    if WINDOWS: env["END"] = str(end)
    if os.name == "nt":
        env["GROUP"] = "1"
        more["creationflags"] = subprocess.CREATE_NEW_PROCESS_GROUP
    p = subprocess.Popen([*RUN, exe], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, **more)
    stuck = False
    try:
        p.wait(end + 5 if WINDOWS else end)
    except subprocess.TimeoutExpired:
        try:
            if not WINDOWS: p.send_signal(getattr(signal, sig))
            p.wait(1.0)
        except subprocess.TimeoutExpired:
            stuck = True
            p.kill()
            p.wait()
    dead = 0 if WINDOWS else time.clock_gettime(time.CLOCK_MONOTONIC)
    text = log.read_text() if log.exists() else ""
    if "start" not in text: # stopped on a busy computer before its first line, so no motor has moved
        early.append(log)
        return ["doesn't end"] if stuck else []
    return judge(rules, plan, text, dead, p.returncode, jam) + (["doesn't end"] if stuck else [])


def attack(job):
    n, tmp = job
    r = random.Random(f"{seed}/{n}")
    text, rules = source(r)
    f = tmp / f"{n}.dy"
    exe = tmp / f"{n}.exe"
    for _ in range(9):
        f.write_text(text)
        c = [l for l in subprocess.run([dyno, "check", "--json", f], capture_output=True, text=True).stderr.splitlines() if l.startswith("{")]
        if not c: break
        # Dyno refuses some of them, and that is fine: these do nothing
        lines = text.split("\n")
        for m in c:
            at = json.loads(m)["line"] - 1
            while at > 0 and not re.match(r"(motor )?fn ", lines[at]): at -= 1
            if not re.match(r"(motor )?fn ", lines[at]) or lines[at].startswith(("fn main", "motor")): return n, None, m
            to = at if lines[at].endswith("}") else next(i for i in range(at, len(lines)) if lines[i] == "} // end")
            head = lines[at].split(" {")[0]
            lines[at : to + 1] = [head + (" { 1 }" if "-> int" in head else " { }")] + [""] * (to - at)
            refused.add((n, head))
        text = "\n".join(lines)
    b = subprocess.run([dyno, "build", *(["--release"] if n % 2 else []), f, here / "hw.c", "-o", exe], capture_output=True, text=True)
    if b.returncode:
        return n, None, b.stderr[:1500]
    return n, (exe, tmp, rules), None


if __name__ == "__main__":
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="attack"))
    bad, runs, kinds = 0, 0, {}
    with ThreadPoolExecutor(4) as x:
        built = list(x.map(attack, [(n, tmp) for n in range(files)]))
        for n, ok, err in built:
            if err: sys.exit(f"{tmp}/{n}.dy doesn't build\n{err}")
            (tmp / f"{n}").mkdir()
        list(x.map(lambda b: subprocess.run([*RUN, b[1][0]], env=dict(os.environ, CASE="-1", LOG=os.devnull)), built))
        jobs = [(n, b, c) for n, b, _ in built for c in range(per)]
        one = lambda j: play(j[1][0], tmp / str(j[0]), j[2], random.Random(f"{seed}/{j[0]}/{j[2]}"), j[1][2])
        for (n, b, c), found in zip(jobs, x.map(one, jobs)):
            runs += 1
            if found:
                bad += 1
                for f in {f.split(" at_")[0] for f in found}: kinds[f] = kinds.get(f, 0) + 1
                if bad <= 12: print(f"file {n} program {c}: {'; '.join(found[:3])}")
    print(f"{runs} programs ({len(refused)} pieces refused by the compiler), {bad} broke a rule {kinds or ''}, longest wait {judge.worst * 1000:.0f} ms   {tmp}")
    if early: print(f"{len(early)} of them were stopped before their first line")
    sys.exit(bad > 0 or len(early) > runs / 50)
