#!/usr/bin/env python3
"""Changes the test programs in small ways that still parse: another name, another
number, another operator, a line gone or doubled. What the compiler accepts is
built with the sanitizers and run. A program that Dyno accepted must never read
or write memory it doesn't own, whatever it computes.

usage: mutate.py [seed] [programs] [compiler]
"""
import concurrent.futures, glob, os, pathlib, random, re, subprocess, sys, tempfile

root = pathlib.Path(__file__).resolve().parents[2]
seed = int(sys.argv[1]) if len(sys.argv) > 1 else 1
count = int(sys.argv[2]) if len(sys.argv) > 2 else 1000
dyno = sys.argv[3] if len(sys.argv) > 3 else str(root / "target/release/dyno")
hw = str(root / "tests/hw.c")

programs = []
for f in sorted(glob.glob(str(root / "tests/cases/*.txt"))):
    for case in pathlib.Path(f).read_text().split("\n=== "):
        if "\n--- " not in case:
            continue
        head, end = case.split("\n--- ", 1)
        body = head.split("\n", 1)[1] if "\n" in head else ""
        kind = end.split("\n")[0].split(" ")[0]
        if body.strip() and kind in ("out", "tests", "panic", "fails", "exit"):
            programs.append(body + "\n")

TOKEN = re.compile(r'"[^"\n]*"|//[^\n]*|[A-Za-z_][A-Za-z_0-9]*|\d+(?:\.\d+)?[A-Za-z/]*|\.\.=|==|!=|<=|>=|&&|\|\||->|=>|\s+|.', re.S)
KEY = set("fn let var if else match within every machine on when never motor sensor off fresh given after test assert return break continue struct enum type for in while parallel columns arena extern use mut own none some true false sent to const loop and or not as".split())
OPS = [["+", "-", "*", "/", "%"], ["<", "<=", ">", ">=", "==", "!="], ["&&", "||"]]
NUMS = ["0", "1", "2", "3", "7", "100", "255", "256", "65535", "2147483647", "2147483648", "9223372036854775807", "1000000", "0.5", "1.5"]

def mutate(r, text):
    lines = text.split("\n")
    for _ in range(r.choice([1, 1, 2, 3])):
        how = r.randrange(10)
        if how < 6:
            i = r.randrange(len(lines))
            toks = TOKEN.findall(lines[i])
            names = [t for t in TOKEN.findall(text) if re.fullmatch(r"[A-Za-z_]\w*", t) and t not in KEY]
            idx = list(range(len(toks)))
            r.shuffle(idx)
            for j in idx:
                t = toks[j]
                if how in (0, 1) and re.fullmatch(r"[A-Za-z_]\w*", t) and t not in KEY and names:
                    toks[j] = r.choice(names); break
                if how in (2, 3) and re.fullmatch(r"\d+(?:\.\d+)?([A-Za-z/]*)", t):
                    unit = re.fullmatch(r"\d+(?:\.\d+)?([A-Za-z/]*)", t).group(1)
                    toks[j] = r.choice(NUMS) + unit; break
                if how in (4, 5):
                    group = next((g for g in OPS if t in g), None)
                    if group:
                        toks[j] = r.choice(group); break
            lines[i] = "".join(toks)
        elif how == 6 and len(lines) > 2:
            del lines[r.randrange(len(lines))]
        elif how == 7:
            i = r.randrange(len(lines)); lines.insert(i, lines[i])
        elif how == 8 and len(lines) > 2:
            i, j = r.randrange(len(lines)), r.randrange(len(lines)); lines[i], lines[j] = lines[j], lines[i]
        else:
            i = r.randrange(len(lines)); l = lines.pop(i); lines.insert(r.randrange(len(lines) + 1), l)
    return "\n".join(lines)

def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, errors="replace", **kw)

def one(n):
    r = random.Random(seed * 1000003 + n)
    src = r.choice(programs)
    text = src
    for _ in range(20):
        if text != src:
            break
        text = mutate(r, src)
    if text == src:
        return ("same",)
    d = tempfile.mkdtemp(prefix="mutate")
    f = os.path.join(d, "p.dy")
    open(f, "w").write(text)
    try:
        p = sh([dyno, "check", f], timeout=20)
    except subprocess.TimeoutExpired:
        return ("compiler hangs", f)
    if p.returncode not in (0, 1) or "panicked at" in p.stderr:
        return ("compiler crashes", f, p.stderr[-400:])
    if p.returncode == 1:
        return ("refused",)
    tests = re.search(r'(?m)^test "', text) is not None
    e = sh([dyno, "emit", f] + (["--tests"] if tests else []), timeout=30)
    if e.returncode != 0:
        if "has no `fn main()`" in e.stderr:
            return ("no main",)
        return ("emit fails", f, e.stderr[-400:])
    c = os.path.join(d, "p.c")
    open(c, "w").write(e.stdout)
    exe = os.path.join(d, "p")
    b = sh([os.environ.get("CC", "cc"), "-std=gnu11", "-w", "-fwrapv", "-fno-strict-aliasing", "-fsanitize=address,undefined", "-fno-sanitize-recover=undefined", c, hw, "-o", exe, "-lm"], timeout=120)
    if b.returncode != 0:
        if "Undefined symbols" in b.stderr or "undefined reference" in b.stderr:
            return ("needs other C",)
        return ("C refused", f, b.stderr[-700:])
    try:
        x = sh([exe], timeout=8, env={**os.environ, "ASAN_OPTIONS": "detect_leaks=0", "DYNO_LEAKS": "1"}, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        return ("runs long",)
    err = x.stderr
    if "AddressSanitizer" in err or "runtime error:" in err or "leaked" in err:
        return ("memory", f, err[-700:])
    if x.returncode < 0 or x.returncode not in (0, 1, 101):
        return ("dies", f, x.returncode, err[-500:])
    return ("fine",)

tally, bad = {}, []
with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
    for res in pool.map(one, range(count)):
        tally[res[0]] = tally.get(res[0], 0) + 1
        if len(res) > 1:
            bad.append(res)
print(f"{count} programs from {len(programs)}: " + ", ".join(f"{v} {k}" for k, v in sorted(tally.items())))
seen = set()
for b in bad:
    key = (b[0], re.sub(r"0x[0-9a-f]+|\d+", "N", str(b[-1]))[-160:])
    if key in seen:
        continue
    seen.add(key)
    print(*b, sep="\n  ")
sys.exit(1 if bad else 0)
