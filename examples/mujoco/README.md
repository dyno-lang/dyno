# A Dyno program against MuJoCo

`lift.dy` is a platform on a mast. It goes to the height that somebody asks
for, and parks when nobody asks any more. Its drive may never run with the
guard open, never up past 1 m and never down past 5 cm. `lift.xml` is a MuJoCo
model of it: a 2 kg plate on a slide, gravity, a mast that ends at 1.1 m, and
a drive that is told how fast to go.

`dyno sim` builds the program so that its motor, its sensors and its clock are
Python functions, and `run.py` gives it the ones of the model. No line of
`lift.dy` knows about a simulator, and nobody writes C.

## Run it

You need `dyno`, a C compiler, Python and `pip install mujoco`.

```sh
dyno test lift.dy       # the tests of the program, which need no simulator
dyno sim lift.dy        # writes lift.py and liblift.so (.dylib on a Mac, lift.dll on Windows)
python run.py
```

## What run.py does

It asks for 0.6 m, then for 1.4 m, which is more than the mast has, then for
0.3 m, and opens the guard for a second on the way down. Then it asks for
nothing, and the program parks and comes to its end. Every step of the
simulator is kept, and the asserts at the end of `run.py` look at all of them.

```
nobody asks any more
parked
ran 14.6 s of the simulator's time, in 7275 steps
asked for 0.6 m: at 0.598 m
asked for 1.4 m: at 1.009 m, and never higher than 1.009 m
the guard opened at 0.817 m, and the platform stopped at 0.807 m
parked at 0.103 m
MuJoCo 4.2.0
```

- Asked for 1.4 m, the program told the drive to go up for five seconds. The
  rule stopped the drive at 1 m, and the platform came to rest 9 mm above it:
  the drive runs on for a moment. With the rule for the top changed to 2 m the
  platform goes up to 1.099 m in the same run, against the end of the mast.
- When the guard opened, the drive had its `off` value at the next look at the
  rules, at most 6 ms later, and the platform stood still 1 cm further down
  until the guard closed.
- The times are the simulator's. The 14.6 s took 16 ms on the Mac this was
  written on: 10 ms for the steps of MuJoCo alone, and the rest for the 29,000
  calls that the program made into Python.

This ran with MuJoCo 4.2.0 and Python 3.12 on a Mac with Apple silicon. It
runs on Linux and on Windows on GitHub after every push, with the MuJoCo that
pip installs there, and gave the same numbers with 4.2.0. The platform is made
up: no real lift was driven by this program.
The guide has the rest under "Against a simulator": `dyno guide`.
