#!/usr/bin/env python3
"""Stands between the node that `dyno ros2 arm.dy` writes and Pincer1's own nodes.

The written node has plain topics: it listens for an angle and a `behind` of
each joint, and says a speed for each. The robot's servos take positions, and
where they really are comes from a service of the board that drives them. So
this node turns the speeds into small moves ten times a second and sends them
to the robot's controller, asks the board where the servos are, and says that
on the topics of the written node.

A speed that nobody repeated for 0.3 s counts as 0 here, because the written
node can be killed without a last word.

  python3 servos.py [--look-only] [--trace FILE] [--ros-args -r __ns:=/arm]

It runs on the robot, with the robot's own workspace sourced for the two
message packages.
"""
import argparse
import sys
import time

import rclpy
from rclpy.node import Node
from rclpy.utilities import remove_ros_args
from ros_robot_controller_msgs.msg import GetBusServoCmd
from ros_robot_controller_msgs.srv import GetBusServoState
from servo_controller_msgs.msg import ServoPosition, ServosPosition, ServoStateList
from std_msgs.msg import Float64

PER_RAD = 238.732   # counts in a radian: a thousand over 240 degrees
BEAT = 0.1          # seconds from one small move to the next
STEP = 30.0         # counts a joint may be sent in one beat, whatever the node says
HELD = 30.0         # counts: stopped this far from where it was sent, something holds it
STALE = 0.3         # seconds a speed counts for

# name, servo, the count where it rests with the camera up, and the counts it is never sent past
JOINTS = [("pan", 19, 500, 370, 630), ("shoulder", 20, 500, 440, 560), ("elbow", 21, 125, 110, 215), ("tilt", 22, 600, 520, 680)]

p = argparse.ArgumentParser()
p.add_argument("--look-only", action="store_true", help="nothing is sent to a servo")
p.add_argument("--trace", help="a file that gets a line for every beat and every answer of the board")
opt = p.parse_args(remove_ros_args(sys.argv)[1:])


class Joint:
    def __init__(self, node, name, servo, rest, low, high):
        self.name, self.servo, self.rest, self.low, self.high = name, servo, rest, low, high
        self.speed, self.heard = 0.0, 0.0
        self.at = None      # counts, what the board said last
        self.target = self.sent = 0.0
        self.told = None    # counts, what the controller says it was sent last
        self.asked = 0.0    # counts, where it had been sent when the board was asked last
        self.lag = 0.0      # counts, how far behind the last answer showed it
        self.angle = node.create_publisher(Float64, f"{name}_angle", 10)
        self.behind = node.create_publisher(Float64, f"{name}_behind", 10)
        node.create_subscription(Float64, f"{name}_speed", self.hear, 10)

    def hear(self, msg):
        self.speed, self.heard = msg.data, time.monotonic()


def number(x):
    msg = Float64()
    msg.data = float(x)
    return msg


rclpy.init()
node = Node("dyno_servos")
say = node.get_logger()
joints = [Joint(node, *row) for row in JOINTS]
out = node.create_publisher(ServosPosition, "/servo_controller", 10)
board = node.create_client(GetBusServoState, "/ros_robot_controller/bus_servo/get_state")
trace = open(opt.trace, "w", buffering=1) if opt.trace else None
readings = 0
read_at = asked_at = 0.0
waiting = False
running = False     # the servos were told where to stay, so how far behind they are means something


def answered(future):
    global readings, read_at, waiting
    waiting = False
    answer = future.result()
    if answer is None or not answer.success or len(answer.state) != len(joints):
        return
    now = time.monotonic()
    for joint, state in zip(joints, answer.state):
        if len(state.position) == 0:
            continue    # this servo said nothing, so its topic stays quiet
        joint.at = float(state.position[0])
        joint.angle.publish(number((joint.at - joint.rest) / PER_RAD))
        # How far behind it is: against where it had been sent when the question
        # went out. Against where it is sent now, an answer that took long makes
        # a servo that moves look held.
        if running:
            joint.lag = abs(joint.asked - joint.at)
            joint.behind.publish(number(joint.lag / PER_RAD))
    readings += 1
    read_at = now
    if trace:
        trace.write(f"read {now:.3f} at={','.join(f'{j.at:.0f}' for j in joints)} behind={','.join(f'{j.lag:.0f}' for j in joints)}"
                    f" took={(now - asked_at) * 1e3:.0f}ms\n")


