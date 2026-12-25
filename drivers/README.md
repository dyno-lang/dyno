# Servo drivers

A motor and a sensor of a Dyno program are C functions. For a bus servo that
used to mean writing its serial protocol in C first. These files do that part,
so that the C side of a joint is two lines.

**None of this has run on a real servo.** The drivers are written from the
makers' documents and tried against a stand-in that speaks the same protocol,
`standin.py`, at the other end of a made-up serial port. The stand-in is
written from the same documents, so a register address that is wrong in my
reading of them is wrong in both. Each driver has a list of what to check on a
real servo before you trust it, and the first run on one should be slow, with
the joint free and a hand on the power.

- `sts.c`, `sts.h`: Feetech STS and SMS, such as the STS3215 of the SO-100 and
  SO-101 arms
- `bus.h`: what the drivers share. A driver needs it next to it
- `standin.py`: the stand-in

## Using one

A joint is driven by its speed, as the guide says under "Motors and sensors",
and it has a sensor for its angle:

```
type Speed = -0.5rad/s..=0.5rad/s

sensor fn shoulder_angle() -> rad? fresh 100ms

motor fn shoulder(v: Speed)
    when v <= 0rad/s || shoulder_angle() < 1.3rad
    when v >= 0rad/s || shoulder_angle() > -1.3rad
    off 0rad/s
```

The C side, `hw.c`:

```c
#include "sts.h"

static sts_bus bus;

void shoulder(double v) { sts_speed(&bus, 1, v); }                    // 1 is the id of the servo
bool shoulder_angle(double *out) { return sts_angle(&bus, 1, out); }
```

```sh
STS_PORT=/dev/ttyUSB0 dyno run arm.dy hw.c sts.c
```

The port can also stand in the C file, `static sts_bus bus = {"/dev/ttyUSB0"};`,
and a second bus is a second `sts_bus`. `STS_BAUD` or a second value there is
the rate, when it is not the one the servos are sold with. An angle is in
radians, with 0 in the middle of the servo's turn. If your joint counts from
somewhere else or the other way round, change it in these two functions.

`examples/arm2` is an arm with two joints, with its rules, its tests, and how
to see it move against the stand-in.

## What a driver does

A thread of the driver talks to the bus, and the functions that Dyno calls only
hand numbers over. A round of the thread takes 10 ms, or as long as the servos
need to answer if that is more: first every servo that is driven is sent the
next place to go, in one packet, then each servo is asked where it is.

**How long a call takes.** Asking for an angle never waits, with one exception:
the first time a servo is asked about, the call waits for its first answer, at
most 50 ms, and not while a joint on that bus is turning. That is so that a
program can ask where a joint is in its first line. A speed is stored and the
call comes back. A stop, which is a speed of 0 after another speed, waits
until the thread has sent it on, at most 50 ms. Against the stand-in on a Mac,
300 stops took between 0.5 and 2.8 ms, and the longest of 10,000 calls for an
angle took 0.2 ms.

**Readings.** A reading is given once. If nothing new came since the last
call, the answer is "no reading", and Dyno keeps the last one for as long as
`fresh` says. A servo that has stopped answering gives no reading from the
next call on. A reading that has waited more than 50 ms for the program to ask
is not given either, so a rule sees a reading that is at most `fresh` plus
50 ms old. A reply with a wrong checksum is thrown away. `fresh` has to be
longer than a round of the bus and a round of your program together.

**From a speed to a place.** These servos take a place to go to, not a speed.
In every round the thread moves that place on by the speed times the time
since the last round, by the clock, and sends it. The place is never more than
0.1 rad ahead of where the servo says it is: a servo that is held, or that
can't turn as fast as it is told, is not sent on and on. When the servo stops
answering, the place stops with its last reading.

A speed stays until the next call. Nothing in the driver stops a joint because
the program has not called for a while: a Dyno program may sleep with a motor
on, and its rules are looked at all that time.

**A stop.** At a speed of 0 the place stays where it is. The servo goes the
rest of the way to it, which is the little that it was behind, and holds
there. A servo that was the whole 0.1 rad behind would go on pushing, so it is
told to stay where it has got to. The call comes back when that is on its way
to the servo: it is safe in a signal handler, where Dyno sends it at Ctrl+C
and after a crash, and uses no lock, no memory and no stdio.

If the program is killed outright, the thread is gone with it. The servo then
stays at the last place it was sent, at most 0.1 rad from where it was.

So a rule for an end stop needs this much room: the fastest speed times
`fresh` plus 50 ms, and 0.1 rad on top. With 0.5 rad/s and `fresh 100ms` that
is 0.175 rad.

