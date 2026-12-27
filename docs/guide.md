# Writing Dyno

Everything you need to write a program, on one page. Files end in `.dy`.

```
fn main() {
    let name = "arm"          // can't change
    var count = 0             // can change
    count += 1
    print("{name} {count}")   // {} puts any value in a text
}
```

A line ends the statement, there are no semicolons. `//` starts a comment.
A value that never changes can stand outside the functions: `const REACH = 40cm`.

For a first program with a motor, a sensor and its tests, six parts of this
page are enough: "Numbers and units", "Limits", "Motors and sensors", "Time",
"Tests" and "A whole program".

The examples that this page names come with a release, in `examples` next to
`dyno`, and are at https://github.com/dyno-lang/dyno/tree/main/examples.

## Numbers and units

`int` is a whole number of 64 bits, `float` has 64 bits. There are also `i8` to
`i64`, `u8` to `u64` and `f32`. `int(x)` and `float(x)` convert, nothing converts
by itself. `/` on whole numbers drops the rest, `%` gives it. A whole number
that is written out and doesn't fit 64 bits doesn't build.

`+`, `-`, `*` and `/` on a `float` are each rounded by themselves: the C
compiler is told not to make one step of `a * b + c`, which some processors
can and others can't. So the same program gives the same numbers on an ARM
board and on an x86 laptop. `sin` and its kind come from the C library, and
their last digit can differ from one system to the next.

`&`, `|`, `^`, `<<` and `>>` work on the bits of whole numbers, which `0xff` and
`0b1010` write out. `^` is a power only inside a unit, as in `m/s^2`. Between
numbers it flips bits, so `n ^ 2` doesn't build: a square is `n * n`, and the
bit is `n ^ 0b10`.

A measurement is a number with a unit written against it: `20cm`, `1.5s`,
`-90deg`, `0.2m/s`. The unit is also the type: `fn wait(t: s)`. Units of the same
kind mix freely, so a value in `mm` fits where `m` is expected, and `1m > 20cm`.

- `+`, `-` and comparisons need the same kind of unit on both sides
- `*` and `/` make new ones: `10m / 2s` is a `m/s`, `5m / 2m` is a plain `float`
- `x to mm` gives the plain number of millimetres. `30deg to deg` is 30, and
  `int(...)` drops what is behind the point, so a measured value wants `round`
  first: `int(round(x to mm))`
- `8m/s` is a speed, and `8m / t` divides by the variable `t`. A number with
  the name of a unit, such as `let s = 4s`, can't stand in either: next to it
  only a space would tell the two apart, so the variable needs another name
- `n * 1m` turns a plain `float` into a measurement
- an angle times a length is a length: `90deg/s * 10cm` is a `m/s`. The other way
  round, say what a turn is: `v / (2.0 * 3.14159 * r) * 1rev` or `v / r * 1rad`
- what is for each turn stays so until it meets an angle: with `lead: mm/rev`,
  `lead * 3rev` is a length and `lead * 3.0` is still a `mm/rev`. The same holds
  for `N*m/rad`, and for what is left after dividing by an angle: a torque from
  a power is `power / speed * 1rad`
- a product is taken as a whole, so `turns * 80cm / 1rev` is a length however it
  is grouped
- `rpm` is a turning speed like `rad/s` and `rev/s`, so `v / r * 1rad` fits where
  `rpm` is expected, and `(v / r * 1rad) to rpm` is the number of turns in a minute

Built in: `m km cm mm um ft`, `kg g lb`, `s ms us ns min h`, `A mA`, `V mV`,
`W mW kW`, `J kJ Wh`, `N kN lbf`, `K`, `Hz kHz MHz`, `rad deg rev`, `rpm`,
`Pa kPa bar`, `ohm`. More with `unit inch = 2.54cm`.

## Limits

```
type Volume = 0..=11
type Tilt = -30deg..=30deg

let a = Volume.clamp(n)             // the nearest value inside
let b = Volume.check(n) else 0      // `check` gives `Volume?`
```

A constant is checked when you build. A value that is only known later has to go
through `clamp` or `check`. A `Volume` can be used wherever an `int` can. A
constant that misses a limit by the last digit of a `float` only, as `10cm + 20cm`
does with `30cm`, is that limit.

A `let` that is one of a few fixed values is checked like a constant:

```
let v = if up { 0.5m/s } else { -0.5m/s }
belt(v)                             // both fit `Speed`, so nothing to clamp
```

What is worked out from a value with limits is a plain value again, `v * 0.5`
as much as `v + step`, and goes back through `clamp` or `check`. `min` and
`max` of two values that have limits keep them. A list of them stays one: a
`[Volume]` is no `[int]`, so a function that takes the list says `[Volume]`.

## Settings

```
type Speed = -0.3rad/s..=0.3rad/s

setting speed: Speed = 0.2rad/s
setting other = "192.168.1.20"
setting rounds = 3
setting dry = false
```

A setting is a value that the program is started with. It stands outside the
functions and is used like a constant. What is written there is its value when
nothing else is said, so it has to be a plain value: a number, a measurement, a
`bool` or a text.

```sh
./arm speed=0.1rad/s rounds=5
dyno run arm.dy hw.c -- speed=10deg/s dry=true
```

A value is written the way it is in a program, with its unit, and any unit for
the same thing will do. A text is everything after the `=`. A value that
doesn't fit is refused before anything runs, and the program says why and ends
with 2: a unit that is missing or measures something else, a value outside its
`type`, a word where a number belongs. A name that the program doesn't have
gets the list of the ones it has:

```
$ ./arm sped=1
`sped` is not a setting of this program. It has these, each with what it is when nothing is said:
  speed=0.2rad/s
  other=192.168.1.20
  rounds=3
  dry=false
```

A library, a ROS 2 node and a program for a simulator take their settings in
their own way, which their parts of this page say. In a test `given speed =
0.1rad/s` gives one, and a recording keeps what its run was started with.

## Frames, points and vectors

A robot has several sets of axes: its base, each camera, the hand, the room. A
number that is right in one of them is wrong in another, and nothing in the
number says so. Give them names, and Dyno keeps them apart:

```
frame Base
frame Camera

let hand = Base.point(30cm, 0cm, 20cm)          // a place: a `point in Base`
let push = Base.vec(10cm/s, 0cm/s, 0cm/s)       // a direction with a size: a `m/s in Base`
```

- A point is a place. A vector is a move, a speed or a force, with its unit.
  `b - a` is the vector from point `a` to point `b`, and a point plus a vector
  of lengths is a point again. Two points can't be added.
- Vectors work like measurements: `+` and `-` need the same unit, `v * 2s`
  turns a speed into a move, `-v` points the other way. `v.length` is how long
  it is. `a.dot(b)` and `a.cross(b)` multiply two of them, and the units with
  them.
- Both sides of `+`, `-` and `==` have to be in the same frame, and a function
  that takes a `point in Base` takes no other. Anything else doesn't build.
- `p.x`, `p.y` and `p.z` are plain measurements, and from there on nothing
  knows the frame. Work with points and vectors, and take a number out last.
- There are always three numbers. A robot on a floor leaves `z` at zero.

The way from one frame to another is a value too. Make it from where one frame
sits on the other: where its origin is, and then how it is turned, as roll,
pitch and yaw. This is what a robot description (URDF) calls `xyz` and `rpy`.

```
// 10 cm in front of the base and 30 cm up, tilted 20 degrees down
const CAMERA = Camera.on(Base, 10cm, 0cm, 30cm, 0deg, 20deg, 0deg)     // a `Camera to Base`

sensor fn seen() -> point in Camera? fresh 100ms

fn target() -> point in Base? {
    let p = seen() else { return none }
    some(CAMERA.apply(p))
}
```

- `way.apply(x)` takes a point or a vector from the first frame to the second.
  A point is turned and shifted. A vector is only turned, so a speed keeps its
  size. Which of the two it is comes from the type, not from you.
- `a.then(b)` is one way after the other: a `Hand to Arm` then an `Arm to Base`
  is a `Hand to Base`. `way.back()` is the way back.
- Roll is a turn about x, pitch about y and yaw about z. They are done in that
  order, about the axes of the frame it sits on. With x forward and z up, a
  camera with a pitch of `20deg` looks down.
- Leave the angles out for a frame that isn't turned: `Camera.on(Base, 10cm, 0cm, 30cm)`.
- A turn can also be the four numbers x, y, z and w, without units:
  `Camera.on(Base, 10cm, 0cm, 30cm, 0.0, 0.174, 0.0, 0.985)`. Together they have
  to be 1 long. Four fixed numbers that are not don't build, and others panic.
- A joint is a way that changes. Make it from the reading each time:
  `Arm.on(Base, 0cm, 0cm, 40cm, 0deg, 0deg, shoulder_angle)`.
- A way that somebody else works out is a sensor like any other, and it gets
  old like any other:

  ```
  sensor fn mount() -> Camera to Base? fresh 50ms

  fn target() -> point in Base? {
      let way = mount() else { return none }      // nobody said where the camera is, or not lately
      some(way.apply(seen() else { return none }))
  }
  ```

  After 50 ms without a new one `mount()` is `none`, so a place that was worked
  out with an old way is never used: there is no way to `apply`.

`reach.dy` in the examples is a hand that comes down on what a camera sees.

## Motors and sensors

A program reaches the robot through functions written in C. Declare them before
anything else, with everything that has to be true for them. Dyno doesn't build
until that is filled in, and then takes care of it everywhere in the program.

```
type Power = 0..=100

sensor fn lid_closed() -> bool
sensor fn water_level() -> cm? fresh 500ms

motor fn set_pump(power: Power)
    when power == 0 || (lid_closed() && water_level() > 5cm)
    off 0
```

- The value of a motor has a range type. That is how far it may ever go.
- `when` is the rule for running it. A motor with no rule still says so, with
  `when true`: without a `when` line it doesn't build. The rule can use
  the new value and any sensor. If it doesn't hold, the motor gets its `off`
  value instead, and the call gives `false`. The rule is also looked at every few
  milliseconds as long as the motor is on, whatever the program is doing, so the
  motor stops by itself when the lid opens. Allow the values that are always safe, such as 0 or
  moving away, as `power == 0 ||` does here.
- The answer of a motor can't be dropped. `set_pump(60)` on a line of its own
  doesn't build: after a no the program would go on as if the pump ran. Use the
  answer, as in `if !set_pump(60) { ... }` or `assert set_pump(60)`, give it
  back as the last line of a function, or write `let _ = set_pump(60)` where a
  no doesn't matter, such as a loop that asks again in its next round. The
  `off` value needs none of that, `set_pump(0)` is fine by itself, and neither
  does a motor whose only rule is `when true`.
- A rule only asks. It can use the new value, sensors, `sent(...)` and
  functions that do no more than that. One that runs a motor, calls an
  `extern fn`, waits or prints doesn't build, also when that is a few calls
  away.
- In a rule, a reading that is missing means no: `water_level() > 5cm` doesn't
  hold while there is none. Write `else` only where a missing reading is fine:
  `(water_level() else 100cm) > 5cm`.
- `off` is the safe value. The motor also gets it when the program ends, fails or
  crashes, in the order in which the motors are declared. Write a plain value
  such as `0` or `0m/s`, nothing that has to be worked out.
  It is sent at bad moments, so it has to be safe at any time, and the rule must
  allow it. A lock on a spinning machine is safe when it is shut, not when it is
  open. If you want to leave it open after a normal end, write
  `off true on crash`: the end of `main` then leaves the motor as it is.
