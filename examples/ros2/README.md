# A ROS 2 node around a Dyno library

`base.dy` is a base that drives towards a wall. It may only drive forward while
the wall is more than half a metre away, and a reading of the range sensor is
good for 300 ms. `dyno lib` turns it into a library for C and C++, and the node
in `src` puts three topics around it:

- `range` (std_msgs/Float64, metres), in: how far away the wall is
- `cmd` (std_msgs/Float64, m/s), in: the speed somebody wants
- `motor` (std_msgs/Float64, m/s), out: what the motor gets

The tests below run in the `ros:jazzy` container on GitHub after every push.
This base is made up. A node of the same shape turns a joint of a real robot
in [`../pincer1`](../pincer1), and what is said below about threads comes from
there.

## What is where

- `base.dy` has the sensor, the motor with its rule and its `off` value, and
  `go`, the one function the node calls.
- `src/topics.cpp` has the two C functions that the library calls.
  `range_ahead` gives each message from `range` once. `drive` keeps the value,
  and `publish_motor` sends it out on `motor`.
- `src/base_node.cpp` is the node. One thread makes every call into the
  library: `base_go` when a message has come on `cmd`, and `dyno_look()`
  otherwise, every 10 ms, so the rule is also looked at when no command comes.
  The thread that spins takes the messages and publishes.
- `CMakeLists.txt` runs `dyno lib base.dy` and links `libbase.a` into the node.
- `test/topics.py` starts the node, plays the range sensor and the commands
  from a second process, and listens on `motor`.

## What a node like this has to keep

- The library is called from one thread, the thread of its first call. A call
  from another thread is a panic, and the process ends.
- While the motor is on, the library wants a call at least every 50 ms. If
  none comes for a tenth of a second, it gives the motor its `off` value and
  ends the process. So the library has a thread of its own here, and ROS has
  the thread that spins. With both on one thread this example passed its
  tests too. But on the robot in `../pincer1`, with 47 nodes around, one call
  into ROS took 300 ms now and then, and on one thread that is a library that
  nobody called for 300 ms.
- The motor function only keeps the value, and the thread that spins publishes
  it. At Ctrl+C the library calls the motor function from a signal handler,
  and nothing may be published from there. The value goes out once more just
  before ROS shuts down.
- If the process dies, no message says so. Whatever listens on `motor` needs a
  time limit of its own.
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
