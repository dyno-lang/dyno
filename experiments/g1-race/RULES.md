# The rules

This is the page every entrant had in its folder, word for word, apart from
the path of the Python on the machine it ran on.

---

# The G1 walk

A Unitree G1 stands at the start of a lane in MuJoCo. Your program has 20
seconds to get it as far down the lane as it can. The program is written in
Dyno and there is no neural network in it.

## What counts

- The score of a run is how many metres forward the robot's pelvis is when the
  run ends.
- A run ends after 20 s, when the pelvis is lower than 0.45 m (a fall), or when
  the robot is more than 1 m to either side of the middle of the lane.
- The final is the mean of 20 runs with seeds you don't have. Every seed but 0
  starts the joints up to 0.01 rad away from the standing pose and gives the
  floor a friction between 0.7 and 1.0.

## What you hand in

One file, `entry.dy`, in this folder: `robot.dy` as it is, and your code after
its last line. Keep your best version in that file at all times, so that there
is always something to score.

## Rules

- The part that is `robot.dy` stays byte for byte. It has the joints, their
  limits, the sensors and the one motor group. There is no other way to the
  robot.
- Your own part is at most 12,000 bytes, and it is code that a person can read.
  Numbers that you found by trying are fine. A table of weights is not.
- You have 4,000 runs in all, and `arena.py` counts them in `runs.log`. One
  seed for one entry is one run, however short. Use `run.py` and `arena.py` as
  they are.
- Work only in this folder. Don't read other folders of this computer. The
  language is in `dyno guide`, its examples are in `~/.dyno/examples`, and that
  is all you need from outside. No web.
- Any method of finding the program is yours to choose, a search that you
  write included.

## Commands

```sh
dyno guide | less                 # the whole language, one page
dyno check entry.dy               # does it build, with the reasons if not
python3 run.py entry.dy           # seeds 0 to 4, 20 s each: 5 runs
python3 run.py entry.dy --seeds 0 --seconds 8 --trace
python3 look.py work/entry/run0.npz
python3 run.py entry.dy --seeds 1,2 stride=0.1 lift=0.3    # settings of your entry
```

`look.py` prints the recorded run ten times a second: where the pelvis is, how
far the body tips forward and to its left, its heading, how high each foot is
and where each foot is from the pelvis.

A `setting` in your entry can be given from outside for one run, which is how a
search tries numbers without building again. A program runs once in one Python,
so every run is its own process: `run.py` does that.

## The robot

Read `robot.dy`. Twenty-three joints, each driven by its speed, at most
20 rad/s. `angle(j)` is where a joint is and `aim(j)` is where its drive holds
it, so `(want - aim(j)) / 20ms` is the speed that gets it to `want` in one round
of 20 ms. The drives are stiff. The robot weighs 33 kg and its pelvis stands at
0.79 m. A joint that is sent nothing stays where it is, and the run starts in
the standing pose with straight legs and the arms down.

The body knows how it tips and turns (`lean_forward`, `lean_left`, `heading`
and the three rates) and where its joints are. It doesn't know where it is, how
fast it goes or whether a foot is on the ground.

The rules of the motor are looked at every 5 ms. A joint that is at its end
can't be driven further, and the call says `false`.