- Every signal that ends a program turns the motors off first: Ctrl+C, `kill`,
  a terminal that was closed, a pipe that broke, and the rest. At Ctrl+Z the
  motors get their `off` values, the program stops, and it goes on when it is
  continued. `kill -9`, `kill -STOP` and a power cut can't be caught by any
  program. So a driver or a chip has to turn its motor off by itself when no
  command has come for a while.
- A joint that is told where to go, as most servos are, has no value that is
  safe at any time: `off 0rad` would swing it to zero whenever it is stopped.
  Declare it by its speed, `motor fn turn(v: Speed) ... off 0rad/s`, with a
  sensor for its angle, and let the C side turn the speed into the next place
  to go. Then stopping means staying where it is. `servo.dy` in the examples
  is such a joint.
- `fresh` belongs to a sensor that can miss a reading (`T?`). You get the last
  reading until it is that old, and `none` after that. So `none` means that you
  are blind, and there is no need to remember old readings yourself. The time
  has to be longer than zero.
- A rule sees a reading that may be as old as `fresh` says, and the robot went
  on moving in that time. Leave that much room in the rule: a joint that turns
  1 rad/s with `fresh 200ms` may be 0.2 rad further than its last reading, so
  stop it 0.2 rad before the end.
- A sensor can take values, such as which side it looks at:
  `sensor fn range(side: int) -> cm? fresh 150ms`. Each side has its own last
  reading.

A motor can have several `when` lines. Write one for each rule of the task, and
all of them have to hold:

```
motor fn hoist(v: Speed)
    when v == 0m/s || door_closed()                 // never with the door open
    when v <= 0m/s || height() < 3m                 // never up past the top
    when v >= 0m/s || height() > 0m                 // never down past the floor
    off 0m/s
```

Put every limit and every "never" of the task into these declarations, and the
order of steps and the timing into the program. A rule that needs a memory, such
as "too hot for more than 2 seconds" or "stay off until it was reset", belongs in
the program or in a `machine`.

`sent(set_pump)` is the last value a motor got: what the program sent, or the
`off` value if the rule refused or stopped it. Before anything was sent it is the
`off` value too. Its type is the motor's own, `Power` here. A program can ask it
as well. A loop that sends its motor a value in every round doesn't hear of a
stop between two rounds, because the next call turns the motor on again:
`if sent(set_pump) == 0 { ... }` before that call tells it. Not in the first
round, where nothing was sent yet: make the first call before the loop, or keep
a `var` that says the motor was on. A rule can use `sent` to look at another
motor, also one that is declared further down:

```
motor fn set_brake(on: bool) when true off true
motor fn set_speed(v: Speed) when v == 0m/s || !sent(set_brake) off 0m/s
```

`age(water_level)` is how long ago the reading that a `fresh` sensor keeps was
taken, as a time that may be missing: `none` before the first reading. It goes
on counting after the reading has run out, so it also says for how long the
sensor has been quiet:

```
if (age(range_ahead) else 0s) > 300ms {
    slow_down()
}
```

A reading that comes over a network or a slow bus is older than the call that
fetched it. Its C code can say how old (see "The C side"), and then `fresh` and
`age` count from when it was taken. One that is already too old when it comes
is no reading, and one that is older than the reading the sensor keeps is
dropped.

`sent(turn, 200ms)` is what a motor had 200 ms ago, as a value that may be
missing. With a reading that is that old, look at what the joint was told when
the reading was taken, and not at what it is told now:

```
let then = age(angle) else 0s
let told = sent(turn, then) else 0rad/s
```

A motor that is asked like this keeps its last 128 changes with their times.
Before anything was sent it had its `off` value. If the time is further back
than what it keeps, the answer is `none`.

`age` and the time after `sent` are new. They run in the tests and against C
code on a desk, and no robot has been moved with them yet.

A robot with several joints has the same motor and the same sensor several
times. Say it once, with an enum first:

```
enum Joint { Pan, Shoulder, Elbow, Tilt }

sensor fn angle(j: Joint) -> rad? fresh 600ms

motor fn speed(j: Joint, v: Speed)
    when v == 0rad/s || abs(angle(j)) < 1.5rad
    off 0rad/s
```

That is four sensors and four motors, one for each case, and each motor has
the rule with its own joint in it: the elbow stops when the angle of the elbow
is too far round or goes quiet, and the other three go on. Ask for one by its
case, `speed(Joint.Pan, 0.1rad/s)`, or by a value:

```
for j in Joint.all {
    let _ = speed(j, 0rad/s)
}
```

- `sent(speed, Joint.Pan)` is what that one got last, `sent(speed, Joint.Pan,
  200ms)` what it had 200 ms ago, and `age(angle, Joint.Pan)` how old the
  reading of that one is.
- More than one enum can stand first, as in `motor fn wheel(s: Side, e: End,
  v: Speed)`. A group has at most 64.
- Each one is a motor or a sensor like any other, with a name made of the
  group and the case: `speed_pan`, and `angle_left_knee` for a case
  `LeftKnee`. A recording, a ROS 2 topic and a simulator call it by that name.
- In C the group is one function, which is told the number of the case first,
  from 0 in the order of the enum: `void speed(int j, double v)` and `bool
  angle(int j, double *out)`.

A group is new. It runs in the tests and against C code on a desk, and no
robot has been moved with one yet.

If a program is stuck for a tenth of a second while a motor is on, for example in
a C function that doesn't return, Dyno turns the motors off and ends it. So a
function from C has to come back quickly: read a slow camera before you start the
motors, or in a thread of its own. That holds too when the function keeps signals
away from its thread while it works.

C code may set a handler of its own for Ctrl+C or `kill` after the program has
started. Dyno's goes first all the same: the motors get their `off` values, then
that handler runs, and then the program ends. If C code keeps these signals away
from the thread of the program and never lets them in again, Dyno lets them in
at its next look at the rules while a motor is on. What C code does with any
other signal after the start, such as a handler for a timer, stays as it is.
Motors and sensors can't be used in a `parallel for`.

`extern fn` declares any other function from C, without these rules. It has to
be C code that is given after the program: a name that only the system has, such
as `_exit`, doesn't build. The math of the C library is the exception, `pow`,
`fmod`, `hypot` and the like need no file. This is looked at where dyno links
the program, on Linux and macOS. A library, a ROS 2 package and the code for a
chip are linked somewhere else, and there it is not.

## The C side

Every `motor fn`, `sensor fn` and `extern fn` is one C function with the same
name. Put the C file after the program: `dyno run tank.dy tank.c`.
`dyno hw tank.dy` writes `tank_hw.c` to start from, with every function in it.
As it is, a motor prints what it gets and a sensor with `T?` has no reading, so a
rule that asks one keeps its motor off. A sensor that always answers ends the
program until you have written it. A file that is there already is left alone.

| in Dyno | in C |
|---|---|
| `int`, and a range of whole numbers | `int64_t` |
| `i8` to `i64`, `u8` to `u64` | `int8_t` to `uint64_t` |
| `float`, and every measurement | `double` |
| `f32` | `float` |
| `bool` | `bool` |
| `-> T?` | `bool name(..., T *out)`, and `false` means no reading |
| a point, and a vector | `const double p[3]`, and `double out[3]` when it comes back |
| the way from one frame to another | `const double way[7]`, and `double out[7]` when it comes back |
| the case of a group, as the `j` of `motor fn speed(j: Joint, v: Speed)` | `int`, the number of the case from 0 |

A measurement reaches C as a plain number in metres, kilograms, seconds, amperes,
kelvin and radians: `25cm` is `0.25`, `30deg` is `0.5236`, `60rpm` is `6.283`
radians a second. If the driver wants degrees or millimetres, change it in C.
A point or a vector is three of these, x, y and z: `bool seen(double out[3])`
for `sensor fn seen() -> point in Camera?`. A `Camera to Base` is seven: where the
camera is on the base, x, y and z, and then how it is turned, as the four numbers
x, y, z and w that ROS and most libraries use. Four numbers that are not 1 long
together are no turn. From a sensor that is no reading, which is what a message
that nobody filled in comes to, and from an `extern fn` it is a panic. A motor
takes one number.

```
#include <stdbool.h>
#include <stdint.h>

void set_pump(int64_t power) { ... }        // motor fn set_pump(power: Power)
bool lid_closed(void) { ... }               // sensor fn lid_closed() -> bool
bool water_level(double *out) { ... }       // sensor fn water_level() -> cm? fresh 500ms
```

A sensor with `fresh` says `true` only for a reading that is new since the last
call, and `false` when nothing new came. Dyno keeps the last one for as long as
`fresh` says. A C function that hands out its stored value again and again makes
a dead sensor look alive, and the motors stay on.

These functions are called often, every few milliseconds while a motor is on, so
they have to answer at once. When a reading takes long to get, as over a network,
fetch it on a thread of your own in C, and let the sensor function give each new
reading once and `false` in between. `fresh` covers the time between two readings.

Such a reading is not from the moment of the call. Say how old it is before you
give it, in seconds, and `fresh` counts from then:

```c
void dyno_taken(double seconds_ago);

bool water_level(double *out) {
    if (!link_has_new()) return false;
    *out = link_value();
    dyno_taken(now_seconds() - link_stamp());    // when the device measured it
    return true;
}
```

Without the call a reading is as old as the call that fetched it. In a library
the name has the library's in front, as its header says: `gripper_dyno_taken`.

For some bus servos this side is already written. The `drivers` folder has
`sts.c` for Feetech STS servos, `dxl.c` for Dynamixel servos with Protocol 2.0
and `lx.c` for Hiwonder servos, and with them a motor or a sensor is one line
of C. `arm2` in the examples is an arm that uses one. The drivers are written
from the makers' documents and tried against a stand-in that speaks the
protocols. They have not run on a real servo.

## A library for C and C++

A program that has its `main` in C or C++ can use Dyno for the part that has to
be right. `export fn` marks what it may call:

```
type Force = 0N..=4N

sensor fn guard_closed() -> bool
sensor fn finger_force() -> N? fresh 50ms

motor fn squeeze(force: Force)
    when force == 0N || guard_closed()
    when force == 0N || finger_force() < 5N
    off 0N

export fn hold(force: N) -> bool {
    squeeze(Force.clamp(force))
}

export fn felt() -> N? {
    finger_force()
}
```

`dyno lib gripper.dy` writes `gripper.h` and `libgripper.a`, and the program
links it like any library: `c++ main.cpp -L. -lgripper`. The header has what it
can call, with the name of the library in front and the unit of every
measurement, and the motors and sensors that it has to bring:

```
bool gripper_hold(double force /* N */);
bool gripper_felt(double *out /* N */);

void dyno_look(void);
void dyno_stop(void);

bool guard_closed(void);
bool finger_force(double *out /* N */);
void squeeze(double force /* N */);
```

- An exported function takes and gives back what the table above has. It can't
  take a range type, because C can't promise that a number is inside it. Take
  the plain type, and use `clamp` or `check`.
- In C its name starts with the name of the library: `hold` is `gripper_hold`.
  So leave that name out of the function's own.
- A point or a vector goes in and out as three numbers, as in the table: `export
  fn on_base(seen: point in Camera) -> point in Base` is `void
  arm_on_base(const double seen[3], double out[3])`. In Python it takes a tuple or
  a list of three and gives a tuple. The way from one frame to another doesn't
  cross here yet: take its numbers and make it inside.
- Call the library from one thread.
- Every call looks at the rules of the motors. While a motor is on, which is
  when it has another value than its `off` value, call at least every 50 ms,
  with `dyno_look()` if there is nothing to ask. When no call comes for a tenth
  of a second, the motors get their `off` values and the process is ended, as a
  program that is stuck.
