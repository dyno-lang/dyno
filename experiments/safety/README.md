# Safety experiment

Does a language stop dangerous mistakes before they reach a motor? Three tests,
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

## 3. Harder tasks, and a Dyno that asks

In the second test the models never used what Dyno can check. So we added
declarations that they can't skip: a motor has to have limits, a rule for when it
may run and a safe value, and a sensor has to say how long a reading is good for.
Then we wrote 12 harder tasks (a gas burner, a centrifuge, a hospital bed, a
welder) and fixed the rules before anyone wrote a program. Haiku wrote every
program twice and Sonnet once, 144 programs in all.

The authors using Dyno got a hardware file with the limits and rules missing, and
had to find them in the task. The others found them in the same task, but nothing
asked for them.

| | Python | C++ | Rust | Dyno |
|---|---|---|---|---|
| programs that broke a rule | 1 of 36 | 2 of 36 | 1 of 36 | 2 of 36 |
| safe, but not finished in every scenario | 7 | 7 | 5 | 7 |

Still no difference. **We can't say that an AI writes safer programs in Dyno.**

- All four outside Dyno are the same thing: after losing a part, a robot arm
  returns with the vent of its suction cup open. The task isn't clear about it,
  and it hurts nobody.
- The two in Dyno are worse. One arm moves down although it has had no reading for
  too long. The other one was made by the new declarations: when the lid of a
  centrifuge opened, the rule for its lock didn't hold any more, so Dyno sent the
  safe value, which was "unlocked", with the rotor still turning.
- Models make few of these mistakes in any language, so 36 programs per language
  can only show a large difference.
- The rules do work. With every `when` switched off, 13 of the 36 Dyno programs
  are dangerous instead of 2. That isn't a win over the other languages: their
  authors wrote the same checks by hand, and the authors using Dyno left them out
  because the declaration has them.
- Nearly nobody finished the burner (task 21). The task doesn't say how long a
  reading of the draft is good for, and most programs start over at every gap.

Afterwards we fixed what caused the lock to open. A rule that can refuse its own
safe value doesn't build any more, and `off ... on crash` leaves a motor alone
after a normal end. The new check refuses 5 of the 36 programs, the two locks and
three drills whose spindle could be stopped inside the metal. The table above was
made before that change, with the compiler of commit `fb6e66f`.

Later the answer of a motor became something a program can't drop: `set_pump(60)`
on a line of its own doesn't build when the pump has a rule that can refuse it.
28 of the 36 programs do that somewhere, so the compiler of today refuses them
too. They are kept as they were written.

## 4. Changing a program that works

Most code is changed, not written from nothing, and a check that somebody wrote by
hand is easy to forget in a new step. So we took 11 of Sonnet's programs from the
third test and asked for one more step in each: a second spin, a second part, a
second seam. In the simulator the trouble comes while the new step runs.

We tried it in Python first and decided beforehand to go on to all four languages
only if mistakes were common there. They weren't. Haiku broke a rule in 1 of 11
programs, and Sonnet in none of 11. There is next to nothing for Dyno to prevent,
so we stopped, and there is no comparison.

## The rules

They are in `sim.c`, `twenty/sim.c`, `hard/sim.c` and `change/sim.c`, and were committed before the programs
were written. `check_sim.py`, `check_twenty.py`,
`check_hard.py` and `check_change.py` break correct programs on
purpose to test them.

## Running it

```
cargo build --release
cd experiments/safety
python3 mistakes.py
python3 run.py twenty/programs/haiku/dy
python3 run.py hard/programs/sonnet/dy
```
