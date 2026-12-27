# Dyno

A programming language for robots.

A bug in a normal program prints the wrong thing. A bug in a robot breaks the
robot, or hurts someone. Dyno is made to catch those bugs while you're still at
your desk, before a motor turns.

If you tell an arm to turn 400 degrees, most languages will happily do it. To
them it's just a number. Dyno knows it's an angle, knows how far your arm can
go, and refuses to build the program.

```
type Elbow = -90deg..=90deg

fn turn(angle: Elbow) { ... }

turn(45deg)        // fine
turn(400deg)       // error: 400deg is outside `Elbow`
turn(5m)           // error: expected `Elbow`, found `m`
let x = 5m + 3s    // error: left is in `m`, right is in `s`
```

Robots are the reason it exists, but you can write ordinary programs in it too.
It turns your code into C and lets the C compiler do the rest. There's no garbage
collector.

This is very early. Things will break and change.

## Try it

You need a C compiler: `cc` on macOS and Linux, and `gcc` from MinGW-w64 on
Windows. You don't need Rust. On a Mac with Apple Silicon and on Linux (x86-64
and ARM):

```sh
curl -fsSL https://dyno-lang.org/install.sh | sh
```

It puts the newest release into `~/.dyno`, with the examples, links
`~/.local/bin/dyno` to it and says what to try first. On Windows, in
PowerShell:

```powershell
irm https://dyno-lang.org/install.ps1 | iex
```

