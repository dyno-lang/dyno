#!/usr/bin/env python3
# The same as tests/ros2.rs, with ROS 2 itself: starts the nodes that
# `dyno ros2` wrote for the programs in this folder, and plays what is around
# them.
#
#   python3 tests/ros2/nodes.py ws/install
import signal
import subprocess
import sys
import time

import rclpy
from geometry_msgs.msg import Point, Quaternion, Transform, Vector3
from rclpy.qos import qos_profile_sensor_data
from std_msgs.msg import Bool, Empty, Float64, Int64

INSTALL = sys.argv[1]


class Outside:
    """Everything around one node. `feed` is what it gets every 50 ms."""

    def __init__(self, name):
        self.name = name
        self.node = rclpy.create_node("outside_" + name)
        self.pubs = {}
        self.got = []
        self.feed = []
        self.last = 0.0
        self.child = None

    def pub(self, kind, topic):
        if topic not in self.pubs:
            self.pubs[topic] = self.node.create_publisher(kind, topic, 10)
        return self.pubs[topic]

    def listen(self, kind, topic):
        self.node.create_subscription(kind, topic, lambda m: self.got.append(m.data), 10)

    def start(self, params=()):
        given = ["--ros-args"] + [word for p in params for word in ("-p", p)] if params else []
        self.child = subprocess.Popen([f"{INSTALL}/{self.name}/lib/{self.name}/{self.name}_node"] + given, stderr=subprocess.PIPE, text=True)

    def wait(self, seconds, until=None):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            now = time.monotonic()
            if now - self.last >= 0.05:
                for p, m in self.feed:
                    p.publish(m)
                self.last = now
            rclpy.spin_once(self.node, timeout_sec=0.005)
            if until is not None and until():
                return True
        return False

    def heard(self):
        """True when the node listens to every topic this side talks on."""
        return all(p.get_subscription_count() > 0 for p in self.pubs.values())

    def fail(self, why):
        print(f"FAILED, {self.name}: {why}")
        print(f"its topic gave {self.got}")
        if self.child.poll() is not None:
            print(f"the node ended with {self.child.returncode} and said: {self.child.stderr.read()}")
        else:
            self.child.kill()
        sys.exit(1)

    def ends(self, code, says=""):
        if not self.wait(15, lambda: self.child.poll() is not None):
            self.fail("the node didn't end")
        self.wait(0.5)
        said = self.child.stderr.read()
        if self.child.returncode != code:
            self.fail(f"ended with {self.child.returncode}, not {code}, and said: {said}")
        if says not in said:
            self.fail(f"didn't say `{says}` but: {said}")

    def close(self):
        if self.child.poll() is None:
            self.child.kill()
        self.node.destroy_node()


def wall():
    out = Outside("wall")
    out.listen(Float64, "drive")
    far = (out.pub(Float64, "range_ahead"), Float64(data=2.0))
    wanted = (out.pub(Float64, "wanted"), Float64(data=0.3))
    out.start()
    out.feed = [far, wanted]
    if not out.wait(30, lambda: 0.3 in out.got):
        out.fail("`main` didn't drive at the speed that was wanted")
    # nobody repeats the speed
    seen = len(out.got)
    out.feed = [far]
    if not out.wait(5, lambda: 0.0 in out.got[seen:]):
        out.fail("the base went on at a speed that nobody repeated")
    # Ctrl+C while `main` runs
    seen = len(out.got)
    out.feed = [far, wanted]
    if not out.wait(5, lambda: 0.3 in out.got[seen:]):
        out.fail("the base didn't start again")
    seen = len(out.got)
    out.child.send_signal(signal.SIGINT)
    out.ends(0)
    if out.got[seen:] != [0.0]:
        out.fail(f"after Ctrl+C the motor got {out.got[seen:]}")
    out.close()
    print("wall: `main` drove, stopped at a speed nobody repeated, and ended at Ctrl+C with the motor off")

    # a terminal that closes, and a signal that nothing in ROS takes
    for name in ["SIGHUP", "SIGQUIT", "SIGUSR1"]:
        out = Outside("wall")
        out.listen(Float64, "drive")
        far = (out.pub(Float64, "range_ahead"), Float64(data=2.0))
        wanted = (out.pub(Float64, "wanted"), Float64(data=0.3))
        out.start()
        out.feed = [far, wanted]
        if not out.wait(30, lambda: 0.3 in out.got):
            out.fail("`main` didn't drive at the speed that was wanted")
        seen = len(out.got)
        out.child.send_signal(getattr(signal, name))
        out.ends(0)
        if out.got[seen:] != [0.0]:
            out.fail(f"after {name} the motor got {out.got[seen:]}")
        out.close()
        print(f"wall, {name}: the motor got its off value, and the node ended")


def blink():
    out = Outside("blink")
    out.listen(Bool, "lamp")
    out.wait(1)
    out.start()
    out.ends(0)
    if out.got != [True, False]:
        out.fail("the lamp wasn't on and then off")
    out.close()
    print("blink: `main` came back, the lamp got its off value, and the node ended")


