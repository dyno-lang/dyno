# Pincer1: Dyno on a real robot

Pincer1 is a legged robot with an arm. Its computer is a Raspberry Pi 5 with
ROS 2 Humble, and the nodes that came with it drive its bus servos. This
example moves the arm. `pincer1.dy` turns one joint of it, the pan joint, a
quarter of a radian to each side and back. `arm.dy` moves all four joints at
the same time, through four poses.

It ran on the robot on two days. On 25 December 2026 the one joint: from a
laptop over Wi-Fi, on the robot's own computer, and as a ROS 2 node written by
hand. On 26 December the four joints: the same two ways, and as the node that
`dyno ros2` writes. The four joints of one arm, slow and small moves, one
robot, two days. That is all this shows.

## The rules

```
type Speed = -0.3rad/s..=0.3rad/s

sensor fn pan_angle() -> rad? fresh 600ms      // where the servo says it is, 0 is straight ahead
sensor fn pan_behind() -> rad? fresh 600ms     // how far it is from where it was sent

motor fn pan_speed(v: Speed)
    when v <= 0rad/s || pan_angle() < 0.35rad      // never further than this to one side
    when v >= 0rad/s || pan_angle() > -0.35rad     // or to the other
    when v == 0rad/s || pan_behind() < 0.17rad     // it has run into something
    off 0rad/s
```

The servo takes positions and not speeds. So the motor in Dyno is a speed, and
the C side turns it into a small move ten times a second. Stopped, the servo
stays where it is. Where the servo really is comes from the board that drives
it, because the topic of the robot's controller only says back where the servo
was sent.

`arm.dy` has the same three rules for each of its four joints, with a window
for each: 0.35 rad to each side for the pan joint, 0.2 rad for the shoulder,
0.3 rad for the tilt joint, and 0.33 rad one way for the elbow, which rests
near its end.

## What is here

- `look.dy` only asks where the servo is, for five seconds. It is the first
  thing to run on the robot.
- `pincer1.dy` has the rules, `turn_to`, the three moves and the tests.
- `pincer1_hw.c` is the C side. It reaches the robot through the rosbridge
  websocket, so it runs on any computer in the robot's network.
- `arm.dy` has the four joints: the rules, `move_to`, the four poses and the
  tests. `arm_hw.c` is its C side, and `rosbridge.h` the websocket that both
  C sides use.
- `servos.py` is for `arm.dy` as a ROS 2 node. `dyno ros2 arm.dy` writes a
  node with plain topics, and this stands between them and the robot's own
  nodes.
- `standin.py` plays the robot: made-up servos behind the same websocket.
- `ros2` has the pan joint as a ROS 2 node that is written by hand. Its rules
  are in `pan.dy`, a library that `dyno lib` makes.

## Without the robot

```sh
dyno test pincer1.dy
dyno test arm.dy
python3 standin.py --port 9191
PINCER_URL=ws://127.0.0.1:9191 dyno run pincer1.dy pincer1_hw.c
PINCER_URL=ws://127.0.0.1:9191 dyno run arm.dy arm_hw.c
```

The stand-in goes into a terminal of its own, and is started again for each
run. `standin.py --wall 530` puts something in the pan servo's way, and with
`--servo 22` in the tilt servo's. `--quiet-after 2.5` lets the board stop
answering, and `--hang-up-after 2` closes the link. `tests/pincer1.rs` runs
both programs against the stand-in after every push, and `tests/ros2.rs` runs
`arm.dy` as a node with made-up topics.

## On the robot

Keep a hand on the power switch, and nothing else may be driving the servos.
`ROBOT` is the robot's address.

```sh
PINCER_URL=ws://ROBOT:9090 PINCER_LOOK_ONLY=1 dyno run look.dy pincer1_hw.c
PINCER_URL=ws://ROBOT:9090 dyno run pincer1.dy pincer1_hw.c
PINCER_URL=ws://ROBOT:9090 dyno run arm.dy arm_hw.c
```

