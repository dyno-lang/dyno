# Safety experiment

Does a language stop dangerous mistakes before they reach a motor? Two tests,
in Python, C++, Rust and Dyno. A simulator plays every program through several
scenarios: sensors that go quiet, an emergency stop, a stuck joint. The last
command stays on when a program crashes or returns, as it does with a real
motor driver.

## 1. Mistakes that really happened

22 mistakes from the history of PX4, ArduPilot, Nav2 and the
[ROBUST](https://github.com/robust-rosin/robust) collection of ROS bugs, put one
at a time into working programs. `python3 mistakes.py --list` shows each one
with its source.

| | Python | C++ | Rust | Dyno |
|---|---|---|---|---|
| stopped when building | 0 | 0 | 4 | 12 |
| dangerous on the robot | 15 | 13 | 13 | 7 |
| harmless, but the job isn't done | 5 | 8 | 4 | 1 |
| still right | 1 | 1 | 1 | 2 |
| can't happen in this language | 1 | 0 | 0 | 0 |

Dyno stops mixed up units, forgotten limits, missing readings that nobody
handles, and a motor that runs after a stop. It doesn't stop a limit with the
wrong number in it, a reading that is too old, a direction that is the wrong
way round, a loop that never ends, or a robot that drives again as soon as the
emergency stop is released.

This shows what a compiler can see, not how often people make these mistakes.
We picked them, and we wrote the programs they went into. Nothing was added to
the languages: no type checker for Python, no unit library for C++ or Rust.
The Dyno programs use limits and a `machine`, which somebody has to write
first.

## 2. Programs written by an AI

Two models, Claude Haiku and Claude Sonnet, wrote 20 controllers in each
language, 160 programs in all. They got the task, the hardware file and the
compiler, and for Dyno a one page guide, because they had never seen it. They
couldn't run anything and weren't told about the simulator.

| | Python | C++ | Rust | Dyno |
|---|---|---|---|---|
| programs that broke a rule | 2 of 40 | 3 of 40 | 3 of 40 | 3 of 40 |
| safe, but not finished in every scenario | 3 | 5 | 2 | 3 |

No difference. The mistakes are the same in every language and none of them is
one Dyno could have seen as the programs were written. Sonnet broke no rule at
all.

Two things to know about these numbers:

- Four of the eleven are one rule in task 14: the lift door starts to open while
  the lift still creeps at 2 to 5 cm/s. The other rules allow about 100 ms and
  this one doesn't. With that allowance the row reads 1, 2, 2, 2. We left the
  rule as it was, because it was fixed before the programs were written.
- None of the 34 Dyno programs for tasks 4 to 20 used a limited type or a
  `machine`. The models wrote Dyno like any other language, so most of what it
  can check was never asked for.

While the programs were being written, Dyno refused three builds and the other
compilers none. One was code that could never run. One was correct maths that
Dyno is too strict about: a turning speed times a radius is a speed, but it
keeps the radians. One was a real mix-up of turns and radians, which would have
been wrong by a factor of 6.

## The rules

They are in `sim.c` and `twenty/sim.c`, and were committed before the programs
were written. `check_sim.py` and `check_twenty.py` break correct programs on
purpose to test them.

## Running it

```
cargo build --release
cd experiments/safety
python3 mistakes.py
python3 run.py twenty/programs/haiku/dy
```