def ask():
    global waiting, asked_at
    question = GetBusServoState.Request()
    # only the position: asking the board for more ends its driver
    question.cmd = [GetBusServoCmd(id=j.servo, get_position=1) for j in joints]
    waiting = True
    asked_at = time.monotonic()
    for joint in joints:
        joint.asked = joint.sent
    board.call_async(question).add_done_callback(answered)


def go(moved):
    if opt.look_only or not moved:
        return
    msg = ServosPosition()
    msg.duration = BEAT
    msg.position_unit = "pulse"
    msg.position = [ServoPosition(id=j.servo, position=float(j.sent)) for j in moved]
    out.publish(msg)


def told_back(msg):
    for state in msg.servo_state:
        for joint in joints:
            if state.id == joint.servo:
                joint.told = float(state.position)


node.create_subscription(ServoStateList, "/controller_manager/servo_states", told_back, 10)

if not board.wait_for_service(timeout_sec=5.0):
    say.error("the board's service isn't there")
    sys.exit(2)

# Nothing moves before it is known where every servo is. The first question can
# get lost while the nodes are still finding each other, so it is asked again.
end = time.monotonic() + 5
while (not readings or any(j.at is None for j in joints)) and time.monotonic() < end:
    if not waiting or time.monotonic() - asked_at > 0.5:
        ask()
    rclpy.spin_once(node, timeout_sec=0.05)
if any(j.at is None for j in joints):
    say.error("the board doesn't say where the servos of the arm are")
    sys.exit(2)
for joint in joints:
    joint.target = joint.sent = joint.at
    # A joint that starts outside its limits was put there by something else,
    # and the first step would pull it back in at full speed.
    if not opt.look_only and not joint.low <= joint.at <= joint.high:
        say.error(f"the {joint.name} servo is at {joint.at:.0f} counts, outside the limits here, so nothing moves")
        sys.exit(2)
say.info("the servos are at " + ", ".join(f"{j.at:.0f}" for j in joints) + " counts" + (", and nothing will be sent to them" if opt.look_only else ""))

# What a node publishes before the robot's nodes have found it is lost, and a
# servo would look blocked. So the servos are first told to stay where they are,
# until the controller says that back. A count next to where it is, if that is
# what the controller says already: a servo doesn't move for one.
if not opt.look_only:
    began = time.monotonic()
    while any(j.told is None for j in joints) and time.monotonic() < began + 5:
        rclpy.spin_once(node, timeout_sec=0.05)
    for joint in joints:
        joint.sent = round(joint.at) + (1 if joint.told == round(joint.at) else 0)
        joint.target = joint.sent
    sent_at = 0.0
    end = time.monotonic() + 5
    while any(j.told != j.sent for j in joints) and time.monotonic() < end:
        if time.monotonic() - sent_at > 0.1:
            go(joints)
            sent_at = time.monotonic()
        rclpy.spin_once(node, timeout_sec=0.02)
    if any(j.told != j.sent for j in joints):
        say.error("the controller doesn't take what this node sends")
        sys.exit(2)
    say.info(f"the controller heard this node after {(time.monotonic() - began) * 1e3:.0f} ms")

last = time.monotonic()


def beat():
    global last
    now = time.monotonic()
    moved = []
    speeds = []
    for joint in joints:
        v = joint.speed if now - joint.heard < STALE else 0.0
        speeds.append(v)
        if v != 0:
            step = max(-STEP, min(STEP, v * PER_RAD * (now - last)))
            joint.target = max(joint.low, min(joint.high, joint.target + step))
        elif abs(joint.sent - joint.at) > HELD and now - read_at < 0.3:
            joint.target = joint.at     # stopped far from where it was sent: it stays where it got to
        aim = float(round(joint.target))
        if aim != joint.sent:
            joint.sent = aim
            moved.append(joint)
    go(moved)
    last = now
    if trace:
        trace.write(f"beat {now:.3f} speed={','.join(f'{v:.3f}' for v in speeds)} sent={','.join(f'{j.sent:.0f}' for j in joints)}"
                    f" at={','.join(f'{j.at:.0f}' for j in joints)} age={(now - read_at) * 1e3:.0f}ms\n")
    # one question at a time, and again when no answer came for three beats
    if not waiting or now - asked_at > 0.3:
        ask()


running = True
node.create_timer(BEAT, beat)
say.info("ready")
try:
    rclpy.spin(node)
except KeyboardInterrupt:
    pass