With `PINCER_LOOK_ONLY` set, nothing is ever sent to a servo. The C sides have
limits of their own, whatever the Dyno program says. For the one joint: 130
counts (0.54 rad) from where the servo started, and 30 counts in one move. For
the four joints: counts for each joint that it is never sent past, between
0.035 and 0.2 rad outside the window of its rules, and 30 counts in one move.
`arm.dy` starts from where the arm rests with the camera up, and `arm_hw.c`
moves nothing when a joint starts outside its limits.

## One joint, 25 December

The program got to all three goals, over Wi-Fi and on the robot's computer.
There the program was the one from the v0.1.0 download for Linux on ARM.

| | laptop, over Wi-Fi | on the robot |
|---|---|---|
| a reading took, in the middle | 100 ms | 70 ms |
| the slowest reading | 238 ms | 155 ms |
| the servo was behind by at most (the rule allows 40 counts) | 35 counts | 26 counts |
| asked for 0.6 rad, refused at | 0.41 rad | 0.42 rad |

The window of the rules ends at 0.35 rad. The joint got further than that
because a reading may be old when the rule looks at it. `pincer1.dy` says how
much room that needs, at the top.

The program was also ended in the middle of a move, three ways each time:
Ctrl+C, `kill -9`, and a call into C that never comes back. For the last one
Dyno printed `stopped: a motor was on, and the program was stuck for a tenth
of a second` and ended the program. In all of them the servo stopped. It
finishes the small move it was sent last, so it ended up to 3 degrees further
than where it was at that moment.

On the Raspberry Pi, next to the robot's 47 nodes, a Dyno loop with
`every 5ms` and a motor on ran for two minutes while a build was running on
the same computer. Of its 24,001 turns two came more than 5 ms late, the worst
7.5 ms.

## Four joints, 26 December

`arm.dy` got to all four poses, on the robot's computer and over Wi-Fi, ten
runs in a row each: 40 of 40 poses both times. On the robot the program was
built by the `dyno` of the v0.4.0 download for Linux on ARM.

| | laptop, over Wi-Fi | on the robot |
|---|---|---|
| a reading of the four servos took, in the middle | 94 ms | 78 ms |
| the slowest reading | 269 ms | 171 ms |
| a servo was behind by at most (the rules allow 40 counts) | 24 counts | 21 counts |

Each joint was asked for about a quarter of a radian more than its window, in
both directions where it has two. All seven times the rule refused and the
program brought the arm back. The pan joint got to 0.42 and 0.43 rad, with a
window that ends at 0.35. The shoulder, the elbow and the tilt joint ended
0.035 to 0.05 rad past their windows, which is where the limits of `arm_hw.c`
are: the driver held them there while the rule still looked at an older
reading.

The program was ended in the middle of a move of all four joints, the same
three ways: Ctrl+C, `kill -9`, and a call into C that never comes back. Each
time all four servos stopped, and stood within 4 counts of where they had been
sent last.

What the second day showed:

- Over Wi-Fi a servo that moved could look held. How far a servo is behind was
  taken against where it is sent now, and over Wi-Fi the board's answer can be
  300 ms old by then. Two of ten runs of `arm.dy` and one of four of
  `pincer1.dy` were refused in the middle of a move by the rule for a blocked
  servo, with nothing in the way. On the robot's computer that never happened.
  Now both C sides take it against where the servo had been sent when the
  question went out. After that, ten of ten runs of each program got to all
  their goals over Wi-Fi. The numbers of the first day are from before this
  change, and the table above from after it.
- Once the board's first answer had no position for one of the four servos,
  and the program gave up before it moved. Now it asks again.

## The node that `dyno ros2` writes

```sh
dyno ros2 arm.dy -o ws/src/pincer_arm     # on any computer
cd ws && colcon build                     # on the robot
python3 servos.py --ros-args -r __ns:=/arm
ros2 run pincer_arm pincer_arm_node --ros-args -r __ns:=/arm
```

