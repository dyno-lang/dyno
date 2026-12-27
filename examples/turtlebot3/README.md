# A TurtleBot3 that stops before a wall

`wall.dy` drives a TurtleBot3 Burger forward and stops it half a metre before
whatever is ahead. The program only asks for a speed. What stops the robot is
the rule of its motor:

```
motor fn drive(v: Speed)
    when v <= 0m/s || ahead() > 0.5m
    when v <= 0m/s || left() > 0.4m
    when v <= 0m/s || right() > 0.4m
    off 0m/s
    topic "cmd_vel" geometry_msgs/Twist.linear.x
```

`ahead`, `left` and `right` are three rays of the robot's laser scanner, read
from the `LaserScan` on `/scan`, and the speed goes out in the `Twist` on
`/cmd_vel`. `dyno ros2` writes the node around the program. Nothing of the
robot's own software changes.

The rules run without a robot and without ROS: `dyno test wall.dy`.

## In Gazebo

You need ROS 2 Humble with the TurtleBot3 simulation
(`ros-humble-turtlebot3-gazebo`) and `dyno`. In one terminal, a world with the
robot two metres before a wall:

```sh
source /opt/ros/humble/setup.bash
export GAZEBO_MODEL_PATH=/opt/ros/humble/share/turtlebot3_gazebo/models
ros2 launch gazebo_ros gzserver.launch.py world:=$PWD/test/wall.world
```

`gazebo.launch.py` in place of `gzserver.launch.py` opens Gazebo's window too.
In a second terminal:

```sh
source /opt/ros/humble/setup.bash
mkdir -p ws/src
dyno ros2 wall.dy -o ws/src/wall
cd ws
colcon build
source install/setup.bash
ros2 run wall wall_node
```

The robot drives off at 0.15 m/s, stops before the wall and the program ends.
Another speed is `ros2 run wall wall_node --ros-args -p speed:=0.2`. One that
the Burger can't drive, such as `speed:=0.5`, is refused before anything moves.

## What is tried

`test/drive.py` does the above by itself and watches `/odom`, `/scan` and
`/cmd_vel`. It runs on GitHub after every push, in the `ros:humble` container
with Gazebo 11:

- `speed:=0.5` is refused and the robot stays where it is
- the robot drives off, and stops between 40 and 50 cm before the wall. In the
  first run it was 46 cm: a scan comes every 200 ms, and the robot is a few
  centimetres further by then
- the node sends 0 last, and the program ends

## What this doesn't show

- It never ran on a real TurtleBot3.
- A real scanner is reported to give 0 for a ray that found nothing, and these
  rules take a 0 for a wall. That is the safe side, and in a big room the
  robot would not drive off.
- Three rays see a wall or a box. They don't see a chair leg between them.
- Gazebo stamps its messages with its own clock, so the `topic` lines here
  have no `stamped`, and a reading is as old as its arrival. On a robot whose
  clock agrees with the computer's, `stamped` counts from when the scan was
  taken.
- A scanner that keeps sending the same reading is not noticed.
  `dyno test wall.dy --faults` marks those runs.
- Tried with ROS 2 Humble and Gazebo 11, the one that is called Classic now.
  Not with Jazzy and the newer Gazebo.
