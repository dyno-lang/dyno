# Can a bad program break a rule?

A rule that you write on a motor should hold whatever the rest of the program
does, no matter who wrote it. To find out, `attack.py` writes bad programs at
random. They send random values to four motors and do what no program should:
loops that never wait or never end, endless recursion, crashes, C code that
hangs, exits or crashes. Some have a motor whose driver never comes back. The
sensors change all the time, and many programs are killed halfway.

`hw.c` writes down every command with its time. `attack.py` then checks the rules
itself, without any help from Dyno. A program fails if

- a motor got a value that its rule forbade at that moment, or that is out of range,
- a motor kept its value for more than 0.12 s after its rule stopped holding,
- the program is gone and a motor doesn't have its `off` value.

```
experiments/attack/attack.py [seed] [files] [programs per file] [compiler]
```

Windows from Linux: `CC=x86_64-w64-mingw32-gcc-posix RUN=wine64 attack.py ...`.
Wine without a window has no Ctrl+Break, so there the programs are stopped with
`raise` from another thread.

## Result

| | programs | broke a rule | longest wait |
|---|---|---|---|
| macOS, before | 1,920 | 185 | 1.2 s |
| macOS | 1,200 | 0 | 80 ms |
| macOS (GitHub) | 960 | 0 | 89 ms |
| Linux (GitHub) | 960 | 0 | 96 ms |
| Linux on ARM (GitHub) | 960 | 0 | 60 ms |
| Windows (GitHub) | 960 | 0 | 62 ms |

"Before" looked at the rules only when a motor got a new value and in `sleep`
and `every`. Now it does so in every loop, and a second thread stops a program
that is stuck. The longest wait is how long a motor kept a forbidden value, and
more than 120 ms counts as broken.

These are seeds 531 and 5311 on our Mac, and 521 and 5211 on GitHub. In the second
seed of each, half of the programs had a stuck driver (`JAMS=0.5`).

Every new system showed us a mistake that our Mac had hidden, and all are fixed:

- Linux: a parallel loop in a container started a thread for every core of the
  host, and they kept the main thread from looking at the rules.
- Windows: we first froze a stuck program, but a frozen program can hold the lock
  that the motor driver needs.
- GitHub's Macs: with seed 521, three programs that were stuck in C turned their
  motor off too late, after up to 175 ms. The second thread counted its naps, and
  naps can get long on a slow computer. Now it counts time.

While we were working on it, the attack found a hole that we had missed: a motor
whose driver was stuck got its `off` value first and held up the others.

None of this proves that there is no way. If you find one, please open an issue.

The checks cost nothing in a program without motors. With one, our eight
benchmarks took between 0 and 9% longer.

## What this doesn't cover

- A rule that is wrong or missing. Dyno keeps the rules you write.
- A sensor that lies.
- C code that drives a motor behind Dyno's back, or changes its memory.
- `kill -9`, a power cut or a computer that crashes. That needs a watchdog on the
  board or in the motor driver.
- A computer that is so busy that it doesn't let the program run in time. On the
  shared Linux server that we rented, even a plain C loop was paused for up to
  154 ms now and then.
  When we made every nap of the second thread three times as long, a stuck
  program was stopped after up to 125 ms instead of 95 ms.
- Programs built with `--host-clock`. They look at the rules in every loop, but
  nobody stops them when C code hangs.