- The motors also get their `off` values when the process crashes or exits, and
  after a panic in the library. `dyno_stop()` is the normal end. After it a motor
  answers `false`. `dyno_failed()` is for a program that failed and has things
  to do before it leaves: the motors are off as after a crash.
- At Ctrl+C the motors get their `off` values first. If your program has a
  handler of its own for the signal, that handler runs right after, also one
  that it sets after the first call into the library. The thread that calls the
  library may keep signals away from itself: then another thread turns the
  motors off, about 20 ms later. Of the other signals that end a program, the
  library takes those that your program has done nothing with.
- A program can have two Dyno libraries. Each has its own motors and wants
  its own calls, so say which one: `gripper_dyno_look()`, `gripper_dyno_stop()`.
  When one of them is stopped as stuck, the motors of the other go off too.
  On Windows they don't yet.
- A `setting` is a function in the header, `const char *gripper_dyno_set_reach(double
  reach /* m */)`. It gives back NULL, or says why the value can't be taken.
  Call it before anything else of the library. A text has to stay where it is.
- The tests stay in the same file and need no C: `dyno test gripper.dy`.

For Python, or anything else that loads a library when it runs,
`dyno lib gripper.dy hw.c --python` builds a shared library (`libgripper.so`,
`libgripper.dylib` or `gripper.dll`) and `gripper.py`. Such a library has to be
complete, so the C file with the motors and sensors comes after the program.
`--shared` builds it without the Python file.

```
import gripper

if gripper.hold(2.5):              # newtons
    ...
gripper.dyno_look()                # at least every 50 ms while a motor is on
force = gripper.felt()             # None when there is no reading
gripper.dyno_stop()
```

A measurement is a plain number there too, in the units of the table above.
The settings go in by name, `gripper.dyno_set(reach=0.3)`, and a value that the
program doesn't take raises `ValueError`. Something slow, such as a model that takes longer than 50 ms to answer, runs on
a thread of its own, and the calls to the library stay on one thread.

## A ROS 2 node

```sh
dyno ros2 base.dy -o ws/src/base    # a package: colcon build, then ros2 run base base_node
```

`dyno ros2` writes a ROS 2 package with the program as a node. The package is C
and C++ and builds with colcon alone, also on a robot that has no `dyno`. Every
sensor, every motor and every exported function is a topic with its own name,
and `ros2 run ... --ros-args -r range_ahead:=/scan/front` gives one another
name.

| in the program | topic | message |
|---|---|---|
| `sensor fn range_ahead() -> m? fresh 300ms` | in | std_msgs/Float64 |
| `sensor fn seen() -> point in Camera? fresh 200ms` | in | geometry_msgs/Point, a vector is a Vector3 |
| `sensor fn mount() -> Camera to Base? fresh 200ms` | in | geometry_msgs/Transform |
| `motor fn drive(v: Speed)` | out | std_msgs/Float64 |
| `export fn go(v: m/s) -> bool` | in, each message is a call | std_msgs/Float64 |
| `export fn stop()` | in | std_msgs/Empty |

A whole number travels as Int64 and a `bool` as Bool. A measurement is in the
units of the table in "The C side". Each one of a group is a topic of its
own: `speed_pan`, `speed_shoulder`, `angle_pan`.

- A sensor gives `T?`, because a topic can be quiet. With `fresh` each message
  is one reading, so a topic that has gone quiet is a missing reading after
  that time, and a rule that asks the sensor stops its motor. A reading is as
  old as its message has waited in the node for the program to ask. The time
  a message took to get there is not known: these messages carry no stamp.
- The node runs `main` if the program has one. Then the program is whole: it
  asks its sensors, also for what it should do, and a command that nobody
  repeats goes stale like any reading. Without `main` the node calls an
  `export fn` when a message comes on its topic, with the newest message if
  several came within 10 ms, and looks at the rules in between. It is one or
  the other.
- An `export fn` takes one value or none, and gives back nothing or a `bool`.
  A `false` is a warning in the log of the node.
- A motor's topic gets a message with every call of the motor, at most one in
  5 ms, and its `off`
  value when a rule stops it, at Ctrl+C, at `kill`, when its terminal closes,
  when `main` comes back, and when the program is stuck, panics or crashes: the
  node sends that last value before the process ends. Somebody who starts to
  listen later is told what the motor has now.
- If the process is killed outright (`kill -9`), paused with Ctrl+Z, or the
  computer dies, no message says so.
  Whatever listens to a motor's topic needs a time limit of its own.
- C code for an `extern fn` goes after the program, `dyno ros2 arm.dy arm.c`,
  and is built with the package. A file that it includes by a path from its
  own folder, as in `#include "parts/arm.h"`, comes along. `package.xml` is
  written once and is yours after that. Everything else is written again each
  time.
- Every `setting` is a parameter of the node: `ros2 run base base_node
  --ros-args -p pace:=0.35`. A measurement is a number in the units of that
  table, so `pace` is in metres a second there. With a value that the program
  doesn't take the node says why and ends with 2, before it listens to
  anything. A parameter is read once, when the node starts.
- Time is the clock of the computer, not ROS time: a simulation that runs
  slower or faster is not followed.

A robot that already runs ROS 2 has its own messages: one `Twist` for the
speed and the turn of its base, one `JointState` for all of its joints. A
`topic` line under a motor or a sensor says which message it is in, and where:

```
sensor fn range_ahead() -> m? fresh 300ms
    topic "scan/front" sensor_msgs/Range.range stamped

motor fn drive(v: Speed)
    when v <= 0m/s || range_ahead() > 0.5m
    off 0m/s
    topic "cmd_vel" geometry_msgs/Twist.linear.x

motor fn turn(w: Turn)
    when w == 0rad/s || range_ahead() > 0.2m
    off 0rad/s
    topic "cmd_vel" geometry_msgs/Twist.angular.z

enum Joint { Pan, Tilt }

sensor fn angle(j: Joint) -> rad? fresh 300ms
    topic "joint_states" sensor_msgs/JointState.position[j]
```

- After the name of the topic come the package and the message, and then the
  way to the field: `linear.x`, `ranges[0]`, `pose.pose.position.x`. The
  field is a number or a `bool`. Any message can stand there, also one of your
  own packages: the node is C++ that reads or writes that field, and a field
  that the message doesn't have shows when colcon builds the package.
- Motors that name the same topic are in one message. It goes out when one of
  them has changed, with what each of them has now. The field of a motor that
  the program has sent nothing yet is 0.
- Sensors that name the same topic read the same message, each its own field.
- `[2]` is a place in a list. `[j]`, with the name that says which one of a
  group this is, gives each one its place in the order of the enum. A list
  that motors write is as long as the furthest place in it.
- In a `sensor_msgs/JointState` the joints have names. A sensor of a group
  looks for its joint by the name of its case in small letters, `left_knee`
  for `LeftKnee`, wherever that is in the message. It takes its place in the
  enum only when the message names nothing. Motors of a group write the names.
- `stamped` is for a message with a header. For a sensor the stamp is the
  moment the reading was taken, and `fresh` and `age` count from then. If the
  stamp is up to 100 ms ahead of the node's clock, the reading starts at age
  zero. Further ahead, the node ignores the reading and warns once per sensor.
  A zero or invalid stamp, or one no later than the last accepted stamp, gives
  no new reading even after the last one runs out. A reading already taken goes
  on ageing even if the ROS clock stops. For motors the node writes the time
  into the stamp.
- The line changes nothing anywhere else. In C, in a library, in a simulator
  and in a test the motor and the sensor are what they were.

`topic` lines are new. They are tried in ROS 2 Humble and Jazzy on Linux,
against a script that plays the other side, and in Humble with a TurtleBot3
that Gazebo plays: `examples/turtlebot3` reads three rays of its `LaserScan`
and writes its `Twist`. No real robot has run with them yet.

`examples/ros2` is a package made this way, with a test that plays the topics
around it. It is tried in ROS 2 Humble and Jazzy, on Linux. On a real robot a
node made this way has moved the four joints of an arm, with ROS 2 Humble:
`arm.dy` in `examples/pincer1`.

A topic is quiet when a node starts. So the node lets `main` start only when
every topic that a sensor reads has brought a first message, or after 5 s.
The parameter `wait_for_topics` changes that time: `--ros-args -p
wait_for_topics:=20.0`, and `0.0` for no wait. If a topic is still quiet then,
the node says which one, and the program starts without it. The arm in
`examples/pincer1` ran before the node did this, and waits by itself in
`readings_came`.

If you write a node by hand around a `dyno lib` library instead, give the
library a thread of its own and leave the thread that spins to ROS. On a real
robot a single call into ROS took 300 ms now and then, and on one thread that
is a library that nobody called for longer than a tenth of a second. Let a
motor function only keep its value, and publish it from the thread that spins:
at Ctrl+C the library calls it from a signal handler. Let a sensor function
give each message of its topic once. `examples/pincer1` has such a node on a
real robot, with what was measured there.

## Against a simulator

```sh
dyno sim lift.dy        # writes lift.py and liblift.so, liblift.dylib or lift.dll
```

`dyno sim` builds a program so that it runs against a simulator before it runs
a robot. Its motors, its sensors and its clock are Python functions, so it
needs no C file, and it is the file that `dyno run lift.dy lift.c` builds for
the robot: nothing in it knows about the simulator. With MuJoCo:

```python
import mujoco
import lift                              # made by `dyno sim lift.dy`

model = mujoco.MjModel.from_xml_path("lift.xml")
data = mujoco.MjData(model)

def wait(seconds):                       # the program waits, so the world moves on
    until = data.time + seconds
    while data.time < until:
        mujoco.mj_step(model, data)

lift.time(now=lambda: data.time, sleep=wait)
lift.sensor("height", lambda: data.qpos[0])         # metres, and None is no reading
lift.sensor("guard_closed", lambda: True)
lift.sensor("asked", lambda: 0.6 if data.time < 4 else None)
lift.motor("lift", lambda v: data.ctrl.__setitem__(0, v))    # m/s
lift.main()                              # runs `main`, and comes back when it does
```

- A number crosses in the units of the table in "The C side". A sensor's
  function gives its reading, or `None` when it has none. A point or a vector
  is three numbers, and a `Camera to Base` is seven. A sensor that is asked
  with values gets them. A motor's function gets every value of the motor, its
  `off` value too.
- Every number that a sensor's function gives is a new reading. For a camera
  with thirty pictures a second, give `None` in between, and `fresh` covers the
  time from one picture to the next.
- The first call into the program wants the clock and every sensor and motor
  that the program declares. What is missing is an error in Python that names
  it: `the program has no function for these yet: lift.motor("lift", ...)`. A
  name that the program doesn't have is an error with the names it has.
- The rules of the motors are the ones of the robot, from the same code. A rule
  that refuses answers `false`. A rule that stops a motor gives its function
  the `off` value, at the next look, and with a motor on the rules are looked
  at every 5 ms, also in the middle of a wait.
- `lift.main()` runs `main`, once. An `export fn` is called as in a library
  for Python, with `lift.dyno_look()` and `lift.dyno_stop()`. Call all of it
  from one thread. A function that you gave can't call back into the program.
- C code for an `extern fn` goes after the program: `dyno sim arm.dy arm.c`.
- The tests are as before and need no simulator: `dyno test lift.dy`.

Time is the simulator's. `now()`, `sleep`, `every`, `within` and `fresh` go by
the `now` that you gave, and while the program is at work the simulator only
runs inside your `sleep`. It may come back early, after one step, and is asked
again until the time is over. If the clock has not moved when it comes back,
that is an error and not a loop without end. The clock of the computer is never
asked: a step that takes a second to work out is still 2 ms long.

