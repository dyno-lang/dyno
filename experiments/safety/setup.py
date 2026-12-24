#!/usr/bin/env python3
"""Makes one folder per language for an author: the tasks, the hardware file and
a `build` script that keeps every attempt. usage: setup.py folder [twenty]"""
import pathlib, shutil, sys

here = pathlib.Path(__file__).resolve().parent
root = here.parent.parent
part = here / "twenty" if "twenty" in sys.argv else here  # tasks 4 to 20, or 1 to 3
CHECK = {
    "py": 'python3 -m py_compile "$f"',
    "cpp": 'clang++ -std=c++20 -Wall -Wextra -fsyntax-only "$f"',
    "rs": 'rustc --edition=2021 --emit=metadata -o attempts/.meta "$f"',
    "dy": './dyno check "$f"',
}
for lang, check in CHECK.items():
    d = pathlib.Path(sys.argv[1]) / lang
    (d / "attempts").mkdir(parents=True)
    for t in (part / "tasks").glob("*.md"):
        shutil.copy(t, d)
    shutil.copy(part / "api" / {"py": "hw.py", "cpp": "hw.hpp", "rs": "hw.rs", "dy": "hw.dy"}[lang], d)
    if lang == "dy":
        shutil.copy(root / "docs/guide.md", d)
        shutil.copy(root / "target/release/dyno", d)
    (d / "build").write_text(f"""#!/bin/sh
# usage: ./build 1    checks 1.{lang}
cd "$(dirname "$0")"
f="$1.{lang}"
n=$(ls attempts | grep -c "^$1-.*\\.{lang}$")
cp "$f" "attempts/$1-$n.{lang}"
{check} > "attempts/$1-$n.log" 2>&1
s=$?
cat "attempts/$1-$n.log"
echo "exit $s" >> "attempts/$1-$n.log"
[ $s = 0 ] && echo "$f builds"
exit $s
""")
    (d / "build").chmod(0o755)
