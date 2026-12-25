# A Dyno program as a ROS 2 node

`base.dy` is a base that drives towards a wall. It may only drive forward while
the wall is more than half a metre away, and a reading of the range sensor is
good for 300 ms. `dyno ros2` writes a ROS 2 package around it, and its sensor,
its motor and the function it exports are the topics of the node:

- `range_ahead` (std_msgs/Float64, metres), in: how far away the wall is
- `go` (std_msgs/Float64, m/s), in: the speed somebody wants
- `drive` (std_msgs/Float64, m/s), out: what the motor gets

The tests below run in the `ros:humble` and `ros:jazzy` containers on GitHub
after every push. This base is made up. A node of the same shape, written by
hand, turns a joint of a real robot in [`../pincer1`](../pincer1), and what the
written node does about threads comes from there.

## Build and run

You need ROS 2 (this is tried with Humble and Jazzy) and `dyno`.

```sh
source /opt/ros/jazzy/setup.bash    # or humble
mkdir -p ws/src
dyno ros2 base.dy -o ws/src/base
cd ws
colcon build
source install/setup.bash
ros2 run base base_node
```

The package is C and C++ and builds without `dyno`, so it can be written on
one computer and built on the robot. Then, in three more terminals:

```sh
ros2 topic echo /drive
ros2 topic pub -r 20 /range_ahead std_msgs/msg/Float64 "{data: 2.0}"
ros2 topic pub -1 /go std_msgs/msg/Float64 "{data: 0.3}"
```

## What is in the package

- `src/base.dy.c` and `src/base.h` are the program as C, the same that
  `dyno lib` builds.
- `src/base_node.cpp` is the node. Read its first lines for the topics. One
  thread makes every call into the program: `go` when a message has come, and
  a look at the rule otherwise, every 10 ms. The thread that spins takes the
  messages and publishes.
- `CMakeLists.txt` is written again each time. `package.xml` is written once
  and is yours after that: who looks after the package, and its licence.

## What the node keeps

- A sensor gives each message once. If it gave the last message again every
  time it is asked, a `range_ahead` that has gone quiet would never look quiet.
- The motor function only keeps the value, and the thread that spins publishes
  it. At Ctrl+C the program calls its motor from a signal handler, and nothing
  may be published from there. The value goes out once more just before ROS
  shuts down.
- When the program is stuck, panics or crashes, it gives the motor its `off`
  value and ends the process. The node sends that value out first.
- Somebody who starts to listen to `drive` later is told what the motor has
  now.
- If the process is killed outright, no message says so. Whatever listens on
  `drive` needs a time limit of its own.

## Tests

```sh
dyno test base.dy
python3 test/topics.py ws/install/base/lib/base/base_node
```

The first tries the rules without ROS 2 and without a robot. The second starts
the node, plays the range sensor and the commands from a second process, and
fails unless it sees all of this on `drive`:

- a command far from the wall reaches the motor
- when the wall comes near, the motor gets its `off` value
- a command near the wall doesn't reach the motor, which gets its `off` value
- when `range_ahead` goes quiet, the motor gets its `off` value by itself, and
  not before the last reading is 300 ms old
- after Ctrl+C the motor gets its `off` value, and the node ends

`.github/workflows/ros2.yml` does all of this in the `ros:humble` and
`ros:jazzy` containers, and the same for three more programs in `tests/ros2`:
one with a `main`, one that ends by itself, and one that gets stuck, panics and
crashes.