Rounding leaves a rest now and then, and then the wait that your `sleep` gets
is a billionth of a second. A simulator that takes a whole step for it runs
ahead of the program, and with steps of 5 ms a round of 20 ms becomes one of
25. So with long steps give the program a clock that takes every wait as it
is, and let the simulator follow:

```python
clock = 0.0

def wait(seconds):
    global clock
    clock += seconds
    while data.time < clock - 1e-6:
        mujoco.mj_step(model, data)

lift.time(now=lambda: clock, sleep=wait)
```

On a robot a program is stuck when it doesn't come round to the rules of its
motors for a tenth of a second, and it is ended. Here that tenth of a second
is counted on the simulator's clock, and it can pass in two places with a
motor on: in one `sleep` that lets the simulator run for longer than that,
and between two calls from Python into a program without `main`. Both raise
`lift.Stuck`. A slow computer never does. What a robot would catch and this
doesn't is a function of yours that never comes back: no time of the
simulator passes in it.

What stops the program doesn't end Python:

- After a panic every motor gets its `off` value, and then the call that
  Python made raises `lift.Panic` with the place and the message. A `main`
  that gives back an error does the same.
- What one of your functions raises stops the program where it is. Every
  motor gets its `off` value, and then the same exception comes out of the
  call into the program. If a motor's function raises while it gets its `off`
  value, the other motors still get theirs.
- Ctrl+C is Python's `KeyboardInterrupt`, in the next function of yours that
  the program calls, so it takes the same way. The module takes no signals
  itself.
- After any of these the program is over, and every later call says so. A
  program runs once in one Python, and a simulator that is set back to its
  start takes the clock back, which is a panic. Start Python again for the
  next run.
- When Python ends with a motor on, the motors get their `off` values on its
  way out. `kill`, or a crash inside C code, ends Python as it would without
  Dyno, and nothing is called.

The settings of a program are given by name, before `main` or an exported
function is called: `lift.dyno_set(pace=0.1)` for a `setting pace`. A value
that the program doesn't take raises `ValueError`.

A `parallel for` takes its turns one after the other here, as on a
microcontroller. A recording is of a run on the computer's clock, so
`dyno sim` takes no `--record`.

The module is Python and `ctypes`, and nothing in it knows MuJoCo: any
simulator with a clock and a step that Python can call should fit, and only
MuJoCo was tried. `examples/mujoco` has `lift.dy` and the model. There the
rules stop the drive at the top and when the guard opens, and asserts look at
every step of the run. It follows the simulator's clock and not real time: to
watch a run at the speed of the world, wait in your `sleep`.

This part is new. The example runs on Linux and on Windows after every push,
with Python 3.12 and the MuJoCo that pip installs, 4.2.0 when this was
written, and it ran on a Mac. No real robot was driven by a program that ran
here first.

## On a microcontroller

`dyno mcu arm.dy` writes `arm.c` and `arm.h`: C code that needs no operating
system. A file with one of these names that `dyno` did not make is left alone,
and the command says so. Build `arm.c` with your firmware, next to the C functions of the motors
and sensors. `arm_main()` runs `main`, and every `export fn` can be called as
in a library. A `setting` has its function as in a library too:
`arm_dyno_set_speed(0.1)`, before `arm_main()`. Give the C compiler `-fwrapv -fno-strict-aliasing` for `arm.c`,
which the code counts on, and `-ffp-contract=off` to get the same floats on
the chip as in the tests.

The firmware has four functions for the program, and calls two:

```
double dyno_now(void);                      // seconds since the chip started
void dyno_sleep(double seconds);            // wait that long
void dyno_write(const char *text, int n);   // `print` and messages, to a serial port
void dyno_halt(void);                       // the program failed, the motors are off

void dyno_tick(void);                       // from a timer interrupt, every millisecond or so
void dyno_stack(void *lowest);              // once, before the program: where the stack ends
```

```
#include "arm.h"

int main(void) {
    start_timer();                 // its interrupt calls dyno_tick()
    dyno_stack(&__StackLimit);     // a name from the linker script
    arm_main();
    for (;;) {}
}
```

- `dyno_tick` does the work of the thread that watches the motors on a
  computer. With it, a program that is stuck for a tenth of a second while a
  motor is on gets its motors turned off from inside the interrupt, and then
  `dyno_halt` is called. So a motor function has to be safe to call there, and
  one that gets stuck there too keeps the chip, with the other motors off. The
  watchdog timer of the chip is the way out of that.
- Without `dyno_tick` the rules are still looked at in every loop, but nothing
  notices a program that is stuck.
- `dyno_now` has to count on for as long as the program runs. A counter of
  microseconds in 32 bits starts again from zero after 71.6 minutes: count how
  often it did, and add that, so the time never goes back. If it does go back
  by more than a millisecond or gives a non-finite time, the program stops
  with a panic and the motors are off. A clock that stands still looks like a
  very short moment, and nothing notices that. No wait ends, and a reading
  stays fresh.
- After a panic the motors get their `off` values, then the message goes to
  `dyno_write`, then `dyno_halt` is called. It must not come back: blink a
  light, or restart the chip.
- With `dyno_stack`, a function that never stops calling itself ends with a
  panic. Without it the stack runs full, as in C. The program keeps a kilobyte
  above that address free for turning the motors off. If your motor functions
  need more stack than that, name a higher address.
- There is one thread, so a `parallel for` takes its turns one after the other.
- There are no files, there is no network, and `serial_open` is not there. A
  program that calls `read_file`, `tcp_connect` or one of the others doesn't
  build for a chip, and the error names the call. The port of a chip is
  reached through your own C functions. `split`, `to_int` and the other
  helpers of a text are there.
- Numbers are as wide as on a computer: an `int` has 64 bits and a measurement
  is a `double`. A small chip works those out in software, which is slow.
- A list or a text that grows uses `malloc`. Apart from that the code takes
  only `memcpy` and its kind and `math.h` from the C library, and no `printf`.
- The tests need no chip: `dyno test arm.dy` runs on your computer as before.

This part is new. The test programs give the same results as microcontroller
code on a Cortex-M3 that QEMU plays, after every push. It has not run on a real
chip yet.

## Choices and loops

```
if a > 3 { ... } else if a == 0 { ... } else { ... }
let size = if a > 3 { "big" } else { "small" }

while a > 0 { a -= 1 }
for i in 0..10 { ... }              // 0 to 9, `0..=10` includes 10
for x in list { ... }
for mut x in list { x += 1 }        // changes the items
```

`&&`, `||` and `!` work on `bool`. `break` and `continue` do what you expect.
A block gives back its last line. Inside a loop its list can be read but not
changed. In `for mut x in list` an item can't go into a call together with the
list it is in, as in `f(mut x, list)`: pass `list.copy()`. And where the items
own memory, as a `str` or a list does, the list can't be used at all in there:
the loop has it.

## Time

```
sleep(20ms)
let start = now()                   // a time in `s`

every 10ms { ... }                  // now, and then every 10 ms. Leave with `break`

within 2s {
    every 10ms {
        if arrived() { break }
    }
} else {
    print("too late")               // time ran out, the block was left
}
```

`within` always needs its `else`. When the block ends in time, the `else` is
skipped and the program goes on after it. Time is looked at in every round of a
loop, in every `sleep` and `every`, and once more when the block ends. C code
can't be cut short, but when it comes back after the limit the block was not in
time, and the `else` runs. A function that can loop forever can't be called
inside `within`. A limit or a `sleep` that is not a number, such as
`0.0 / 0.0 * 1s`, is a panic.

`break` and `return` work inside both. A `within` can also be the value itself:
`let found = within 2s { search() } else { false }`.

Loops with different periods go into one `together`:

```
together {
    every 1ms { hold_balance() }
    every 20ms { plan_step() }
    every 1s { report() }
}
```

They take turns on one thread: the one that is due first runs, and no two run at
the same moment, so they can share variables. A round that takes long makes the
others late, and a round that was missed isn't made up. `break` leaves all of
them.

A loop that has to keep its time says `steady`:

```
every 1ms steady {
    let lean = tilt() else { continue }
    if !balance(Torque.clamp(lean * gain)) { break }
}
```

A `steady` round doesn't build if it, or anything it calls, can take a time
nobody knows:

- it can't wait: no `sleep`, no `print`, no `parallel for`
- it can't ask for memory: no new list, no `push`, `reserve` or `.copy()`, no
  text that is put together, no `arena`. A text that is written out, a list
  that is there already and a fixed length such as `[float; 4]` are fine
- it has to end: no `while`, no `every` or `together` inside, no function that
  calls itself. A `for` over a range or a list ends

The mistake names the function and the line when it is a few calls away.
`within`, `break`, `continue` and `return` are as everywhere else, and in a
`together` each loop says `steady` for itself. It is a check of what is
written, not a measurement: a round can still be longer than its period, and
what C does behind a sensor, a motor or an `extern fn` is not looked at.

When a round begins is up to the computer. `experiments/timing` measures it:
on a Mac, half of the rounds of a 5 ms loop began 1.7 ms after they were due
and the worst 3.5 ms, and the same loop written by hand in C was as late. On a
Raspberry Pi and on a microcontroller it has not been measured.

## Values that may be missing, and errors

```
fn first(xs: [int]) -> int? {       // an `int`, or `none`
    if xs.len == 0 { return none }
    xs[0]
}

let a = first(xs) else 0            // a value instead
let b = first(xs) else { return }   // or leave
if let c = first(xs) { print(c) } else { print("empty") }
match first(xs) {
    some(c) => print(c)
    none => print("empty")
}
```

`some(x)` and `none` make such a value; a plain `x` is turned into `some(x)` too.

```
fn half(n: int) -> int ! str {      // an `int`, or an error with a text
    if n % 2 != 0 { fail "{n} is odd" }
    n / 2
}
fn quarter(n: int) -> int ! str { half(half(n)?)? }    // `?` passes the error on

let a = half(3) else 0              // a value instead
match half(3) {                     // or a look at the error
    ok(h) => print(h)
    err(why) => print("no half: {why}")
}
```

`panic("...")` stops the program. A function that never stops calling itself
ends the same way, with `called itself too deeply`, before the stack is full.

## Structs, enums and lists

```
struct Joint { angle: deg, speed: deg/s }

fn Joint.step(mut self, dt: s) { self.angle += self.speed * dt }

enum Command { Stop, Turn(deg) }

fn main() {
    var j = Joint { angle: 0deg, speed: 90deg/s }
    j.step(10ms)
    match Command.Turn(5deg) {
        Command.Stop => print("stop")
        Command.Turn(a) => print(a)
    }
    var xs = [1, 2, 3]
    xs.push(4)
    print("{xs.len} {xs[0]} {xs.sum()}")
}
```

A `match` has to handle every case, `_ => ...` takes the rest, and one arm can
take several: `Level.Full | Level.Ok => true`. For an enum
whose cases hold no values, `Joint.all` is a list of every case in the order
they are written. Lists also have
`pop`, `clear`, `swap`, `reserve` and `copy`. `[int; 5]` has a fixed length and
`[0; n]` repeats a value. `map`, `filter` and the other helpers that take a
function are under Functions. `sum` and `dot` on floats add in eight rows side
by side, which is faster. The last digit can differ from a loop that adds one
by one, and is the same on every machine.

An array with a fixed length stands in the function that has it, so it can take
1 MB. More than that is for a list. A value can hold lists of its own type, as a
tree does. One that is nested many thousand deep, such as a chain made link by
link, stops with a panic when the stack is full.

