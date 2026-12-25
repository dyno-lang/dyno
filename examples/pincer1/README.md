# Pincer1: Dyno on a real robot

Pincer1 is a legged robot with an arm. Its computer is a Raspberry Pi 5 with
ROS 2 Humble, and the nodes that came with it drive its bus servos. This
example turns one joint of it, the pan joint of the arm, a quarter of a radian
to each side and back.

It ran on the robot on 25 December 2026: from a laptop over Wi-Fi, then on the
robot's own computer, then as a ROS 2 node. One joint, slow and small moves,
one robot, one day. That is all this shows.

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

## What is here

- `look.dy` only asks where the servo is, for five seconds. It is the first
  thing to run on the robot.
- `pincer1.dy` has the rules, `turn_to`, the three moves and the tests.
- `pincer1_hw.c` is the C side. It reaches the robot through the rosbridge
  websocket, so it runs on any computer in the robot's network.
- `standin.py` plays the robot: a made-up servo behind the same websocket.
- `ros2` has the same joint as a ROS 2 node. Its rules are in `pan.dy`, a
  library that `dyno lib` makes.

## Without the robot

```sh
dyno test pincer1.dy
python3 standin.py --port 9191
PINCER_URL=ws://127.0.0.1:9191 dyno run pincer1.dy pincer1_hw.c
```

The last line goes into a second terminal. `standin.py --wall 530` puts
something in the servo's way, `--quiet-after 2.5` lets the board stop
answering, and `--hang-up-after 2` closes the link. `tests/pincer1.rs` runs
the program against the stand-in after every push.

## On the robot

Keep a hand on the power switch, and nothing else may be driving the servos.
`ROBOT` is the robot's address.

```sh
PINCER_URL=ws://ROBOT:9090 PINCER_LOOK_ONLY=1 dyno run look.dy pincer1_hw.c
PINCER_URL=ws://ROBOT:9090 dyno run pincer1.dy pincer1_hw.c
```

With `PINCER_LOOK_ONLY` set, nothing is ever sent to the servo. The C side has
limits of its own, whatever the Dyno program says: 130 counts (0.54 rad) from
where the servo started, and 30 counts in one move.

## What happened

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

## The ROS 2 node

It needs the two message packages of the robot's own nodes, so it builds on
the robot. Build `dyno` from this repository for it and not from the v0.1.0
download: see Ctrl+C below.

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
  kept that thread. That is fixed since. With the fix the node ended each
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

- more than one joint, faster moves, or an arm that carries something
- another robot, or the node on another ROS 2 release than Humble
- a run of hours
