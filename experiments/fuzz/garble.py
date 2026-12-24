#!/usr/bin/env python3
"""Breaks the test programs at random. The compiler has to answer every one of
them with a mistake or a program, never with a crash of its own, and never by
hanging. A program that it accepts has to get through the C compiler too.

usage: garble.py [seed] [programs] [compiler]
"""
import concurrent.futures, glob, os, pathlib, random, re, subprocess, sys, tempfile

root = pathlib.Path(__file__).resolve().parents[2]
seed = int(sys.argv[1]) if len(sys.argv) > 1 else 1
count = int(sys.argv[2]) if len(sys.argv) > 2 else 2000
dyno = sys.argv[3] if len(sys.argv) > 3 else str(root / "target/release/dyno")

programs = []
for f in sorted(glob.glob(str(root / "tests/cases/*.txt"))):
    for case in pathlib.Path(f).read_text().split("\n=== ")[0:]:
        body = case.split("\n", 1)[1] if "\n" in case else ""
        body = body.split("\n--- ")[0]
        if body.strip():
            programs.append(body + "\n")
for f in sorted(glob.glob(str(root / "examples/*.dy"))):
    programs.append(pathlib.Path(f).read_text())

TOKEN = re.compile(r'"[^"\n]*"|//[^\n]*|[A-Za-z_][A-Za-z_0-9]*|\d+(?:\.\d+)?[A-Za-z/]*|\.\.=|==|!=|<=|>=|&&|\|\||->|=>|\s+|.', re.S)
WORDS = ["fn", "let", "var", "if", "else", "match", "within", "every", "machine", "on", "when", "never", "motor", "sensor",
         "off", "fresh", "given", "after", "test", "assert", "return", "break", "struct", "enum", "type", "for", "in", "while",
         "parallel", "columns", "arena", "extern", "use", "mut", "own", "none", "some", "true", "false", "sent", "to", "const",
         "(", ")", "{", "}", "[", "]", ",", ":", ";", ".", "..=", "=", "==", "+", "-", "*", "/", "%", "!", "?", "&&", "||", "<", ">",
         "->", "=>", "'", '"', "0", "1", "99999999999999999999999", "1e999", "0.5m", "3s", "90deg", "-1", "x", "main", "int",
         "float", "bool", "string", "\n", "    ", "@", "#", "$", "\\", "`", "é", "\t", "\0"]

def garble(r, text):
    toks = TOKEN.findall(text)
    for _ in range(r.choice([1, 1, 1, 2, 3, 6])):
        if not toks:
            break
        i = r.randrange(len(toks))
        how = r.randrange(9)
        if how == 0: del toks[i]
        elif how == 1: toks.insert(i, r.choice(WORDS))
        elif how == 2: toks[i] = r.choice(WORDS)
        elif how == 3:
            j = r.randrange(len(toks)); toks[i], toks[j] = toks[j], toks[i]
        elif how == 4: toks.insert(i, toks[i])
        elif how == 5: toks = toks[:i]
        elif how == 6:
            j = min(len(toks), i + r.randrange(1, 12)); del toks[i:j]
        elif how == 7:
            j = r.randrange(len(toks)); toks.insert(i, toks[j])
        else:
            a = r.choice(programs); b = TOKEN.findall(a); k = r.randrange(len(b)); toks[i:i] = b[k:k + r.randrange(1, 20)]
    return "".join(toks)

def one(n):
    r = random.Random(seed * 1000003 + n)
    text = garble(r, r.choice(programs))
    d = tempfile.mkdtemp(prefix="garble")
    f = os.path.join(d, "p.dy")
    open(f, "w", encoding="utf-8", errors="surrogatepass").write(text)
    try:
        p = subprocess.run([dyno, "check", f], capture_output=True, text=True, timeout=20, errors="replace")
    except subprocess.TimeoutExpired:
        return ("hangs", f)
    if p.returncode not in (0, 1) or "panicked at" in p.stderr or "RUST_BACKTRACE" in p.stderr:
        return ("crashes", f, p.returncode, p.stderr[-400:])
    if p.returncode == 0:
        test = "test \"" in text or "\ntest " in text
        cmd = [dyno, "build", f, "-o", os.path.join(d, "p")] if not test else None
        if cmd and not re.search(r"\b(extern|motor|sensor)\s+fn\b|\buse\s", text):
            try:
                b = subprocess.run(cmd, capture_output=True, text=True, timeout=60, errors="replace")
            except subprocess.TimeoutExpired:
                return ("build hangs", f)
            if b.returncode != 0 and "has no `fn main()`" not in b.stderr + b.stdout:
                return ("C refused", f, b.returncode, (b.stderr + b.stdout)[-600:])
        return ("accepted",)
    return ("refused",)

tally = {}
bad = []
with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
    for res in pool.map(one, range(count)):
        tally[res[0]] = tally.get(res[0], 0) + 1
        if res[0] not in ("accepted", "refused"):
            bad.append(res)
print(f"{count} programs from {len(programs)}: " + ", ".join(f"{v} {k}" for k, v in sorted(tally.items())))
for b in bad[:25]:
    print(*b, sep="\n  ")
sys.exit(1 if bad else 0)