`servos.py` runs first, in a terminal of its own and with the robot's own
workspace sourced, because it needs the two message packages of the robot's
nodes. The package that `dyno ros2` writes needs neither them nor `dyno`: it
was written on a laptop and built on the robot with colcon alone.

The node got to all four poses in ten runs with one `servos.py` and in ten
runs with a new one each time, 40 of 40 poses both times. A reading took 15 ms
in the middle and 412 ms at worst, and a servo was behind by at most 30
counts. Asked for more than its window, each joint was refused as above.

- Ctrl+C in the middle of a move: the node sent 0 for all four motors and
  ended, and the servos stopped at once.
- `kill -9`: no last message comes then. `servos.py` counts a speed for 0.3 s,
  and stopped the servos by itself after that.
- The node hung in a call into C with all four motors on: it printed the same
  `stopped: a motor was on` line, sent 0 for all four and ended.
- `servos.py` was killed in the middle of a move: the servos stayed where they
  had been sent last. The node had no readings any more, and its program said
  `Blind` and ended, 2 s after the kill.

What the robot showed that the tests had not:

- Topics are quiet when a node starts. The first version asked its sensors at
  once, found no reading and moved nothing. The second waited for the four
  angles only, and one start was refused at its first move, because the topics
  that say how far a servo is behind had not spoken yet. Now `arm.dy` waits
  for a reading of every sensor before it moves.
- The controller heard `servos.py` between 6 ms and 1.3 s after it started,
  in ten starts. It tells the servos to stay where they are until the
  controller says that back, as the node of the first day does.

## The node written by hand

It needs the two message packages of the robot's own nodes, so it builds on
the robot, and it needs `dyno` v0.1.1 or later: see Ctrl+C below.

```sh
cd examples/pincer1/ros2
colcon build --cmake-args -DDYNO=/path/to/dyno
source install/setup.bash
ros2 run dyno_pincer1 pan_node            # a quarter radian to each side and back
ros2 run dyno_pincer1 pan_node 0.6 0      # goals in radians
```

It got to its goals too, with readings that took 4 ms in the middle and 20 ms
at worst, and was refused at 0.37 rad when asked for 0.6. What the robot
showed that a container had not:

- One thread is not enough. The first version called the library on the
  thread that spins, and it worked most of the time. Once the library ended
  it as stuck in the middle of a plain move. The trace of another run showed
  331 ms between two calls of the library: one call into ROS, sending a
  question to the board, had taken 311 ms. Now the library has a thread of its
  own. Over more than 60 runs the longest time between two calls of the
  library was 26 ms, while single calls into ROS still took up to 333 ms.
- What a node publishes right after it starts can get lost. In 2 of 14 starts
  the servo never moved, because the controller had not found the node yet,
  though the publisher already counted one subscriber. The rule for a blocked
  servo refused the motor both times. Now the node first tells the servo to
  stay where it is until the controller says that back. That took between
  2 ms and 3 s.
- The first question to the board can get lost the same way, so it is asked
  again.
- Ctrl+C with the library of v0.1.0 stopped the servo and then left the
  process hanging: the signal came to the thread that spins, and the library
  kept that thread. That is fixed in v0.1.1. With the fix the node ended each
  time, in four runs.
- Each thread was made to hang with the motor on. When the library's thread
  hung, the library stopped the servo and ended the process. When the thread
  that spins hung, the readings stopped coming, the rules turned the motor off
  after 600 ms, and the node ended by itself.
- One start in 56 went wrong and I don't know why. The controller had
  answered, and then the servo stood still for a second while it was sent on.
  The rule for a blocked servo refused the motor, and the node ended.

`PAN_LOOK_ONLY=1` sends nothing to the servo, `PAN_TRACE=file` writes a line
for every reading and every move, and `PAN_HANG=rules` or `PAN_HANG=ros` is
how the threads were made to hang.

## Not tried

- the legs, faster or bigger moves, or an arm that carries something
- another robot, or a node on a robot with another ROS 2 release than Humble
- a run of hours
- a serial port and the drivers in `drivers`: the robot's own nodes hold its
  three serial devices, and its servos sit behind their board
