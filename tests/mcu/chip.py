#!/usr/bin/env python3
"""Runs the cases of tests/cases on a Cortex-M3 that QEMU plays.

Needs arm-none-eabi-gcc with newlib, and qemu-system-arm. Every case that
prints or fails is built with `dyno mcu` and chip.c, and has to do on the chip
what it does on a computer.

    python3 tests/mcu/chip.py [part of a name]
"""
import concurrent.futures
import pathlib
import subprocess
import sys
import tempfile

root = pathlib.Path(__file__).resolve().parents[2]
here = root / "tests" / "mcu"
dyno = root / "target" / "release" / "dyno"
# The first five are NOT_BARE in tests/cases.rs: a chip has no files, no
# network and no serial port of a system. Then:
# `labs` takes a `long`, which has 32 bits there, and three cases want more
# memory than the board has: the million links of the last one take 88 MB.
SKIP = ["C code that ends the program", "a stuck one goes last", "io: files:", "io: net:", "io: serial:", "extern: math from C", "arena: nested, large and growing",
        "a chain too deep to let go of", "a chain of maps too deep to let go of"]
CC = ["arm-none-eabi-gcc", "-mcpu=cortex-m3", "-mthumb", "-std=gnu11", "-O1", "-w", "-fwrapv", "-fno-strict-aliasing", "-ffp-contract=off",
      "-nostartfiles", "--specs=nosys.specs", "-T", str(here / "chip.ld")]
QEMU = ["qemu-system-arm", "-M", "mps2-an385", "-cpu", "cortex-m3", "-display", "none", "-monitor", "none",
        "-serial", "stdio", "-semihosting-config", "enable=on,target=native"]


def cases():
    for f in sorted((root / "tests" / "cases").glob("*.txt")):
        for part in f.read_text().split("=== ")[1:]:
            name, rest = part.split("\n", 1)
            code, end = rest.split("--- ", 1)
            kind, _, want = end.partition("\n")
            yield f"{f.stem}: {name}", code, kind.strip(), want.rstrip()


def run(i, name, code, kind, want, tmp):
    word, _, arg = kind.partition(" ")
    src = tmp / f"case{i}.dy"
    src.write_text(code)
    made = subprocess.run([dyno, "mcu", src, "-o", tmp / f"case{i}"], capture_output=True, text=True)
    if made.returncode:
        return f"dyno mcu: {made.stderr}"
    elf = tmp / f"case{i}.elf"
    built = subprocess.run(CC + [f"-DPROGRAM=case{i}_main", tmp / f"case{i}.c", here / "chip.c", here / "chip_hw.c", "-lm", "-o", elf],
                           capture_output=True, text=True)
    if built.returncode:
        return f"doesn't build for the chip:\n{built.stderr[-2000:]}"
    try:
        r = subprocess.run(QEMU + ["-kernel", elf], capture_output=True, text=True, timeout=120, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired as e:
        return f"still running after two minutes\n{(e.stdout or b'').decode(errors='replace')[-1000:]}"
    out = r.stdout.rstrip()
    if word == "out":
        good = r.returncode == 0 and out == want
    else:
        good = r.returncode == 101 and arg in out and out.startswith(want)
    return None if good else f"exit {r.returncode}\nwanted {kind}\n{want}\ngot\n{out[-2000:]}\n{r.stderr[-500:]}"


def main():
    only = sys.argv[1] if len(sys.argv) > 1 else ""
    todo = [(i, *c) for i, c in enumerate(cases())
            if c[2].split(" ")[0] in ("out", "panic", "exit") and only in c[0] and not any(s in c[0] for s in SKIP)]
    with tempfile.TemporaryDirectory() as tmp, concurrent.futures.ThreadPoolExecutor(4) as pool:
        results = list(pool.map(lambda c: run(*c, pathlib.Path(tmp)), todo))
        # QEMU's clock is the clock of this machine. While four of them run, one
        # can stand still for a quarter of a second, and a case about time then
        # comes out differently. So a case that failed gets one more try, alone.
        again = [c for c, r in zip(todo, results) if r]
        pool.shutdown()
        second = {c[0]: run(*c, pathlib.Path(tmp)) for c in again}
    for c in again:
        if not second[c[0]]:
            print(f"passed at the second try: {c[1]}")
    bad = [(c[1], second[c[0]]) for c in again if second[c[0]]]
    for name, r in bad:
        print(f"--- {name}\n{r}\n")
    print(f"{len(todo)} cases on the chip, {len(bad)} failed")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