def trouble():
    for how, kind, data, code, says in [("hang", Empty, None, 101, "stuck"), ("give_up", Int64, 7, 101, "gave up with 7"), ("crash", Empty, None, -signal.SIGSEGV, "")]:
        out = Outside("trouble")
        out.listen(Int64, "fan")
        lid = (out.pub(Bool, "lid_closed"), Bool(data=True))
        start, it = out.pub(Empty, "start"), out.pub(kind, how)
        out.start()
        out.feed = [lid]
        if not out.wait(30, out.heard):
            out.fail("the node didn't come up")
        out.wait(0.5)
        start.publish(Empty())
        if not out.wait(5, lambda: 40 in out.got):
            out.fail("the fan didn't start")
        seen = len(out.got)
        it.publish(kind() if data is None else kind(data=data))
        out.ends(code, says)
        if out.got[seen:] != [0]:
            out.fail(f"after `{how}` the fan got {out.got[seen:]}")
        out.close()
        print(f"trouble, {how}: the fan got its off value, and the node ended with {code}")

    # a point comes in on its topic
    out = Outside("trouble")
    out.listen(Int64, "fan")
    lid = (out.pub(Bool, "lid_closed"), Bool(data=True))
    seen = (out.node.create_publisher(Point, "seen", qos_profile_sensor_data), Point(x=0.0, y=0.0, z=0.253))
    follow = out.pub(Empty, "follow")
    out.start()
    out.feed = [lid, seen]
    if not out.wait(30, out.heard):
        out.fail("the node didn't come up")
    out.wait(0.5)
    follow.publish(Empty())
    if not out.wait(5, lambda: 25 in out.got):
        out.fail("the fan didn't follow the point")
    out.close()
    print("trouble, follow: a point came over its topic")

    # where the camera is on the base comes in on a topic too: half a metre up,
    # a quarter turn about x, so what lies along its z is as high as the camera
    out = Outside("trouble")
    out.listen(Int64, "fan")
    lid = (out.pub(Bool, "lid_closed"), Bool(data=True))
    seen = (out.node.create_publisher(Point, "seen", qos_profile_sensor_data), Point(x=0.0, y=0.0, z=0.253))
    turn = Quaternion(x=0.7071067811865476, y=0.0, z=0.0, w=0.7071067811865476)
    mount = (out.node.create_publisher(Transform, "mount", qos_profile_sensor_data), Transform(translation=Vector3(x=0.0, y=0.0, z=0.5), rotation=turn))
    follow = out.pub(Empty, "follow_from_base")
    out.start()
    out.feed = [lid, seen, mount]
    if not out.wait(30, out.heard):
        out.fail("the node didn't come up")
    out.wait(0.5)
    follow.publish(Empty())
    if not out.wait(5, lambda: 50 in out.got):
        out.fail("the fan didn't follow the point from the base")
    out.close()
    print("trouble, follow_from_base: the way from the camera to the base came over its topic")


def pace():
    # the settings of the program are the parameters of the node
    for params, drives in [([], 0.2), (["pace:=0.35", "label:=left wheel", "rounds:=7"], 0.35)]:
        out = Outside("pace")
        out.listen(Float64, "drive")
        far = (out.pub(Float64, "range_ahead"), Float64(data=2.0))
        out.start(params)
        out.feed = [far]
        if not out.wait(30, lambda: drives in out.got):
            out.fail(f"with {params} it didn't drive at {drives}")
        out.child.send_signal(signal.SIGINT)
        out.ends(0)
        out.close()
        print(f"pace, {params}: it drove at {drives}")
    # outside its limits, and of another kind: the node says so and doesn't start
    for param, says in [("pace:=0.7", "is outside `Pace`"), ("rounds:=256", "from 0 to 255"), ("pace:=fast", "`pace`")]:
        out = Outside("pace")
        out.listen(Float64, "drive")
        out.start([param])
        out.ends(2, says)
        if out.got:
            out.fail(f"with {param} its motor got {out.got}")
        out.close()
        print(f"pace, {param}: the node didn't start")


def first():
    # `main` asks its sensor before anything else: the node lets it start
    # when the topic has spoken
    out = Outside("first")
    out.listen(Float64, "drive")
    far = (out.pub(Float64, "range_ahead"), Float64(data=2.0))
    out.start()
    out.wait(1.5)
    if out.got or out.child.poll() is not None:
        out.fail("`main` started before its topic had spoken")
    out.feed = [far]
    if not out.wait(30, lambda: 0.3 in out.got):
        out.fail("it didn't drive when its topic spoke")
    out.child.send_signal(signal.SIGINT)
    out.ends(0)
    out.close()
    print("first: `main` waited for its topic")
    # no longer than it is told to: then the program starts without it
    out = Outside("first")
    out.listen(Float64, "drive")
    out.start(["wait_for_topics:=0.5"])
    out.ends(0, "nothing came on `range_ahead`")
    if out.got:
        out.fail(f"its motor got {out.got}")
    out.close()
    print("first: it started without its topic after half a second")


def main():
    rclpy.init()
    wall()
    blink()
    trouble()
    pace()
    first()
    print("ok")


if __name__ == "__main__":
    main()