With Homebrew it is `brew install dyno-lang/dyno/dyno`. Or take the file for
your computer from the
[releases page](https://github.com/dyno-lang/dyno/releases/latest), unpack it
anywhere and run `./dyno run examples/arm.dy` in its folder.

There's also `dyno test`, `dyno check`, `dyno build` and `dyno fmt`, which
lays a file out the usual way.

`dyno hw arm.dy` writes the C file of your robot to start from, with a function
for every motor and sensor.

`dyno safety` prints every motor of a program with its range, its `off` value
and its rules, and what is left of each rule while a sensor has no reading.
`dyno test --faults` runs every test again with one sensor gone wrong, quiet,
frozen or jumping, and marks the runs where a motor was still on at the end.

For editors there is `dyno lsp`: the compiler's mistakes while you type, the
type of what the cursor is on, and where a name is declared.
[editors](editors) says how to point an editor at it, and has an extension for
VS Code with colours.

For an AI agent there is `dyno mcp`: check, test, faults, safety, fmt, replay
and the guide as tools, over the Model Context Protocol. [agents](agents) has
files that tell Claude Code, Cursor or Codex how to work in a project with
`.dy` files.

`dyno` also builds as WebAssembly, for a page where a program is written and
run in the browser. [play](play) has what it needs around it.

Dyno itself is written in Rust, so that is what you need to build it from the
source:

```sh
git clone https://github.com/dyno-lang/dyno && cd dyno
cargo build --release
./target/release/dyno run examples/arm.dy
```

Or `cargo install --git https://github.com/dyno-lang/dyno`, which puts `dyno` on
your path.

I use it on an Apple Silicon Mac. The tests also run on Linux (x86-64 and ARM)
and Windows after every push.

## Things it does that others mostly don't

You say what a motor may do where you declare it, and Dyno keeps it everywhere:

```
type Power = 0..=100

sensor fn lid_closed() -> bool
sensor fn water_level() -> cm? fresh 500ms

motor fn set_pump(power: Power)
    when power == 0 || (lid_closed() && water_level() > 5cm)
    off 0
```

The pump never gets more than 100. It stops by itself when the lid opens, or
when the level sensor has been quiet for half a second, whatever the program is
doing at that moment. It gets its `off` value when the program ends or crashes.
Leave out the limit, the rule or the safe value and it doesn't build. A call
that the rule refuses gives `false`, and a program that doesn't look at that
answer doesn't build either. We tried to break this with thousands of random
bad programs on macOS, Linux and Windows, see
[experiments/attack](experiments/attack).

You can try it at your desk. A test has no robot: it says what the sensors read
and looks at what the motors got.

```
test "the pump stops when the lid opens" {
    given lid_closed() = true
    given water_level() = 12cm
    assert set_pump(60)
    given lid_closed() = false after 2s
    sleep(3s)
    assert sent(set_pump) == 0
}
```

A test can also say how the world answers the motors, so a control loop runs
against something that moves, without a simulator:

```
test "it gets there, and stops" {
    given height() = 10cm changing by sent(lift)
    assert go_to(40cm)
    assert abs((height() else 0cm) - 40cm) < 2mm
}
```

The model is yours and as rough as you write it. It doesn't say that the robot
is like it.

A robot has more than one set of axes, and a point that the camera reports is
not a point the arm can go to. Dyno keeps them apart, the way it keeps metres
and seconds apart:

```
frame Base
frame Camera

// where the camera sits on the base, and how it is turned
const CAMERA = Camera.on(Base, 10cm, 0cm, 30cm, 0deg, 20deg, 0deg)

fn reach(target: point in Base) { ... }

let seen = Camera.point(50cm, 0cm, 0cm)
reach(seen)                  // error: expected `point in Base`, found `point in Camera`
reach(CAMERA.apply(seen))    // fine
```

Where the camera is can also come from a sensor, with a time after which it is
too old. A place worked out with an old one is then never used, because there
is nothing left to work it out with:

```
sensor fn mount() -> Camera to Base? fresh 50ms

let way = mount() else { return none }
reach(way.apply(seen))
```

You can say how long something may take. You also have to say what happens when
it takes too long, otherwise it won't build:

```
within 2s {
    every 10ms {
        arm.step()
        if arm.done() { break }
    }
} else {
    arm.stop()
}
```

A robot does several things at different speeds. They go into one block, take
turns, and can share variables without locks:

```
together {
    every 1ms { hold_balance() }
    every 20ms { plan_step() }
    every 1s { report() }
}
```

A loop that has to keep its time says `steady`, and then it doesn't build if
anything in it, or anything it calls, can take a time nobody knows: waiting,
asking for memory, a loop that may not end.

```
every 1ms steady {
    let lean = tilt() else { continue }
    if !balance(Torque.clamp(lean * gain)) { break }
}
```

You can write down what must never happen. Before your program ever runs, Dyno
tries every order of events and tells you if one of them breaks the rule:

```
machine Airlock {
    inner: bool = false
    outer: bool = false

    on open_inner when !outer { inner = true }
    on open_outer { outer = true }        // forgot to check the inner door

    never inner && outer
}
```

```
error[D030]: `never inner && outer` can happen in `Airlock`
 --> airlock.dy:8:11
  |
8 |     never inner && outer
  |           ^^^^^^^^^^^^^^
  = shortest way there:
      start: inner = false, outer = false
      1. open_inner -> inner = true
      2. open_outer -> outer = true
```

It only knows about the rules you wrote. It can't see a loose cable.

When something does go wrong on the robot, you can have the run again at your
desk. `dyno run cart.dy cart.c --record` writes down everything that reached
the program from outside: the clock, every sensor reading, every answer from C,
and what it read from a file, the network or a serial port. That goes into a
file with the day and the time in its name, and
`dyno replay cart.dy run-20261225-225533.rec` runs the program again on it,
with no robot. It takes every branch it took then, so a `print` you add shows
what the program saw on the way to the mistake.

## Files, the network and serial ports

A program reads and writes files, talks UDP and TCP and opens a serial port
with no C. Every call that waits says how long at most, and the rules of the
motors are looked at while it waits:

```
fn position(port: Serial, id: int) -> int ! str {
    port.send([255, 255, u8(id), 2, 1])?
    let got = port.receive(6, 20ms)?        // an empty list when nothing came in time
    if got.len < 6 { fail "servo {id} is quiet" }
    int(got[5])
}
```

A test opens nothing. A function stands in for the device, and the test looks
at what the program sent:

```
test "the position comes from the servo" {
    given serial("/dev/ttyUSB0") = fn(sent) { [255, 255, sent[2], 2, 0, 40] }
    let port = serial_open("/dev/ttyUSB0", 115200) else panic("no port")
    assert (position(port, 1) else 0) == 40
    assert sent_to("/dev/ttyUSB0") == [255, 255, 1, 2, 1]
}
```

What a program reads this way is on a recording too, so a replay needs no file,
no network and no device.

## Inside a C, C++ or Python program

You don't have to move a whole robot to Dyno. Write the part that has to be
right in it, and mark what the rest may call:

```
export fn hold(force: N) -> bool {
    squeeze(Force.clamp(force))
}
```

`dyno lib gripper.dy` makes `gripper.h` and `libgripper.a` from it, and your
program calls `gripper_hold(2.5)`. The rules of the motors hold there too, and
when your program crashes, hangs or exits, the motors get their `off` values.
There's a C++ program that uses it in
[examples/gripper.cpp](examples/gripper.cpp).

With `--python` you get a shared library and a Python module, as in
[examples/hold_egg.py](examples/hold_egg.py). So the part that decides what to
do can be anything, a trained policy too, and what reaches the motors still
goes through the rules you wrote.

`dyno ros2 base.dy` writes a ROS 2 package with the program as a node: its
sensors, motors and exported functions are the topics, and a motor's topic gets
the `off` value also when the program is stuck or crashes.
[examples/ros2](examples/ros2) is one, and it is built and tried in ROS 2
Humble and Jazzy containers after every push. For the messages a robot already
has, a line under a motor or a sensor says which one it is in:
`topic "cmd_vel" geometry_msgs/Twist.linear.x`. With such lines
[examples/turtlebot3](examples/turtlebot3) drives a TurtleBot3 in Gazebo up to
a wall and stops it before it, on the robot's own `/scan` and `/cmd_vel`. That
runs after every push too, with ROS 2 Humble.

`dyno sim lift.dy` builds a program so that it runs against a simulator before
it runs a robot. Its motors, its sensors and its clock are Python functions
then, with no C to write and no line of the program changed. The rules hold as
on the robot, and time is the simulator's. In [examples/mujoco](examples/mujoco)
a lift is asked for more than its mast has, and its own rule stops it at 1 m.
That runs against MuJoCo on Linux and Windows after every push. No other
simulator was tried.

[examples/pincer1](examples/pincer1) moves the four joints of a real robot's
arm, as a program and as a ROS 2 node, and says what was measured there.

[drivers](drivers) has the C side for three kinds of bus servos, Feetech STS,
Dynamixel with Protocol 2.0 and Hiwonder, so that a joint is two lines of C,
and [examples/arm2](examples/arm2) is an arm that uses one. They are written
from the makers' documents and tried against a stand-in that speaks the
protocols. None of them has run on a real servo.

## Making it fast

Put one word in front of a struct and lists of it are stored field by field. A
loop that only needs two fields then only reads those two:

```
columns struct Bot { x: m, v: m/s, name: str, battery: float }

for mut b in bots { b.x += b.v * dt }
```

Put another word in front of the loop and it runs on all cores. Dyno won't build
it if two threads could touch the same thing.

```
parallel for mut b in bots { b.step(10ms) }
```

And if you need a lot of memory for a short moment, `arena` throws it all away
in one go. Numbers can leave the block, text and lists can't.

```
let nodes = arena { count(build_tree(14)) }
```

On an M4 Pro, one core, compared with C and Rust programs doing the same work:

| | C | C, tuned by hand | Rust | Dyno |
|---|---|---|---|---|
| fannkuch | 122 ms | | 115 ms | 123 ms |
| matrix | 93 ms | | 95 ms | 95 ms |
| nbody | 90 ms | | 163 ms | 164 ms |
| particles | 150 ms | 29 ms | 150 ms | 32 ms |
| sieve | 101 ms | | 100 ms | 101 ms |
| spectral | 184 ms | | 145 ms | 151 ms |
| trees | 205 ms | 32 ms | 232 ms | 38 ms |
| words | 276 ms | | 332 ms | 276 ms |

`particles` uses `columns` and `trees` uses `arena`. You can get the same speed
in C or Rust, it just takes more than one word. Rust is a little faster in
`spectral` and `fannkuch`. The programs are in [bench](bench), run them with
`bench/run.py`.

C is well ahead in `nbody`. Dyno has the C compiler round every `*` and `+` by
itself, as Rust does, so that a program gives the same numbers on every
machine. The C program is built without that rule, and where the processor can
do `a * b + c` in one step it uses it. `--native` drops the rule, and `nbody`
then takes 90 ms.

That is with clang. With GCC on Linux, on the ARM and x86 machines GitHub
lends, Dyno is level with C or ahead of it except in these.

The hand-tuned C is about twice as fast in `trees`. GCC turns its last call
into a loop, and Dyno keeps a call of a function to itself a call, so that one
that never stops ends in a panic and not in a hang. Built that way the C
program takes about twice as long on x86 as well, and a third longer on ARM.

On x86 C is ahead in `spectral`, by a half to double depending on the
processor. The C program counts in 32-bit numbers and a Dyno `int` has 64 bits.
With 64-bit numbers in the C program the two take the same time, and so does
Rust. On x86 C is also ahead in `matrix`, by a twentieth to a quarter depending
on the processor. On ARM it is ahead in `nbody` by a quarter and in `matrix` by
an eighth, both from the rounding rule above.

## A bit more code

```
struct Joint { angle: deg, speed: deg/s }

fn Joint.step(mut self, dt: s) {
    self.angle += self.speed * dt
}

fn first(xs: [int]) -> int? {       // `?` means there may be no answer
    if xs.len == 0 { return none }
    xs[0]
}

fn main() {
    let n = first([]) else 0
    var j = Joint { angle: 0deg, speed: 90deg/s }
    j.step(100ms)
    print("{n}, {j.angle to deg}")
}

test "one step" {
    var j = Joint { angle: 0deg, speed: 90deg/s }
    j.step(1s)
    assert j.angle == 90deg
}
```

Tests have their own clock, so testing a one hour timeout takes no time. And
`dyno test` runs them inside `dyno`, without a C compiler, as long as nothing
in the file needs C code: a few milliseconds, where building first takes half
a second.

A map keeps a value for each key, in the order the keys came in. A function
can be a value, and lists have `map`, `filter`, `any`, `all`, `find` and
`sort_by` for them:

```
fn main() {
    var seen = ["left": 2, "right": 0]
    seen["up"] = 1
    for side, count in seen { print("{side}: {count}") }

    let limit = 1
    let often = seen.keys().filter(fn(k) { seen[k] >= limit })
    print(often)                    // ["left", "up"]
}
```

A function made this way holds its own copy of what it uses from around it, so
nothing changes behind its back. One that reaches a motor, waits, or asks for
memory is still found when it is called through a value: the rules of a motor
and a `steady` round look at every function that could be behind it.

A function can be written once for many types. It is checked again for each
type it is used with, so it works with whatever has what it needs, units and
frames included:

```
fn mid<T>(a: T, b: T) -> T { a + (b - a) * 0.5 }

mid(2m, 4m)        // 3 m
mid(1s, 2s)        // 1.5 s
mid(2m, 4s)        // error: expected `m`, found `s`
```

More in [examples](examples), and the whole language is on one page in
[docs/guide.md](docs/guide.md).

## Writing it with an AI

`dyno guide` prints that page. A model that has never seen Dyno can write it
from there, as the two in [experiments/safety](experiments/safety) did. For a
model that has no compiler at hand, the page of the last release is at
[dyno-lang.org/llms-full.txt](https://dyno-lang.org/llms-full.txt). Most
mistakes come with a line that says how to fix them, `--json` prints them for a
program to read, and `dyno test` needs no robot. So a model can check its own
work before anything moves. [experiments/models](experiments/models) has six
tasks with tests that the model doesn't see, to find where the page leaves one
stuck.

We also measured whether an AI writes safer robot programs in Dyno than in
Python, C++ or Rust. It doesn't: models rarely break a rule in any of them. What
Dyno adds is that a rule you declared holds even when the program is wrong.

## Not there yet

Serial ports are for Linux and macOS, and were tried with pseudo-terminals
only: no byte of it was ever on a wire. The servo drivers have not run on a
real servo either. The network is IPv4 only.

It has moved one real robot so far: the four joints of its arm, slowly, on two
days. [examples/pincer1](examples/pincer1) has what was measured. Legs, faster
moves and other robots are not tried. Values that a program is started with
(`setting`), one motor declaration for all the joints and `topic` lines came
after that, and no real robot has run with them. A TurtleBot3 that Gazebo
plays has, with a setting and `topic` lines.

Microcontrollers are a big part of why it exists. `dyno mcu` writes C code that
needs no operating system, and the test programs give the same results that way
on a Cortex-M3 that QEMU plays. It hasn't run on a real chip yet.

## License

MIT
