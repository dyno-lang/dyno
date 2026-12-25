# A ROS 2 node around a Dyno library

`base.dy` is a base that drives towards a wall. It may only drive forward while
the wall is more than half a metre away, and a reading of the range sensor is
good for 300 ms. `dyno lib` turns it into a library for C and C++, and the node
in `src` puts three topics around it:

- `range` (std_msgs/Float64, metres), in: how far away the wall is
- `cmd` (std_msgs/Float64, m/s), in: the speed somebody wants
- `motor` (std_msgs/Float64, m/s), out: what the motor gets

I haven't run this in ROS 2 yet. What ran so far is `dyno test base.dy`, and
the library under a plain C++ program that calls it the way the node does.

## What is where

- `base.dy` has the sensor, the motor with its rule and its `off` value, and
  `go`, the one function the node calls.
- `src/topics.cpp` has the two C functions that the library calls.
  `range_ahead` gives each message from `range` once, and `drive` publishes on
  `motor`.
- `src/base_node.cpp` is the node. A message on `cmd` goes to `base_go`. A timer
  calls `dyno_look()` every 20 ms, so the rule is also looked at when no command
  comes.
- `CMakeLists.txt` runs `dyno lib base.dy` and links `libbase.a` into the node.
- `test/topics.py` starts the node, plays the range sensor and the commands
  from a second process, and listens on `motor`.

## Three things a node like this has to keep

- The library is called from one thread, the thread of its first call. A call
  from another thread is a panic, and the process ends. So the node spins with
  `rclcpp::spin`, and not with an executor that has several threads.
- While the motor is on, the library wants a call at least every 50 ms. The
  timer does that. If no call comes for a tenth of a second, as when a callback
  takes that long, the library gives the motor its `off` value and ends the
  process.
- The sensor function gives each reading once. If it gave the last message
  again every time it is asked, the library would take it for a new reading,
  and a `range` topic that has gone quiet would never look quiet.

## Build and run

You need ROS 2 (this is written for Jazzy) and `dyno`, built in the root of
this repository with `cargo build --release`.

```sh
source /opt/ros/jazzy/setup.bash
cd examples/ros2
colcon build --cmake-args -DDYNO=$PWD/../../target/release/dyno
source install/setup.bash
ros2 run dyno_ros2_example base_node
```

Leave `--cmake-args` out if `dyno` is on the PATH. Then, in three more
terminals:

```sh
ros2 topic echo /motor
ros2 topic pub -r 20 /range std_msgs/msg/Float64 "{data: 2.0}"
ros2 topic pub -1 /cmd std_msgs/msg/Float64 "{data: 0.3}"
```

## Tests

```sh
dyno test base.dy
colcon test --event-handlers console_direct+ --return-code-on-test-failure
```

The first tries the rules without ROS 2 and without a robot. The second runs
them again and then `test/topics.py`, which fails unless it sees all of this
on the `motor` topic:

- a command far from the wall reaches the motor
- when the wall comes near, the motor gets its `off` value
- a command near the wall doesn't reach the motor, which gets its `off` value
- when `range` goes quiet, the motor gets its `off` value by itself, and not
  before the last reading is 300 ms old
- after Ctrl+C the motor gets its `off` value, and the node ends

`.github/workflows/ros2.yml` does all of this in the `ros:jazzy` container.