A map keeps a value for each key:

```
fn main() {
    var seen = ["left": 2, "right": 0]
    seen["up"] = 1                      // a new key goes to the end
    seen["left"] += 1                   // the key has to be there
    let n = seen.get("down") else 0     // `get` gives `int?`
    if seen.has("right") { seen.remove("right") }
    for name, count in seen { print("{name}: {count}") }
    print("{seen} {seen.len} {n}")      // ["left": 3, "up": 1] 2 0
}
```

Its type is `[str: int]`. The empty map is `[:]`, and something has to say what
it holds: `var m: [str: int] = [:]`, a parameter or a field. A key is a whole
number, a text, a `bool`, or an enum whose cases hold no values. A `float` or a
measurement is refused, because it seldom comes out the same twice: use the
whole millimetres, `int(round(d / 1mm))`.

- `m[key]` panics when the key is not there, and so does `m[key] += 1`. Ask
  `m.has(key)` first, or use `m.get(key)`, which gives a copy of the value as
  `V?`.
- `m[key] = value` puts the key in, or gives it a new value.
- `m.remove(key)` gives back the value it took out, as `V?`. Maps also have
  `keys`, `clear` and `copy`.
- The keys stay in the order in which they first came in. `print`, `for` and
  `keys()` go in that order, in every run. A key that gets a new value stays
  where it is. One that was taken out and put in again is at the end.
- Two maps are equal when they hold the same pairs, in any order.
- A map can't change while a `for` goes through it. Go through `m.keys()` for
  that, which is a list of its own.
- A map can't be passed to C, so it is neither on a ROS topic nor in a
  recording. In a `steady` round it can be read, and a value that is there can
  change, but `m[key] = value` is refused: a new key can need memory.

## Functions

Arguments are borrowed. A function that changes one says `mut`, and so does the
call: `fill(mut xs)`. A function that keeps one says `own`. Use `.copy()` if you
need a text or a list after giving it away.

Built in: `print panic now sleep abs min max sqrt exp ln floor ceil round`, and
`sin cos tan asin acos atan atan2`. `sin`, `cos` and `tan` take an angle and give
a plain number. `asin`, `acos` and `atan` take a plain number and give an angle.
`atan2(y, x)` takes two values with the same unit and gives an angle. `abs`,
`min` and `max` keep the unit, and `sqrt` of an area is a length:
`sqrt(3m * 3m)` is `3 m`. `read_file`, `tcp_connect`, `serial_open` and the
others that reach outside are under "Files, the network and serial ports", with
what a text can do.

These words can't be names: `fn let var const struct enum type machine test if
else match while for in return break continue true false mut own within every to
assert use unit fail`.

A function can be a value. Its type is written `fn(int, m) -> bool`, and
`fn(int)` when nothing comes back.

```
fn double(x: int) -> int { x * 2 }

fn adder(n: int) -> fn(int) -> int {
    fn(x) { x + n }
}

fn main() {
    let f = double
    let add5 = adder(5)
    let half = fn(x: float) -> float { x / 2.0 }
    print("{f(3)} {add5(1)} {half(3.0)}")

    var xs = [3, 1, 2]
    xs.sort_by(fn(a, b) { a < b })
    print(xs.map(fn(x) { x * 10 }).filter(fn(x) { x > 10 }))
}
```

`fn(x) { x + n }` is a function without a name. Its types come from where it is
used: a parameter, a field, a variable or a result whose type is written. Where
nothing says them, write them: `fn(x: float) -> float { ... }`.

It can use what is around it. It takes its own copy when it is made and keeps
it, so a later change outside doesn't reach it. It can't change that copy
either: give the new value back as the result. A function value borrows its
arguments, so a function with a `mut` or `own` parameter can't be one.

A motor, a sensor, an `extern fn`, an `export fn` and a method are not values by
their name. Wrap the call, which keeps it where every check can see it:
`fn(p) { set_pump(p) }`.

Function values can be passed, returned, and kept in variables, struct fields,
lists, enum values and maps (`[str: fn(int) -> int]`; a function can't be a
key). A field that holds one is called like a method, `task.done(3)`, when the
struct has no method of that name. `.copy()` copies what the function holds.
They can't be compared with `==`, can't go to C or come from it, and a machine
can't hold or use one. Printing one prints its type.

A call through a value may reach every function of that type that is used as a
value somewhere in the program, so the checks take all of them. A motor's rule,
a `steady` round, a `parallel for` and a time limit refuse the call when one of
those functions does what is not allowed there, and the error names the
function and where it became a value. Making one that holds something asks for
memory, so make it before a `steady` loop and call it inside. One made in an
`arena` can't leave the block.

Lists have helpers that take a function. `xs.map(f)` gives a new list of what
`f` gives for each item, and `xs.filter(f)` a new list of the items for which
`f` is true. `xs.any(f)` and `xs.all(f)` give a `bool`. `xs.find(f)` gives the
first item for which `f` is true, or `none`. `xs.sort_by(fn(a, b) { a.x < b.x })`
sorts the list in place, with `a` before `b` where the function says so, and
items that are equal keep their order.

## One function for many types

```
fn first<T>(xs: [T]) -> T? {
    if xs.len == 0 { return none }
    xs[0].copy()
}

fn mid<T>(a: T, b: T) -> T { a + (b - a) * 0.5 }

struct Stack<T> { items: [T] }

fn Stack<T>.push(mut self, own x: T) { self.items.push(x) }

enum Tree<T> { Leaf(T), Node([Tree<T>]) }

fn main() {
    print(first([3cm, 4cm]))            // `T` is a length here
    print(first(["a", "b"]))            // and a text here
    print("{mid(2m, 4m)} {mid(1s, 2s)}")
    var s: Stack<str> = Stack { items: [] }
    s.push("a")
}
```

`T` stands for a type that the call fills in. Nothing is written at the call:
the type comes from the values. Where they don't say it, the place the result
goes to has to: `let x: int? = pick()`.

- The function is checked again for each type it is used with, as if that type
  were written in the place of `T`. So it can use whatever the type has: `+`,
  `<`, a field, a method. `fn step_all<T>(mut xs: [T], dt: s) { for mut x in xs
  { x.step(dt) } }` takes a list of anything that has a `step`. A type that
  doesn't fit is refused at the call, and the mistake names it: `in step_all
  with T = Wheel`.
- So a function that nobody calls is looked at for its spelling only.
- A unit is a type and so is a point in a frame: `mid` above works for metres,
  for seconds and for two points in the same frame, and refuses a metre with a
  second.
- A value that owns memory, such as a text or a list, has to be copied out of a
  list. `xs[0].copy()` is right for every type.
- A struct and an enum take types the same way, `Stack<str>` and `Tree<m>`,
  and their methods are written `fn Stack<T>.push(...)`. The types follow from
  the values, and are written out where there are none yet, as for an empty
  stack.
- By its name such a function is a value only where the type is written:
  `let f: fn(int) -> int = id`. Elsewhere wrap the call: `xs.map(fn(x) { id(x) })`.
- The built program has one copy of the function for each type. One that calls
  itself with a type that grows each time, such as `grow([x])`, doesn't build.

## Files, the network and serial ports

```
fn limit(path: str) -> int ! str {
    for line in read_file(path)?.lines() {      // `read_file` gives `str ! str`
        let parts = line.trim().split(" ")
        if parts.len == 2 && parts[0] == "max" {
            return parts[1].to_int() else 0     // `to_int` gives `int?`
        }
    }
    fail "{path} has no max"
}

fn log(line: str) ! str {                       // gives nothing, or fails
    append_file("log.txt", line + "\n")?
}

fn main() ! str {
    let most = limit("limits.txt")?
    log("at most {most}")?
}
```

A function that gives nothing back and can fail has no arrow:
`fn log(line: str) ! str`. Its call can fail like any other: `log(x)?` passes
the error on, `log(x) else { ... }` handles it, and a call that drops it
doesn't build.

A text is a row of bytes in UTF-8:

- `s.len` counts the bytes, `s[i]` is one of them as a `u8`, `s.slice(a, b)` is
  a new text from byte `a` up to `b`, and `a + b` joins two.
- `s.split(sep)` gives the pieces between each `sep` as a `[str]`:
  `"a,b,,c".split(",")` is `["a", "b", "", "c"]`. A text without the separator
  is one piece, and so is an empty text.
- `s.lines()` gives the lines without their ends. `\n` and `\r\n` both end a
  line, the last line needs no end, and an empty text has no lines.
- `s.trim()` is the text without the spaces, tabs and line ends on both sides.
- `s.starts_with(p)`, `s.ends_with(p)` and `s.contains(p)` give a `bool`.
  `s.find(p)` gives where the first `p` starts, as `int?`.
- `s.to_int()` gives `int?`. It takes digits, with a `+` or a `-` before them.
  A space, a point, `0x10` or a number that doesn't fit an `int` gives `none`.
- `s.to_float()` gives `float?`. It takes `1.5`, `-2`, `.5` and `1e-3`, and
  gives the float nearest to what is written, the same one on every machine
  and in every language the computer is set to. `inf`, `nan`, a space, a comma
  or a number too large for a float gives `none`. A measurement is made from
  it: `(s.to_float() else 0.0) * 1cm`.
- `s.bytes()` gives the bytes as a `[u8]`. `b.text()` turns a `[u8]` into a
  `str?`, which is `none` when the bytes are not UTF-8.

A file is read and written whole. There is nothing to open and nothing to close:

- `read_file(path)` gives what the file holds as `str ! str`. A file that is
  not UTF-8 is an error. `read_bytes(path)` gives any file as `[u8] ! str`.
- `write_file(path, text)` makes the file, or puts the text in the place of
  what it held. `append_file(path, text)` adds to the end, and makes the file
  when it is not there. `write_bytes(path, bytes)` writes a `[u8]`. Each of
  them gives nothing, or fails.
- `file_exists(path)` gives a `bool`, and `false` for a folder.
- A path that doesn't start at the root starts in the folder the program was
  started in. `/` between folders works on Windows too.
- The bytes go to the disk as they are, and come back so. No line end is
  changed, on any system.
- An error is a short text, the same on every system:
  `can't read limits.txt: no such file`, and in the place of the last words
  `not allowed`, `is a folder` or `not text`. A write says
  `can't write out/log.txt: no such folder` when the folder is missing, or
  `not allowed`, `is a folder`, `the disk is full`. Everything else is
  `the read failed` or `the write failed`.
- `write_file` writes into the file itself. A program that is stopped in the
  middle leaves the part it got to.
- A read or a write is one step, and nothing looks at the motors in it. One
  that takes a tenth of a second while a motor is on stops the program as
  stuck, as any long step does: a file of a gigabyte did that here. Read large
  files before a motor starts, and keep what is written in a loop short.
- These six wait for the disk, so a `steady` round refuses them, and so do a
  motor's rule and a `parallel for`: read before the loop, write after it. The
  helpers of a text can stand in all three. Only a `steady` round refuses those
  that make a new text or list: `split`, `lines`, `trim`, `bytes`, `text` and
  `slice`.

A test touches no disk. It says what a file holds, and looks at what the
program wrote:

```
test "the limit comes from the file" {
    given file("limits.txt") = "min 2\nmax 40\n"
    assert (limit("limits.txt") else 0) == 40
    log("started") else panic("no log")
    assert written("log.txt") == "started\n"
    assert !file_exists("other.txt")
}
```

- `given file(path) = ...` takes a `str`, or a `[u8]` for a file that is read
  with `read_bytes`. From that line on the file holds it.
