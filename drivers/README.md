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
- `dxl.c`, `dxl.h`: Dynamixel with Protocol 2.0, the X series
- `lx.c`, `lx.h`: Hiwonder and LewanSoul, such as the LX-16A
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
the rate, when it is not the one the servos are sold with. On Linux that can
be a rate that termios has a name for, such as 57600, 115200, 500000, 1000000
or 2000000. An angle is in radians, with 0 in the middle of the servo's turn.
If your joint counts from somewhere else or the other way round, change it in
these two functions. From C++ the headers can be used as they are.

In a library, `dyno lib arm.dy`, the driver is linked where the library is
used: `cc main.c hw.c sts.c -L. -larm -lm -lpthread`. That was built and run
once, with no servo. In a node that `dyno ros2` writes, the motors and the
sensors are topics and not C functions, so a driver has no place there. Make
a library and call it from a node of your own, as
[examples/pincer1](../examples/pincer1) does with its own C side. A driver
under ROS 2 was never tried.

`examples/arm2` is an arm with two joints, with its rules, its tests, and how
to see it move against the stand-in.

## What a driver does

A thread of the driver talks to the bus, and the functions that Dyno calls only
hand numbers over. A round of the thread takes 10 ms, or as long as the servos
need to answer if that is more: first every servo that is driven is sent the
next place to go, then each servo is asked where it is. A round has to stay
well under 50 ms, because a joint is only sent on while its reading is younger
than that.

**How long a call takes.** Asking for an angle never waits, with one exception:
the first time a servo is asked about, the call waits for its first answer, at
most 50 ms, and not while a joint on that bus is turning. That is so that a
program can ask where a joint is in its first line. A speed is stored and the
call comes back. A stop, which is a speed of 0 after another speed, waits
until the thread has sent it on, at most 50 ms. Against the stand-in on a Mac,
300 stops with each driver took between 0.5 and 4.4 ms, and the longest of
10,000 calls for an angle took 0.2 ms. A real wire is slower than the
stand-in: at 57,600 baud the places for six Dynamixel servos alone are 8 ms on
the wire.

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
and after a crash, and uses no lock, no memory and no stdio. That holds for a
speed of 0 only, so the `off` value of a joint has to be `0rad/s`.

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
a place" counts as not there. A driver doesn't read temperature, voltage or
load. A port that goes away while the program runs is not opened again. And
a servo is used inside one turn: a joint that goes round and round is not for
these drivers.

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
- The byte in an answer that says what is wrong with the servo, such as too
  hot or too much load, is not looked at.
- A place below 0 is read as the documents give it, with the top bit as the
  sign. It only comes up past the ends of the turn.

## Dynamixel with Protocol 2.0: `dxl.c`

For the X series, XL330, XL430, XC430, XM430, XH430 and their kind, which have
4096 steps in a turn and the goal at address 116. Not for servos that speak
Protocol 1.0, and not for the XL-320 or the PRO series, which have other
addresses.

The functions are `dxl_speed` and `dxl_angle`, the bus is a `dxl_bus`, and the
port is `DXL_PORT`. It expects 57,600 baud, 8 bits, no parity, which is how
the servos are sold, on an adapter such as the U2D2. `DXL_BAUD` says another
rate if you have set one in the servos. Every servo needs an id of its own.
They are sold with id 1.

At the start it reads the operating mode of the servo (address 11), which has
to be 3, the one where it goes to a place inside one turn. With the first
speed it writes the place of the servo as its goal (address 116) and then 1 to
the torque switch (address 64). After that it writes goals, to all driven
servos in one packet (instruction 0x83) that no servo answers, and reads the
four bytes of the place at address 132 from each servo. Step 2048 is 0 rad,
and a radian is 651.9 steps.

Check this on a real servo first:

- The same first four as for a Feetech servo above: only ask and turn it by
  hand, a slow first move, the speed, and Ctrl+C and a pulled wire in the
  middle of a move. Here too I don't know whether a goal that is written while
  the torque is off is kept.
- The servo's own profile for speed and acceleration (addresses 112 and 108)
  is left as it is. 0, as the servos are sold, is no profile.
