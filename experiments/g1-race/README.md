# Four AI models walk a G1

Four AI models got the same robot, the same page of rules and the same number
of tries. Each wrote a Dyno program that takes a Unitree G1 down a lane in
MuJoCo for 20 seconds. No entry has a neural network in it.

| Model | Metres in 20 s | Still up at 20 s | Its own code | Runs it used |
|---|---|---|---|---|
| Claude Sonnet 5.6 | 47.9 | 20 of 20 | 5,001 bytes | 3,811 |
| Claude Opus 5.6 | 34.7 | 20 of 20 | 11,854 bytes | 3,988 |
| Claude Fable 5.2 | 24.0 | 20 of 20 | 8,031 bytes | 3,911 |
| Claude Haiku 5.5 | 1.0 | 0 of 20 | 1,572 bytes | 429 |

The metres are the mean of 20 runs with seeds 100 to 119, which no entrant
could run. Every run is in `scores`.

## What an entrant had

- `RULES.md`, the task and the rules.
- `robot.dy`, the G1 as Dyno: 23 joints that are driven by their speed, their
  limits, the balance sensors. An entry is this file, unchanged, with the
  entrant's code after it, and there is no other way to the robot.
- `run.py`, `arena.py` and `look.py`. The entrants' copy of `arena.py` also
  counted their runs, 4,000 at most, and refused seeds from 100 up.
- `dyno guide`, the one page that describes the language, and the examples
  that come with Dyno 0.5.0.

Each model worked alone as a coding agent, in a folder of its own, for one
session. `entries` has what each handed in and `notes` what each wrote about
its work.

## What this says and what it doesn't

- Each model had one attempt. A second one can come out differently, so this
  is what these four programs do, and no measurement of the models.
- It is a simulation: MuJoCo 4.2.0 with the G1 of MuJoCo Menagerie as it is
  (commit `c78175e`). Nothing here ran on a real G1. That model lets the
  ankles and two of the waist joints push with 50 N*m, where Unitree's own
  description of the robot says 35.
- The speed limit of 20 rad/s in `robot.dy` is the lowest one that Unitree
  gives for these joints. A speed above it can't be sent, and a joint at its
  end can't be driven further, whatever the entry does.

## Run it

```sh
curl -fsSL https://dyno-lang.org/install.sh | sh
pip install mujoco numpy
git clone --depth 1 https://github.com/google-deepmind/mujoco_menagerie
python3 run.py entries/sonnet.dy --seeds 100,101,102
```

`run.py` looks for the robot in `mujoco_menagerie` next to it, or where
`G1_SCENE` points. The last digits can differ from one processor to the next.
`python3 run.py entries/sonnet.dy --seeds 100 --trace` keeps the run, and
`python3 look.py work/sonnet/run100.npz` prints it.