- `written(path)` is what the program wrote to that path in this test, as a
  `str`: all of it after `append_file`, the last text after `write_file`, and
  `""` when nothing was written. Bytes are compared as
  `written("out.bin").bytes() == [1, 2, 3]`.
- A file that the test didn't give is not there: `file_exists` says `false`,
  and reading it fails with `no such file`. Writing always works, and the
  program reads back what it wrote.
- A path is compared letter for letter there: `./a.txt` is not `a.txt`.
- Every test starts with no files and nothing written.

The tests of the compiler read and write real files on Linux, macOS and
Windows, in a built program and inside `dyno`, and both give the same. Not
tried: `not allowed` on Windows, a full disk on any system, and a path of more
than 260 characters on Windows. A file whose name is not UTF-8 can't be named.

The network is UDP and TCP:

```
fn speed(conn: Tcp) -> int ! str {
    conn.send([1, 3, 0, 0, 0, 2])?                  // bytes, or a text
    let got = conn.receive(64, 200ms)?              // `[u8] ! str`: up to 64 bytes
    if got.len < 2 {
        fail "no answer"
    }
    int(got[0]) * 256 + int(got[1])
}

fn main() ! str {
    let conn = tcp_connect("192.168.1.20:502", 1s)? // `Tcp ! str`, after 1 s at most
    print(speed(conn)?)

    let sock = udp_open(9000)?                      // `Udp ! str`
    sock.send("192.168.1.30:9000", "hello")?
    if let p = sock.receive(50ms) {                 // `Packet?`: `none` when nothing came
        print("{p.from} sent {p.data.len} bytes")
    }

    let server = tcp_listen(8080)?                  // `Listener ! str`
    if let caller = server.accept(1s) {             // `Tcp?`
        caller.send("hello\n")?
    }
}
```

- `udp_open(port)` gives a `Udp` that gets the packets for that port. Port `0`
  takes any free one, and `sock.port` says which. `sock.send(address, bytes)`
  sends one packet. `sock.receive(wait)` gives the next one, or `none` when
  none came in that time: `struct Packet { from: str, data: [u8] }`, and
  `p.from` is an address to answer to.
- `tcp_connect(address, wait)` gives a `Tcp`. `conn.send(bytes)` sends all of
  them. `conn.receive(most, wait)` gives what has come, up to `most` bytes and
  never more than 65536: an empty list when nothing came in that time, and an
  error when the other side has closed.
- `tcp_listen(port)` gives a `Listener`, with `server.port`.
  `server.accept(wait)` gives the next caller as a `Tcp`, or `none`.
- `send` takes a `[u8]` or a `str`. A UDP packet holds 65507 bytes at most,
  and a system can take less: macOS as it comes takes 9216. More than that is
  the error `too large`.
- An address is `"host:port"`, and the host is four numbers: `192.168.1.20:502`.
  `tcp_connect` takes a name too, as in `"robot.local:502"`. Looking the name up
  is part of its wait. When the answer doesn't come in that time the error is
  `no answer in time`, and the lookup goes on behind the program until the
  system gives up on it. `sock.send` takes numbers only: a lookup is a wait,
  and `send` has none. There is no IPv6.
- `receive`, `accept` and `tcp_connect` wait, and their last value is the
  longest wait. A call without one doesn't build. `0s` only looks at what is
  there. While one waits the rules of the motors are looked at, as in `sleep`,
  the program doesn't count as stuck, and the wait ends at the limit of a
  `within` around it. What was printed before a wait shows before it. With
  `--host-clock` a wait asks `dyno_sleep` for a millisecond at a time and
  looks at the network in between.
- `send` doesn't wait. When the other side of a connection has stopped reading
  and the system holds all it can, the error is `the other side is not
  reading`. If a part of the bytes went out before that, nothing more can
  follow in order, so every later call on that connection gives `closed`.
- What is sent on a connection goes out at once, small pieces too.
- A `Udp`, a `Tcp` and a `Listener` close by themselves where their variable
  ends. `conn.close()` closes earlier, and `conn` can't be used after it. One
  can be a field of a struct, a result, and a parameter: borrowed as always,
  or `own` to keep it.
- There is one of each. It can't be copied or compared, a function value can't
  take it along, a list or a map can't hold it yet, and it can't go to C.
  Printing one prints `Tcp`.
- An error is a short text, the same on every system:
  `can't connect to 192.168.1.20:502: refused`, and in the place of the last
  word `no answer in time`, `no such host`, `no way there` or `not allowed`.
  `can't open port 9000: taken`, or `not a port`.
  `can't listen on port 8080: taken`.
  `can't send to 192.168.1.30:9000: too large`.
  `can't send: the other side closed` and `can't receive: the other side
  closed`. What a system says in some other way ends in `failed`. Which of
  them a network gives can differ: a port of the computer itself with nothing
  on it says `refused` at once on Linux and macOS, and on Windows only after
  more than a second, so with a wait of 300 ms it is `no answer in time`
  there.
- All of them go through the system, so a `steady` round refuses them, and so
  do a motor's rule and a `parallel for`: receive in the program, keep what
  came, and work with that.
- `tcp_listen` and `udp_open` take the port on every network the computer is
  on. A program that listens and is started again gets its port back at once.

A test opens nothing. A function stands in for what is at an address:

```
test "the speed comes from the pump" {
    given tcp("192.168.1.20:502") = fn(sent: [u8]) -> [u8] { [1, 4] }
    let conn = tcp_connect("192.168.1.20:502", 1s) else panic("no connection")
    assert (speed(conn) else 0) == 260
    assert sent_to("192.168.1.20:502") == [1, 3, 0, 0, 0, 2]
}
```

- `given tcp(address) = fn(sent: [u8]) -> [u8] { ... }` is called with each
  thing the program sends to that address, and what it gives is what the
  program receives next. `given udp(address) = ...` is the same for packets,
  and an empty answer is no packet. The types can be left out: `fn(sent) { [] }`.
- The function is a function value: it can use what stands before it in the
  test, and keeps nothing from one call to the next.
- `sent_to(address)` is every byte the program sent there in this test, in
  order, as a `[u8]`.
- An address that the test gave no stand-in for fails the test where the
  program connects or sends to it. What no network takes is an error in a test
  too: a packet to a name, one of more than 65507 bytes, an address without a
  port.
- `udp_open` and `tcp_listen` always work in a test, and port `0` gets a
  made-up number. Nobody calls a `Listener` there: `accept` waits its time and
  gives `none`. So a test can't try the side of a program that takes callers,
  a packet that nobody asked for, or a connection that fails or closes.
- A wait moves the clock of the test, as `sleep` does: `receive` with nothing
  there takes its whole wait, and the rules of the motors are looked at in it.

The tests of the compiler send and receive over UDP and TCP on the computer
itself, at `127.0.0.1`, in a built program and inside `dyno`, and both give the
same. Inside `dyno` a wait looks every millisecond, so what came in is noticed
up to a millisecond later than in a built program.

Between two computers it was tried on one day: `echo.dy` of the examples on a
Raspberry Pi 5 and `ask.dy` on a laptop, over Wi-Fi, twice. Each time 900
packets of 16, 1200 and 8000 bytes and 300 lines over a connection came back,
none lost and none changed, in 5 to 11 ms in the middle and 100 ms at worst,
and a megabyte went there and back in about a second with every byte right. A
port that nothing listens on was refused. An address that no computer has and
a name that nobody has gave `no answer in time` when their wait of a second
was over, and the Pi was found by its `.local` name. Not tried: a network that
loses packets, a name that takes longer to look up than the wait, a packet to
a broadcast address, and more than a few connections at a time.

A library can use the network inside its functions. The program that links one
on Windows adds `-lws2_32`.

A serial port, on Linux and macOS:

```
fn position(port: Serial, id: int) -> int ! str {
    port.clear()                                    // drops what is waiting to be read
    port.send([255, 255, u8(id), 2, 1])?
    var got: [u8] = []
    while got.len < 6 {
        let part = port.receive(6 - got.len, 20ms)? // `[u8] ! str`, as with a connection
        if part.len == 0 {
            fail "servo {id} is quiet"
        }
        for b in part {
            got.push(b)
        }
    }
    int(got[5])
}

fn main() ! str {
    let port = serial_open("/dev/ttyUSB0", 115200)? // `Serial ! str`
    print(position(port, 1)?)
}
```

- `serial_open(path, speed)` opens the port with 8 bits, no parity, one stop
  bit and no flow control. Every byte goes out and comes in as it is.
- The speed is one of 300, 600, 1200, 2400, 4800, 9600, 19200, 38400, 57600,
  115200, 230400, 460800, 500000, 576000, 921600, 1000000, 1152000, 1500000,
  2000000, 2500000, 3000000, 3500000 and 4000000. Another number doesn't
  build, and one that the program worked out is the error `no such speed`.
  On macOS the number goes to the driver of the port as it is, and the driver
  says whether it has that speed.
- `port.send(bytes)` hands the bytes to the system and comes back before they
  are on the wire. It doesn't wait: when the system has no room for all of
  them the error is `the port is full`, and the bytes it took before that
  still go out.
- `port.receive(most, wait)` gives what has come, up to `most` bytes: an empty
  list when nothing came in that time, and an error when the port is gone. The
  bytes of one message can come in pieces, so a message is put together in a
  loop, as above.
- `port.clear()` drops what has come and was not received yet.
- The wait of a `receive` is like every other: the rules of the motors are
  looked at in it, the program doesn't count as stuck, and a `within` around
  it ends it.
- A `Serial` is like the handles of the network: it closes where its variable
  ends or at `port.close()`, and it can't be copied, compared or kept in a
  list.
- A port that a Dyno program has open can't be opened a second time: the error
  is `in use`. A program of another kind can still open it.
- An error is a short text: `can't open /dev/ttyUSB0: no such port`, and in
  the place of the last words `not allowed`, `in use`, `not a serial port` or
  `no such speed`. `can't send: the port is full`. `can't send: the port is
  gone` and `can't receive: the port is gone` when the device was pulled out.
- A `steady` round, a motor's rule and a `parallel for` refuse all of it.
- Only a built program opens a port, and `dyno run` and `dyno build` build
  one. On Windows a program that opens a serial port doesn't build yet, and
  `dyno build` says so.

In a test a function stands in for the device, as for an address:

```
test "the position comes from the servo" {
    given serial("/dev/ttyUSB0") = fn(sent: [u8]) -> [u8] { [255, 255, sent[2], 2, 0, 40] }
    let port = serial_open("/dev/ttyUSB0", 115200) else panic("no port")
    assert (position(port, 1) else 0) == 40
    assert sent_to("/dev/ttyUSB0") == [255, 255, 1, 2, 1]
}
```

- The function is called with each thing the program sends, and what it gives
  is what the program receives next. `clear` drops what was not received.
- A port that the test gave no stand-in for fails the test where it is opened.
- These tests run inside `dyno` and built, on Windows too.

This was tried with pseudo-terminals on Linux and macOS, and never with a real
device: no byte of it was ever on a wire. A pseudo-terminal takes every speed
and has no cable. So nothing here says that a speed is really set, that an
adapter takes it, what the lines RTS and DTR do when a port is opened, or how
long a system holds bytes for a slow port. `in use` was tried by opening a port
twice from one program. A port with `--host-clock` was not tried.

## Rules that must always hold

A `machine` is a struct that only its own actions can change. The compiler tries
every order of actions and stops if a `never` can become true.