- The U2D2 has an FTDI chip, which holds answers back for 16 ms unless it is
  told not to. On Linux the driver asks for that, and it was never tried. If
  it doesn't work, or on a Mac, every answer takes 16 ms. Three servos then
  take about 50 ms a round, which is as old as a reading may get before it is
  thrown away: lower the timer of the adapter by hand, or expect "no reading"
  much of the time.
- At 57,600 baud a question and its answer are 29 bytes, which is 5 ms on the
  wire. By that count a round with six servos takes about 40 ms, and that is
  as many as this rate carries. A higher rate, set in the servos with the
  maker's tool, makes the rounds shorter.
- An answer that says an error (any number but 0 in its error byte) is no
  reading. The top bit of that byte, which a servo sets when it has shut
  itself down, is not looked at.
- The servo has to answer a read: its "status return level" (address 68) must
  be 1 or 2. It is sold with 2.
- The protocol puts one more FD behind the bytes FF FF FD where they come up
  inside a packet. The driver doesn't do that and doesn't undo it. In what it
  sends they can't come up, and a place inside the turn doesn't have them. An
  answer that has them is longer than expected and is thrown away.
- The CRC is the one of the example packets in the e-Manual: the stand-in
  checks itself against one of them when it starts.

## Hiwonder and LewanSoul: `lx.c`

For the bus servos that count 1000 over 240 degrees, such as the LX-16A, the
LX-224 and the HTD-45H.

The functions are `lx_speed` and `lx_angle`, the bus is an `lx_bus`, and the
port is `LX_PORT`. It expects 115,200 baud, 8 bits, no parity, the only rate
these servos have, on an adapter that passes the serial line through to the
bus. A controller board that speaks its own protocol to the computer is not
that. Every servo needs an id of its own. They are sold with id 1.

At the start it asks whether the servo is set to be a servo or a wheel
(command 30), and it has to be a servo. With the first speed it sends a move
(command 1) to the place where the servo is, and switches its power on
(command 31). After that every driven servo gets a move in every round, with
10 ms as the time to get there, and every servo is asked where it is (command
28). These servos have no packet for several of them at once and answer none
of the moves. Count 500 is 0 rad, and a radian is 238.7 counts.

Check this on a real servo first:

- The same first four as for a Feetech servo above: only ask and turn it by
  hand, a slow first move, the speed, and Ctrl+C and a pulled wire in the
  middle of a move.
- A count is 0.24 degrees, so a slow joint moves in steps: at 0.1 rad/s the
  place changes every 42 ms. I don't know how smooth that is.
- I don't know how a servo takes a new move every 10 ms, each with 10 ms as
  its time. If it stutters, try another `LX_OVER`.
- Whether the count of 1000 over 240 degrees holds for your model. The
  quarter turn by hand shows it.
- With many servos a round gets long, because each gets its own move: a move
  is 1 ms on the wire and a question with its answer a little more. By that
  count a bus carries about fifteen of them.
- The one robot around here with these servos, Pincer1, drives them through
  its own board and its ROS nodes, not with this file. What was measured there
  says nothing about this driver.

## The stand-in

```sh
python3 standin.py sts --ids 1,2
```

It prints the name of a port that is not there, a pseudo-terminal, and plays
servos 1 and 2 behind it. Give that name to the program as `STS_PORT`. With
`dxl` or `lx` in the place of `sts` they are Dynamixel or Hiwonder servos.

Each time a servo is sent somewhere new the stand-in prints a line with the
time, and Ctrl+C ends it with where every servo ended. A made-up servo follows
the place it is sent to with a lag of 30 ms. The time that a Hiwonder move
carries is not used.

Every packet that comes in is looked at byte by byte: the header, the id, the
length, the instruction, the checksum, and whether the servo has that register
with that many bytes. A packet that is wrong is refused with a line that says
why, and is not answered. `--quiet-after 2` makes the servos stop answering,
`--bad-after 2` turns a bit over in every answer, `--echo` sends every packet
back first, `--pieces` sends answers a few bytes at a time, `--noise` puts a
damaged answer before each one, `--stuck` holds the servos, and `--mode 1`
sets them to a mode the driver can't use. `tests/drivers.rs` runs each driver
against all of these.
