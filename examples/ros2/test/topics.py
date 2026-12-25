#!/usr/bin/env python3
# Starts the node, plays the range sensor and whoever gives the commands, and
# looks at what comes out on the motor topic.
#
#   python3 test/topics.py install/base/lib/base/base_node
import signal
import subprocess
import sys
import time

import rclpy
from std_msgs.msg import Float64

FAST = 0.3  # m/s, a speed the base may drive
FAR = 2.0  # metres to the wall
NEAR = 0.2


class Outside:
    """Everything around the node: its sensor, its commands and its motor."""

    def __init__(self):
        self.node = rclpy.create_node("outside")
        self.range = self.node.create_publisher(Float64, "range_ahead", 10)
        self.cmd = self.node.create_publisher(Float64, "go", 10)
        self.motor = []  # every value the motor topic gave
        self.motor_at = []  # and when
        self.node.create_subscription(Float64, "drive", self.on_motor, 10)
        self.last_reading = 0.0

    def on_motor(self, m):
        self.motor.append(m.data)
        self.motor_at.append(time.monotonic())

    def wait(self, seconds, reading=None, until=None):
        """Lets time pass, with a reading every 50 ms if there is one to give.
        True as soon as `until` holds, false if it never did."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            now = time.monotonic()
            if reading is not None and now - self.last_reading >= 0.05:
                self.range.publish(Float64(data=reading))
                self.last_reading = now
            rclpy.spin_once(self.node, timeout_sec=0.005)
            if until is not None and until():
                return True
        return False

    def node_is_there(self):
        return self.range.get_subscription_count() > 0 and self.cmd.get_subscription_count() > 0 and self.node.count_publishers("drive") > 0

    def drive(self, reading):
        """Sends the command to drive and waits until the motor has it."""
        seen = len(self.motor)
        self.cmd.publish(Float64(data=FAST))
        return self.wait(3, reading, lambda: FAST in self.motor[seen:])


def check(out, base):
    def fail(why):
        print(f"FAILED: {why}")
        print(f"the drive topic gave {out.motor}")
        if base.poll() is not None:
            print(f"the node ended with {base.returncode}")
        sys.exit(1)

    if not out.wait(30, until=out.node_is_there):
        fail("the node didn't come up")
    out.wait(0.5, FAR)

    # far from the wall, a command reaches the motor
    if not out.drive(FAR):
        fail("a command inside the rule didn't reach the motor")
    print("far from the wall: the motor got the command")

    # and nothing stops it as long as the readings come
    seen = len(out.motor)
    out.wait(1, FAR)
    if out.motor[seen:]:
        fail(f"the motor got {out.motor[seen:]} while nothing changed")

    # the wall comes near, and nobody says stop
    seen = len(out.motor)
    if not out.wait(3, NEAR, lambda: out.motor[seen:] == [0.0]):
        fail("the motor wasn't stopped near the wall")
    print("near the wall: the motor got its off value")

    # near the wall, a command is refused
    seen = len(out.motor)
    out.cmd.publish(Float64(data=FAST))
    out.wait(1, NEAR)
    if FAST in out.motor[seen:]:
        fail("a command that the rule refuses reached the motor")
    if 0.0 not in out.motor[seen:]:
        fail("the motor didn't get its off value for the refused command")
    print("a command near the wall: refused, and the motor got its off value")

    # the range topic goes quiet while the base drives
    out.wait(0.5, FAR)
    if not out.drive(FAR):
        fail("the motor didn't start again far from the wall")
    seen = len(out.motor)
    if not out.wait(3, until=lambda: len(out.motor) > seen):
        fail("the motor kept running without readings")
    took = out.motor_at[seen] - out.last_reading
    if out.motor[seen] != 0.0:
        fail("the motor got something else than its off value when the readings stopped")
    # `fresh 300ms` in base.dy
    if took < 0.3:
        fail(f"the motor was stopped {took * 1000:.0f} ms after the last reading, and a reading is good for 300 ms")
    print(f"range_ahead went quiet: the motor got its off value {took * 1000:.0f} ms after the last reading")

    # Ctrl+C while the base drives
    out.wait(0.5, FAR)
    if not out.drive(FAR):
        fail("the motor didn't start again after the quiet")
    seen = len(out.motor)
    base.send_signal(signal.SIGINT)
    if not out.wait(10, FAR, lambda: base.poll() is not None):
        fail("the node didn't end after Ctrl+C")
    out.wait(0.5)
    if out.motor[seen:] != [0.0]:
        fail(f"after Ctrl+C the motor got {out.motor[seen:]}")
    if base.returncode != 0:
        fail("the node didn't end well after Ctrl+C")
    print("Ctrl+C: the motor got its off value, and the node ended")


def main():
    rclpy.init()
    out = Outside()
    base = subprocess.Popen([sys.argv[1]])
    try:
        check(out, base)
    finally:
        if base.poll() is None:
            base.kill()
    print("ok")


if __name__ == "__main__":
    main()