```
machine Airlock {
    inner: bool = false
    outer: bool = false

    on open_inner when !outer { inner = true }
    on open_outer when !inner { outer = true }
    on close {
        inner = false
        outer = false
    }

    never inner && outer
}

fn main() {
    var lock = Airlock()
    lock.open_inner()
    let ok = lock.open_outer()      // false: its `when` doesn't hold, so nothing happened
    print("{lock.inner} {ok}")
}
```

Fields of a machine are `bool`, enums, or whole numbers in a range type. A
function that calls its actions takes it as `mut lock: Airlock`, and the call
says so too: `cycle(mut lock)`. Every action gives a `bool`, `true` also when
it has no `when`. Unlike the answer of a motor it can be dropped, as
`lock.open_inner()` is above: nothing moved when it said no.

The states are found by running the actions the way the program will run
them, with the types they have there. An action that can leave a range, or
work out a number that doesn't fit its type, doesn't build either, and the
mistake shows the shortest way there. To keep that exact:

- a `when`, a `never` and every other value only read. A field or a variable
  gets its new value in a line of its own
- an action uses fields, whole numbers, `bool`, enums, `if`, `match`, `let`,
  `var`, `assert`, `min`, `max`, `abs` and `.clamp`. Calls to functions, loops,
  floats and texts are not followed, and don't build there
- an action can't `return`: `false` always means that its `when` didn't hold
  and nothing happened
- a field can't have the name of a constant

## The rules on one page

`dyno safety pump.dy` reads the declarations of a program and prints what they
say about each motor: its range, its `off` value, every rule, the sensors a
rule asks, and what is left of the rule while one of them has no reading.

```
set_pump(power: Power)  pump.dy:6
    range   0..=100
    off     0, also when the program ends, fails or crashes
    rule    power == 0 || (lid_closed() && water_level() > 5cm)
            asks lid_closed, water_level
            without a reading of water_level: holds only while power == 0

sensors
    lid_closed() -> bool  pump.dy:3
        always answers
        asked for set_pump
    water_level() -> cm?  pump.dy:4
        fresh 500ms
        asked for set_pump

A reading runs out when it is as old as `fresh` says, and a rule that asks it is
then without one. The rules of a motor that is on are looked at every 5 ms.

worth a look
    pump.dy:3  `lid_closed` always answers, so a rule can't tell when it has stopped measuring. With `-> bool?` and `fresh` a reading can run out
```

A reading that is missing ends a rule with a no at the place where it is
asked, so what is left depends on the order: `a() || level() > 5cm` still holds
while `a()` does, and `level() > 5cm || a()` doesn't hold at all. The page says
which it is for each rule and each sensor that can go quiet. Where a rule takes
a value for a missing reading with `else`, asks through a function, or asks
inside an `if` or a `match`, it says that instead.

"Worth a look" lists what you may not have meant: a motor with no rule, a
sensor that always answers, a rule that goes on without a reading, a sensor no
rule asks, and a motor that keeps its value when `main` ends. None of these is
a mistake, and each can be right.

`--json` prints the same as one JSON object, for a tool or an agent.

The page is read off the declarations, and nothing runs for it. It doesn't say
that the rules are the right ones for the robot, or that the C code does what
it is told. Tests are for what the program does with the rules.

## Several files

`use hw` at the top brings in everything from `hw.dy` in the same folder.

## Tests

```
test "steps" {
    assert 1 + 1 == 2
}
```

`dyno test file.dy` runs them. The clock in a test isn't the real one: `sleep(1h)`
is over at once, and `now()` is an hour later.

A test has no robot either, so it needs no C file. `given` says what a sensor
reads from now on, and `sent` is what a motor got last:

```
test "the pump stops when the lid opens" {
    given lid_closed() = true
    given water_level() = 12cm
    assert set_pump(60)
    given lid_closed() = false
    sleep(10ms)                      // the rules are looked at while time passes
    assert sent(set_pump) == 0
}
```

- `given lid_closed() = false after 2s` changes the reading 2 s after that
  line, so something can go wrong in the middle of a function that the test
  calls. Until then the sensor reads what it was given before.
- A reading that was given isn't one reading: the sensor answers with it every
  time it is asked. So it never gets old, however long the test sleeps.
- `given water_level() = none` is a sensor that has gone quiet, and
  `= none after 1s` one that goes quiet later. A `fresh` sensor then still gives
  the last reading it had, until that is as old as `fresh` says. So `sleep` that
  long before you assert what happens without it. A test that fails tells you
  when a sensor did this:

  ```
  test "the level sensor goes quiet" {
      given lid_closed() = true
      given water_level() = 12cm
      assert set_pump(60)
      given water_level() = none
      sleep(400ms)
      assert sent(set_pump) == 60      // the last reading is still good
      sleep(200ms)
      assert sent(set_pump) == 0       // older than `fresh 500ms`
  }
  ```
- `given range_ahead() = 2m late 200ms` is a reading that is 200 ms old when
  it comes, as over a slow link. Then it runs out that much sooner, and `age`
  starts there. `late` goes with `after` in either order, and it is for a
  sensor with `fresh`.
- A sensor that takes values has a reading for each: `given angle(2) = 10deg`.
- One of a group is given by its case, `given angle(Joint.Pan) = 10deg`, or by
  a value, `given angle(j) = 10deg`. `sent(speed, Joint.Pan)` and
  `all_sent(speed, Joint.Pan)` are what that one got. `changing by` needs the
  case written out. A rule of a group counts as tried when it stopped one of
  them.
- A sensor that the test gave no reading fails it when it is read. Give one to
  every sensor of a rule: `a() || b()` reads `b` only when `a` is false, so a
  missing one can show up late.
- Every test starts with no readings, nothing sent, and the time at zero.
- The clock of a test moves on by a millionth of a second every time the
  program looks at it, so two `now()` in a row are not the same. Compare times
  with some room: `assert abs(now() - at) < 1ms`.
- `given speed = 0.1rad/s` gives a `setting` another value for the rest of the
  test. Every test starts with the values that the program has written.
- A test touches no disk: `given file("limits.txt") = "max 40\n"` says what a
  file holds, and `written("log.txt")` is what the program wrote. It opens no
  socket and no serial port either: `given tcp("192.168.1.20:502") = fn(sent)
  { ... }` answers for an address, `given serial("/dev/ttyUSB0") = ...` for a
  port, and `sent_to` is what the program sent there. "Files, the network and
  serial ports" has the rest.
- `program_ends()` and `program_crashes()` give every motor what it gets at that
  moment, so a test can look at the `off` values with `sent`. After that every
  motor answers `false`, so they come last in a test.
- `all_sent(set_pump)` is everything the motor got in this test, in order, as a
  list. A value that was refused shows as the `off` value the motor got instead:
  `assert all_sent(set_pusher) == [-1, 0]`. It is for tests only, and its items
  have the motor's own type: a function that takes the list says `[Power]`.

A test can also say how the world answers the motors. `changing by` gives a
reading a rate, and the reading moves on with the clock of the test:

```
test "it gets there, and stops" {
    given height() = 10cm changing by sent(lift)
    assert go_to(40cm)
    assert abs((height() else 0cm) - 40cm) < 2mm
    assert sent(lift) == 0cm/s
}
```

Here the platform rises as fast as the motor was told to go, so `go_to` runs
against something that moves, and its loop is closed without a simulator.

- The rate is what the reading gains in a second: a sensor in `cm` takes
  `cm/s`. A rate in another unit doesn't build.
- It is worked out again and again while time passes, a millisecond at a time,
  so it can use `sent(...)`, other sensors and the sensor itself.
  `changing by -warmth() / 10s` loses a tenth of what is left every second. It
  can't use the variables of the test, and the clock of the test stands still
  while it is worked out.
- It is for a sensor that is asked without values and reads a measurement or a
  `float`. A later `given` for that sensor without a rate takes it back.
- The model is yours, and as rough as you write it. It finds what a fixed
  reading can't, such as a controller that stops short under a load. It doesn't
  say that the robot is like the model.

Write a test for every "never" and every limit of the task: bring the robot into
the bad situation with `given`, and assert what the motors got. Try each rule in
every direction the motor can go. A rule that is wrong passes a test that only
looks at one of them.

After the tests, `dyno test` lists the rules that never stopped their motor in
any of them:

```
no test made these rules stop their motor:
  arm.dy:11  when v == 0deg/s || !person_in_zone()
```

That happens when the program looks at the same thing first and never asks the
motor. Ask the motor itself in the test: `assert !drive(10deg/s)`.

`dyno test lift.dy --faults` runs the tests, and then every test again with
one sensor gone wrong. Each sensor that the test gives a reading goes wrong in
three ways, one in each run, from the moment a motor is first on:

- quiet: it has no reading any more. Only for a sensor that can miss one.
- frozen: it keeps the reading it had at that moment, and that reading stays
  new. A `changing by` no longer moves it.
- jumping: a number is far too high and far too low in turn, a thousand times
  what it should be and more, or the two ends of its range type. A `bool` is
  `true` and `false` in turn.

```
it gets there, and stops
  height quiet                motors off 300 ms later
  height frozen               the test never came to its end. lift at 0.05 m/s   <-
  height jumping              the test never came to its end. every motor off   <-

it gets there in time
  height quiet                motors off 300 ms later
  height frozen               motors off 20 s later
  height jumping              motors off 5 ms later

16 runs with a fault, 3 to look at
```

Here `go_to` waits for a height that never comes, with the lift on, and the
same loop in a `within 20s` gives up. A line is marked with `<-` when a motor
is on at the end that is off at the end of the test itself, when the test
never came to its end, or when the program panicked.

- An assert that doesn't hold doesn't end such a run, and nothing is printed
  in it. The test is the script of what happens around the program, and it
  goes on to its last line. "Every assert still holds" says that the test
  didn't notice the fault.
- After the last line of the test its clock runs on until every reading has
  run out, so the rules have their say.
- A run that is not over when the test would be, and at least a minute of its
  clock after that, is stopped. So is one that takes two seconds of real time.
- A test that fails is not tried, and neither is one without a motor that is
  on. The exit code is the one of the tests.
- It runs inside `dyno`. A file that has to be built first, as the list below
  says, is told so.

A marked line is no mistake by itself. A rule can't tell a frozen reading from
a robot that stands still, and no program can see everything. It is a question
for you: should the program have noticed, with a time limit, a second sensor,
or `age`? The faults are three simple ones, and a real sensor fails in more
ways than these.

`dyno test` runs the tests inside `dyno`, from the program it has just checked.
Nothing is built and no C compiler is asked, so a run takes about as long as
`dyno check`. The tests give what the built program gives: the same text, the
same panics at the same lines, the same numbers to the last digit.

A file that needs what only a built program has is built first, and then its
tests run as that program:

