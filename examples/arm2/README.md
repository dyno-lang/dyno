# arm2: two joints on bus servos

An arm with a shoulder and an elbow, each a Feetech STS servo, with the driver
from [drivers](../../drivers).

It never ran on a real servo. What is here ran against the stand-in that comes
with the drivers: two made-up servos behind a serial port that is not there.

## What is here

- `arm2.dy` has the rules, `turn_to`, five moves and the tests.
- `hw.c` is the C side: a line for each motor and each sensor.

The rules: no joint goes past its end stop, and the shoulder doesn't come down
while the elbow is bent, because the forearm would hit the table. Each rule
ends early by 0.175 rad. `arm2.dy` says at the top where that number comes
from.

## Without servos

```sh
dyno test arm2.dy
python3 ../../drivers/standin.py sts --ids 1,2
```

The stand-in prints the name of its port, such as `port /dev/ttys004`. Give
that to the program, in a second terminal:

```sh
STS_PORT=/dev/ttys004 dyno run arm2.dy hw.c ../../drivers/sts.c
```

The program prints this, after about seven seconds:

```
start: shoulder 0.0 rad, elbow 0.0 rad
shoulder up: There at 0.88 rad
elbow bent: There at 0.78 rad
shoulder down: Refused at 0.7 rad
elbow straight: There at 0.02 rad
shoulder down: There at 0.02 rad
```

The third move is one that the rules don't allow, so it is stopped on the way.
Meanwhile the stand-in prints every place a servo is sent to, with the time
and where the servo is then:

```
   0.012  servo 1 goal 2048 (it is at 2048.0)
   0.012  servo 1 power on
   0.012  servo 1 goal 2051 (it is at 2048.0)
   0.023  servo 1 goal 2055 (it is at 2048.9)
   0.033  servo 1 goal 2058 (it is at 2050.7)
```

A step is 1/4096 of a turn, and 2048 is 0 rad. At 0.5 rad/s the goal moves 326
steps a second.

Things to try: Ctrl+C in the middle of a move. Start the stand-in with
`--quiet-after 3` and the servos stop answering after three seconds, or with
`--stuck` and they can't turn. Add `--record` to the run and play it again
with `dyno replay arm2.dy` and the name of the recording.

## With servos

This was not done. [The drivers' README](../../drivers/README.md) has what to
check on a real servo first, and that list comes before this program: start
with one that only asks for an angle. The end stops and the table in `arm2.dy`
are made up, so put in the numbers of your arm. `STS_PORT` is then the port of
the adapter, such as `/dev/ttyUSB0`.
