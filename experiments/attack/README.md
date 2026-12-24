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

RESULT
## What this doesn't cover

- A rule that is wrong or missing. Dyno keeps the rules you write.
- A sensor that lies.
- C code that drives a motor behind Dyno's back, or changes its memory.
- `kill -9`, a power cut or a computer that crashes. That needs a watchdog on the
  board or in the motor driver.
- A computer that is so busy that it doesn't let the program run in time.
- Programs built with `--host-clock`. They look at the rules in every loop, but
  nobody stops them when C code hangs.
