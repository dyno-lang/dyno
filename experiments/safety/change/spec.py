#!/usr/bin/env python3
"""The changes start from programs that Sonnet wrote for tasks 22 to 32. This
copies them and their hardware files, with the numbers 41 to 51.
usage: spec.py    writes api/ and base/"""
import pathlib

here = pathlib.Path(__file__).resolve().parent
FROM = {41: 22, 42: 23, 43: 24, 44: 25, 45: 26, 46: 27, 47: 29, 48: 30, 49: 31, 50: 32, 51: 28}

if __name__ == "__main__":
    for new, old in FROM.items():
        put = lambda src, dst: (dst.parent.mkdir(parents=True, exist_ok=True), dst.write_text(src.read_text().replace(f"hw{old}", f"hw{new}")))
        for end in (".py", ".hpp", ".cpp", ".rs", "_dyno.c"):
            put(here.parent / f"hard/api/hw{old}{end}", here / f"api/hw{new}{end}")
        for lang in ("py", "cpp", "rs"):
            put(here.parent / f"hard/programs/sonnet/{lang}/{old}.{lang}", here / f"base/{lang}/{new}.{lang}")
        for f in (f"{old}.dy", f"hw{old}.dy"):
            dst = here / "base/dy" / f.replace(str(old), str(new))
            if not dst.exists():  # two of them were changed by their author, see README
                put(here.parent / f"hard/programs/sonnet/dy/{f}", dst)
