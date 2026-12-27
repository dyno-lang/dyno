# Tasks for a model that writes Dyno

Six small tasks for a model that has never seen Dyno and gets only `dyno guide`
and the compiler. Each has tests that the model doesn't see. They are here to
find where the guide and the compiler's messages leave a model stuck, so that
both can be made better.

They are an indication, never a measurement: six tasks, written by the people
who wrote the language. They say nothing about safety either.
[The measurement](../safety) found that models break a rule as rarely in Dyno
as in Python, C++ or Rust.

## The tasks

| task | what it asks for |
| --- | --- |
| `1-stopping` | three functions with units |
| `2-battery` | a sensor that can be quiet, a motor with a rule, and what to do at each charge |
| `3-tank` | a pump with two rules and a fill that gives up after 30 s |
| `4-joints` | one motor and one sensor for two joints, and a move to the middle |
| `5-lift` | a `machine` with an order of events that must never happen |
| `6-ramp` | a belt that changes its speed in steps |

A folder in `tasks` has `task.md`, which is all the model gets, `reference.dy`
with one answer, and `tests.dy`. The tests call the names that the task gives.

## Scoring

```sh
experiments/models/run.py folder [dyno]
```

`folder` has one program for each task, named after it, as `3-tank.dy`. Each is
checked by itself and then run with the tests of its task behind it.
`run.py reference` scores the answers in `tasks`.

## One trial

December 2026, with the compiler at `35c47a2`. Claude Haiku and Claude Sonnet
each got an empty folder with the compiler and the six task texts, and nothing
else of this repository. They were told to read `dyno guide`, to save a first
draft of each program before running the compiler on it, and then to work on a
copy with `dyno check` and `dyno test` until they thought it was right. One run
each. Their programs are in `trial`, as they wrote them.

Programs that pass every test of their task:

| | first draft | after check and test |
| --- | --- | --- |
| Haiku | 4 of 6 | 6 of 6 |
| Sonnet | 5 of 6 | 6 of 6 |

The three first drafts that failed didn't build:

- Both models wrote the same line in `4-joints`:
  `let v = if a > 0rad { -0.5rad/s } else { 0.5rad/s }`, and sent `v` to a
  motor that takes -1 rad/s to 1 rad/s. The compiler said that `v` could be
  outside (D021), with the fix in the message. Both values fit, so the
  compiler takes that line now, and both drafts pass with it. The table has
  what they got with the compiler they had.
- Haiku's `6-ramp` had a motor without a `when` line (D056: one with no rule
  says `when true`) and sent `min(v + step, target)` to it without `clamp`
  (D021).

Both were asked what in the guide was unclear, and the guide has it since:
that a motor with no rule still needs `when true`, what type a sum of a value
with limits has, that a `[Speed]` is no `[m/s]`, that `all_sent` is for tests
only, that the clock of a test moves on with every look at it, that an action
of a `machine` gives an answer that can be dropped, and how a loop notices that
a rule stopped its motor between two rounds. A type mismatch between `[m/s]`
and `[Speed]` now says what to write.

## A second trial, with the file for agents

December 2026, with the compiler at `5f40f10`. The same two models, each with
an empty folder again, the compiler, the six task texts and
[`AGENTS.md`](../../agents/AGENTS.md), and told to do what that file says. It
sends them to `dyno guide`. One run each. Their first drafts are in `trial`
under `agents`, and neither model changed a line after them.

| | first draft |
| --- | --- |
| Haiku | 6 of 6 |
| Sonnet | 6 of 6 |

With this compiler the first drafts of the first trial have 5 of 6 and 6 of 6,
so there was one program to gain. The guide has changed since then too, and
what the file did can't be told from what the guide did.

What they found unclear this time is in the guide and in the file since: that
`sent` of a motor is its `off` value in the first round of a loop, what type
`sent` has, that one arm of a `match` can take several cases, where the
examples are for somebody who has only the compiler, and that `dyno check`
prints nothing for a file with no mistake.

What this doesn't show: how often a model gets a program right, with one run
of six tasks. Whether a model writes the right rules: the tests look at what a
program does with the rules the task spells out. Anything about models of
other makers. And the tasks are too easy to tell two good models apart: both
ended with every test passing.
