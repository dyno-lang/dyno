#!/usr/bin/env python3
# Starts Gazebo with a TurtleBot3 Burger two metres before a wall, then the
# node, and watches where the robot goes.
#
#   python3 test/drive.py install/wall/lib/wall/wall_node
import math
import os
import signal
import subprocess
import sys
import tempfile
import time

import rclpy
from ament_index_python.packages import get_package_share_directory
from geometry_msgs.msg import Twist
from nav_msgs.msg import Odometry
from rclpy.qos import qos_profile_sensor_data
from sensor_msgs.msg import LaserScan

HERE = os.path.dirname(os.path.abspath(__file__))
SPEED = 0.15  # m/s, what the program asks for when nothing else is said
STOP = 0.5  # metres, where the rule of `drive` ends forward


class Watch:
    """What the robot and the node say while it drives."""

    def __init__(self):
        self.node = rclpy.create_node("watch")
        self.x = None  # metres from where the robot began
        self.speed = None  # how fast it really moves
        self.ahead = None  # the ray straight ahead
        self.nearest = math.inf  # the shortest it ever was
        self.asked = []  # every speed the node sent
        self.node.create_subscription(Odometry, "odom", self.on_odom, qos_profile_sensor_data)
        self.node.create_subscription(LaserScan, "scan", self.on_scan, qos_profile_sensor_data)
        self.node.create_subscription(Twist, "cmd_vel", self.on_asked, 10)

    def on_odom(self, m):
        self.x = m.pose.pose.position.x
        self.speed = m.twist.twist.linear.x

    def on_scan(self, m):
        self.ahead = m.ranges[0]
        self.nearest = min(self.nearest, self.ahead)

    def on_asked(self, m):
        self.asked.append(m.linear.x)

    def wait(self, seconds, until=None):
        """True as soon as `until` holds, false if it never did."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            rclpy.spin_once(self.node, timeout_sec=0.01)
            if until is not None and until():
                return True
        return False


def check(w, node_path, log):
    said = ""

    def fail(why):
        print(f"FAILED: {why}")
        print(f"the robot is at x = {w.x}, moves at {w.speed} m/s and has {w.ahead} m ahead")
        print(f"the node sent {w.asked[-20:]}")
        if said:
            print(f"the node said:\n{said}")
        log.seek(0)
        print("Gazebo said:\n" + log.read()[-3000:])
        return False

    if not w.wait(180, lambda: w.x is not None and w.ahead is not None):
        return fail("Gazebo didn't come up with the robot")
    w.wait(2)
    if not 1.9 < w.ahead < 2.2:
        return fail("the wall is not two metres ahead")
    print(f"Gazebo is up: the wall is {w.ahead:.2f} m ahead")

    # a speed the robot can't drive is refused before anything moves
    r = subprocess.run([node_path, "--ros-args", "-p", "speed:=0.5"], capture_output=True, text=True, timeout=60)
    said = r.stdout + r.stderr
    w.wait(1)
    if r.returncode == 0 or any(v != 0 for v in w.asked) or abs(w.x) > 0.02:
        return fail(f"a speed of 0.5 m/s was not refused, the node ended with {r.returncode}")
    print("speed:=0.5 is refused, and the robot stays")

    node = subprocess.Popen([node_path], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    try:
        if not w.wait(60, lambda: w.x > 0.5):
            return fail("the robot didn't drive off")
        print("it drives")
        if not w.wait(120, lambda: node.poll() is not None):
            return fail("the program didn't end at the wall")
    finally:
        if node.poll() is None:
            node.kill()
        said = node.communicate()[0]
    w.wait(3)

    if node.returncode != 0:
        return fail(f"the node ended with {node.returncode}")
    if "something is in the way" not in said:
        return fail("the program didn't say why it stopped")
    if SPEED not in w.asked or w.asked[-1] != 0:
        return fail("the node didn't send its speed and then 0")
    if abs(w.speed) > 0.01:
        return fail("the robot still moves")
    # A scan comes every 200 ms, so the robot is a little past the line.
    if not STOP - 0.1 < w.ahead <= STOP + 0.01:
        return fail(f"it stopped {w.ahead:.3f} m before the wall")
    if w.nearest < STOP - 0.1:
        return fail(f"it was {w.nearest:.3f} m from the wall on the way")
    print(f"it stopped {w.ahead:.2f} m before the wall, after {w.x:.2f} m")
    return True


def main():
    env = dict(os.environ)
    env["GAZEBO_MODEL_PATH"] = os.path.join(get_package_share_directory("turtlebot3_gazebo"), "models")
    env["GAZEBO_MODEL_DATABASE_URI"] = ""  # nothing from the internet
    with tempfile.TemporaryFile("w+") as log:
        gazebo = subprocess.Popen(
            ["ros2", "launch", "gazebo_ros", "gzserver.launch.py", f"world:={HERE}/wall.world"],
            env=env,
            stdout=log,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        rclpy.init()
        try:
            ok = check(Watch(), sys.argv[1], log)
        finally:
            os.killpg(gazebo.pid, signal.SIGINT)
            try:
                gazebo.wait(timeout=20)
            except subprocess.TimeoutExpired:
                os.killpg(gazebo.pid, signal.SIGKILL)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