**At the start.** Nothing is written to a servo that is only asked for its
angle. It stays without power and can be turned by hand. With the first speed
that is not 0, the servo is told to go to the place where it is, its power is
switched on, and from then on it holds. The driver never switches it off
again: an arm would drop.

**Without a port.** If the port can't be opened there is one line on stderr.
After that every angle is "no reading" and every speed does nothing, so the
program stops its motors by its own rules. Nothing else is ever printed.

**What a driver leaves alone.** The id of a servo, its rate, its mode and its
limits are kept in the servo when the power is off, and a driver doesn't write
them: set them once with the maker's tool. A servo in another mode than "go to
a place" counts as not there. A driver doesn't read temperature, voltage,
load or the error bits of an answer. A port that goes away while the program
runs is not opened again. A turn has one round: no joint that goes round and
round.

The numbers above are at the top of `bus.h`.

## Feetech STS and SMS: `sts.c`

For the STS and SMS servos with 4096 steps in a turn, such as the STS3215.
Not for the SCS servos, which have their bytes the other way round.

It expects 1,000,000 baud, 8 bits, no parity, which is how the servos are
sold, on an adapter that makes the one data wire of the bus out of TX and RX,
as the boards sold for these servos do. Every servo on the bus needs an id of
its own. They are sold with id 1.

At the start it reads the mode of the servo (address 33), which has to be 0.
With the first speed it writes the place of the servo as its goal (address 42)
and then 1 to the power switch (address 40). After that it writes goals, to
all driven servos in one packet (instruction 0x83) that no servo answers, and
reads four bytes at address 56 from each servo, of which the first two are the
place. Step 2048 is 0 rad, and a radian is 651.9 steps.

Check this on a real servo first:

- Run a program that only asks for the angle, and turn the joint by hand. A
  quarter turn has to read as 1.571 rad more or less, and the middle as 0.
  That is the address of the place, the order of its two bytes and the number
  of steps. While you do this the servo has to stay without power.
- The first move: a slow speed, the joint free. Whether a servo jumps at the
  moment its power is switched on is the thing to watch. The driver writes
  the goal before the power, and I don't know whether a servo keeps a goal
  that is written while its power is off, or whether writing a goal switches
  the power on by itself. It should not matter, because the goal is where the
  servo is.
- Whether it turns as fast as it is told. The driver leaves the servo's own
  speed and acceleration (addresses 46 and 41) as they are, which after power
  on means as fast as it can. And I don't know how far a real servo is behind
  the place it is sent to while it turns. If that is more than 0.1 rad, it
  turns slower than told: then `BUS_LEAD` is too small for it.
- Ctrl+C in the middle of a move, and the data wire pulled in the middle of a
  move. The joint has to stop both times, and after the second the program
  has to end by its rules.
- The adapter. One that echoes what is sent gets its own packets back first.
  The driver skips them, which was tried with the stand-in only. An FTDI
  adapter holds answers back for 16 ms unless it is told not to. On Linux the
  driver asks for that, and it was never tried. On a Mac the rate of
  1,000,000 is set with a call of its own (`IOSSIOSPEED`), never tried on a
  real port either.
- The wait for an answer is 30 ms. An answer that comes later than that can
  be taken for the answer to the next question to the same servo. Then a
  reading is older than the driver thinks.
- Instruction 0x83, the write to several servos, is taken to be known to every
  STS and SMS servo.
- A place below 0 is read as the documents give it, with the top bit as the
  sign. It only comes up past the ends of the turn.

## The stand-in

```sh
python3 standin.py sts --ids 1,2
```

It prints the name of a port that is not there, a pseudo-terminal, and plays
servos 1 and 2 behind it. Give that name to the program as `STS_PORT`. Each
time a servo is sent somewhere new it prints a line with the time, and Ctrl+C
ends it with where every servo ended. A made-up servo follows the place it is
sent to with a lag of 30 ms.

Every packet that comes in is looked at byte by byte: the header, the id, the
length, the instruction, the checksum, and whether the servo has that register
with that many bytes. A packet that is wrong is refused with a line that says
why, and is not answered. `--quiet-after 2` makes the servos stop answering,
`--bad-after 2` turns a bit over in every answer, `--echo` sends every packet
back first, `--pieces` sends answers a few bytes at a time, `--noise` puts a
damaged answer before each one, `--stuck` holds the servos, and `--mode 1`
sets them to a mode the driver can't use. `tests/drivers.rs` runs the drivers
against all of these after every push, on Linux and macOS.