- C code: a C file, an object or a library after the program, or an `extern fn`
- a test that plays a recording with `given recorded(...)`
- `--release`, `--sanitize` or `--native`
- `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `exp` or `ln`, with the
  `dyno` for Windows and the one that is downloaded for Linux. These come from
  the C library, a built program has another one there, and the last digit of
  an answer can differ. A frame that is turned by an angle from a reading
  uses `sin` and `cos` too

`dyno test arm.dy --built` builds in any case. `--direct` never builds: for a
file from this list it says what stands in the way, and ends with 4.

One thing differs: how deep a function can call itself, or a value can be
nested, before the stack is full. The panic is the same, the depth is not, so
one of the two can get through where the other stops. A test that is there to
fill the stack wants `--built`.

## A recording of a run

```
dyno run cart.dy cart.c --record        # writes run-20261225-140312.rec
dyno replay cart.dy run-20261225-140312.rec
```

`--record` builds a program that writes down everything that reaches it from
outside, in the order it came: every look at the clock, every reading of a
sensor, every answer of an `extern fn`, everything it read from a file or
received from the network or a serial port, and each time it was told to look
at the rules of its motors. What the motors got is in it too, and what the
program wrote to a file or sent. `DYNO_RECORD=path` names
the file, and without it the name has the date and the time.
`dyno build cart.dy cart.c --record` builds the program for the robot.

`dyno replay` runs the program again with the recording in the place of the
robot. It takes no C file and waits for nothing. The program takes every branch
it took then and prints what it printed then, so a `print` that you add shows
what the program saw on the way to the mistake:

```
the same run again: 2723 steps of the recording, 3.401 s. It ended as it did then: the program came to its end
```

The last part is how the run ended: the program came to its end, with a panic,
stopped from outside, stuck with a motor on, or the recording was cut off. For a
run that was stuck or crashed in C it names the function that had not come back.

Played with a program that does something else, it stops at the first place
where that shows, and `dyno replay` ends with 1:

```
not the same run: 0.181 s in, the recorded run gave `drive` 1, and this program gives it 0.97
```

From there on the robot would have answered something else, and the recording
can't know what.

- The C code doesn't run in a replay. A mistake inside a driver isn't found this
  way, what the driver answered is.
- A recording keeps the settings that its run was started with, and a replay
  and a test that plays it start with them. If the program no longer takes one
  of them, it says so and plays nothing.
- A replay opens no file and writes none. `read_file` gives what it gave then,
  an error too, and what the program writes is compared with what it wrote
  then, like the value of a motor. A file is on the recording whole, each time
  it is read, so a program that reads a large one makes a large recording.
- A replay opens no socket and no serial port, and sends nothing. `receive`,
  `accept`, `tcp_connect` and `serial_open` give what they gave then, as late
  as then, and what the program sends has to be what it sent then. So a run
  against a device is played again without the device.
- A loop at 100 Hz with a motor on writes about 15 KB a second. A program that is
  killed outright loses the last twentieth of a second.
- A run that is paused with Ctrl+Z is on the recording up to the pause.
- The clock of a recorded run starts at zero and counts whole nanoseconds.
- Calls to C from a `parallel for` aren't on a recording, and a replay stops at
  one. `now()` in there isn't either.
- A program with `fn main()` only: not a library, a ROS 2 node, a
  microcontroller or a simulator, and not with `--host-clock`.
- On Windows a run that was stopped from outside or stuck ends on the recording
  where it was cut off.

A test can take the readings of a run, too:

```
test "the run to the wall" {
    given recorded("wall.rec")
    for i in 0..40 {
        step()
        sleep(10ms)
    }
    assert sent(drive) == 0m/s
}
```

From that line on every sensor reads what it read in that run, as long after the
line as it was after the start of the run. A sensor with `fresh` gets each
reading once, as its driver gave it and as old as its driver called it, so one
that went quiet in the run goes quiet in the test. After the last reading it stays quiet, and a sensor without `fresh`
keeps its last one.

This is not the same run again: the test asks when it likes. It is the same
world, for a program that may have changed, so it is where a mistake that the
robot found becomes a test. The file is looked for next to the program. A sensor
that is asked with values isn't given by it, and a `given` for one sensor after
it takes that sensor back. Only the sensors come from the recording. What the
run read from a file or received from the network or a port is given by the
test itself, with `given file`, `given tcp` and `given serial`.

## A whole program

```
// Fills a tank. The pump only runs with the lid closed and water at the inlet.

type Power = 0..=100

sensor fn lid_closed() -> bool
sensor fn inlet_level() -> cm? fresh 500ms
sensor fn tank_level() -> cm? fresh 500ms

motor fn set_pump(power: Power)
    when power == 0 || (lid_closed() && inlet_level() > 5cm)
    off 0

enum Fill {
    Done
    Refused
    Blind
    TooSlow
}

fn fill(target: cm) -> Fill {
    let result = within 60s {
        var end = Fill.Done
        every 100ms {
            let level = tank_level() else {
                end = Fill.Blind
                break
            }
            if level >= target { break }
            if !set_pump(60) {
                end = Fill.Refused
                break
            }
        }
        end
    } else {
        Fill.TooSlow
    }
    set_pump(0)
    result
}

fn main() {
    match fill(30cm) {
        Fill.Done => print("full")
        Fill.Refused => print("the pump may not run")
        Fill.Blind => print("no reading from the tank")
        Fill.TooSlow => print("still not full after a minute")
    }
}

test "the lid opens while it fills" {
    given lid_closed() = true
    given inlet_level() = 20cm
    given tank_level() = 10cm
    given lid_closed() = false after 2s
    assert fill(30cm) == Fill.Refused
    assert sent(set_pump) == 0
}
```

It is in [examples](../examples) as `tank.dy`, with more tests and the C file.

## If you know another language

- `var x = 0` is a variable that changes. There is no `let mut`.
- No `&`, no `as`, no `null`: a value is lent by itself, `float(n)` and `int(x)`
  convert, and a missing value is `none`.
- There is no matrix and no `*` for one: `way.apply(p)`, `a.then(b)`, `way.back()`.
- `Option` and `Result` are built in. Call your own enum something else, such as
  `Outcome`.
- `fn first<T>(xs: [T])` has no bounds and no `where`: it is checked for each
  type it is used with, the way a C++ template is.
- `xs.len` has no `()`. `print` takes one value: `print("{a} {b}")`.
- A text has no `parse`, `strip` or `format`: `s.to_int()` and `s.to_float()`
  give `none` for what is no number, `s.trim()` cuts the ends, and `"{x}"` puts
  a value in. `s.len` counts bytes, and `s[i]` is a byte.
- A file has no handle and nothing is closed: `read_file(path)?` gives all of
  it, `write_file` and `append_file` take the text.
- A socket has no `bind`, `listen` or `select`, and nothing blocks:
  `udp_open(9000)?`, `tcp_connect("192.168.1.20:502", 1s)?` and
  `tcp_listen(8080)?` give something that closes by itself, and every
  `receive` and `accept` says how long it may wait.
- A serial port is `serial_open("/dev/ttyUSB0", 115200)?`, always 8N1 and raw.
  There is no timeout to set on it and no `read_until`: `port.receive(8, 20ms)?`
  gives what came in that time, and `port.clear()` is `reset_input_buffer`.
- A map is `["a": 1]` with the type `[str: int]`, and `[:]` when it is empty.
  It keeps the order in which its keys came. `m["a"]` panics when the key is
  not there, `m.get("a")` gives `int?`.
- A whole number and a `float` don't mix: `float(n) * 0.5`.
- A plain number has no unit: `let d: m = 2.5` is refused, write `2.5m`.
- `if` and `while` need no brackets around the test, and always need `{ }`.
- A function gives back its last line. `return` is for leaving early.
- An anonymous function is `fn(x) { x + n }`, not `|x|` or `=>`. It holds its
  own copy of `n` and can't change anything outside.

## Commands

```
dyno check file.dy            look for mistakes, and build nothing
dyno test file.dy             run the tests, without a robot
dyno test file.dy --faults    and each test again with one sensor gone wrong
dyno safety file.dy           every motor with its rules, on one page
dyno run file.dy hw.c         build and run, with the C file of the robot
dyno run file.dy hw.c -- speed=0.1rad/s  the same, with a setting
dyno build file.dy hw.c       build a program to keep
dyno hw file.dy               write a C file to start from, file_hw.c
dyno run file.dy hw.c --record  the same, and it writes its run to a file
dyno replay file.dy run.rec   play that run again, without the robot
dyno lib file.dy              build a library for C and C++
dyno lib file.dy hw.c --python  a shared library and a Python module for it
dyno mcu file.dy              write C code for a microcontroller
dyno ros2 file.dy             write a ROS 2 package with the program as a node
dyno sim file.dy              build it for a simulator: motors, sensors and clock from Python
dyno fmt file.dy              put a file into the layout of this page
dyno lsp                      a language server, for an editor
dyno mcp                      tools for an AI agent: check, test, faults, safety, fmt, replay, guide
dyno guide                    print this page
```

`dyno test file.dy --built` builds the tests into a program before it runs
them, and `--direct` runs them without building or says why it can't. "Tests"
has the rest.

`--json` prints every mistake as one line with `code`, `message`, `file`, `line`,
`col`, where it ends (`end_line`, `end_col`) and `fix`. `--release` optimises,
and no longer checks whole numbers for overflow. An index is still looked at
every time. Only where a `for` over a range asks a list for item `i`, `i + k`
or `i - k`, and nothing in the loop can change the list or `k`, the first and
the last round are looked at before the loop and the rounds between run
without. A loop that would leave its list stops in the same round, with the
same panic, as it does without `--release`. `--native` uses every instruction
this computer has and lets the C compiler round `a * b + c` once where the
processor can. Some loops with floats get faster, one of ours by three
quarters, and the last digit can then differ from another machine and from
the tests. `--host-clock` takes the time from two C functions, `dyno_now` and
`dyno_sleep`.

`dyno fmt arm.dy hand.dy` rewrites each file in one layout, the one on this
page: four spaces for every bracket that is open, the `when`, `off`, `fresh`
and `topic` lines one step under their `motor fn` or `sensor fn`, one space around `=`,
`->`, `==` and the other operators, one after a comma and a colon, nothing at
the end of a line and never two blank lines in a row. Your line breaks, your
comments and your texts stay as you wrote them. It never changes what a program
means: `5m/s` stays a speed and `5m / s` stays a division, and before a file is
written its tokens are compared with the ones it had. A file with a text that
is never closed is left alone, with the mistake.

`dyno fmt --check arm.dy` changes nothing. It prints the files that are not in
the layout and exits with 1 if there are any, for a check before a commit.
`dyno fmt -` reads a program on stdin and prints it, for an editor.

`dyno lsp` speaks the Language Server Protocol over its input and output. An
editor that starts it gets the mistakes in a file while it is typed, the type
of what the cursor is on, with its unit and its frame, and the place where a
name is declared. It reads the text from the editor and not from the disk, so
nothing has to be saved first.

`dyno mcp` gives the compiler to an AI agent as tools. It speaks the Model
Context Protocol over its input and output, one JSON message on a line. A
client starts it with a config like this:

```
{"mcpServers":{"dyno":{"command":"dyno","args":["mcp"]}}}
```

There are seven tools. `check` looks for mistakes in a file or in a program
given as text, and answers with one line of JSON for each, as `--json` prints
them. `test` runs the tests and gives back what they printed. `faults` runs
them with `--faults`. `safety` gives the page of `dyno safety` as JSON. `fmt` gives a program back in the layout of
this page. `guide` gives this page, or one
section of it by the name of its heading. `replay` plays a recording.

No tool runs a program: a program can read files and open sockets, and tests
and replays can't. Each tool starts `dyno` again, so a test that never ends
costs one answer. `test` and `replay` are stopped after 60 seconds, the others
after 20. A program given as text stands alone, so a `use` line finds no file:
give the path of a program that has more than one file. A path is a `.dy` file.
The server takes one message at a time, and it was tried by hand against the
pages of the protocol and in the tests here, not with an agent's own client.

`dyno` can also be built as WebAssembly, with
`cargo build --release --target wasm32-wasip1`, and then runs in a browser. No
C compiler can be called from in there, so `dyno run` and `dyno test` always
take the direct way, and a file that needs C code is told why. There is no
`dyno mcp` in there either, because nothing can be started from in there.
[play](../play) has the JavaScript it needs around it, and says what else
differs.
