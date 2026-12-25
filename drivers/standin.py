#!/usr/bin/env python3
"""A stand-in for a bus of servos, for trying a driver without one.

It makes a serial port that is not there, a pseudo-terminal, and plays the
servos behind it: Feetech STS (sts), Dynamixel with Protocol 2.0 (dxl) or
Hiwonder (lx). It is written from the makers' documents, like the drivers, but
shares no code with them, and it has never been compared with a real servo.

  python3 standin.py sts [--ids 1,2] [--at 2300] [--link /tmp/servos]

The first line it prints names the port. Give that to the program:

  STS_PORT=/dev/ttys004 dyno run arm.dy hw.c sts.c

Every packet is looked at byte by byte: header, id, length, instruction,
checksum, and whether the servo has that register. One that is wrong is
refused with a line that says why, and gets no answer. A made-up servo turns
towards the place it was sent, a little behind it as a real one is.

  --quiet-after 2    from 2 s after the first packet nothing is answered
  --bad-after 2      from then on a bit of every answer is turned over on the way
  --echo             every packet comes back first, as on a bus with one wire
  --pieces           an answer comes a few bytes at a time
  --noise            every answer comes twice, and the first has such a bit
  --stuck            the servos can't turn, as if something held them
  --mode 1           the servos are set to something else than going to a place

Ctrl+C ends it, with where every servo ended.
"""
import argparse
import math
import os
import select
import signal
import sys
import time
import tty

p = argparse.ArgumentParser()
p.add_argument("protocol", choices=["sts", "dxl", "lx"])
p.add_argument("--ids", default="1,2")
p.add_argument("--at", type=float)
p.add_argument("--link")
p.add_argument("--quiet-after", type=float)
p.add_argument("--bad-after", type=float)
p.add_argument("--echo", action="store_true")
p.add_argument("--pieces", action="store_true")
p.add_argument("--noise", action="store_true")
p.add_argument("--stuck", action="store_true")
p.add_argument("--mode", type=int)
p.add_argument("--lag", type=float, default=0.03, help="seconds a servo is behind the place it is sent to")
opt = p.parse_args()


class Refused(Exception):
    pass


class Servo:
    def __init__(self, at, mode):
        self.at = float(at)
        self.goal = int(at)
        self.power = False
        self.mode = mode
        self.answers = 0
        self.then = None

    def where(self, now, fastest):
        if self.then is not None and self.power and not opt.stuck:
            dt = now - self.then
            step = (self.goal - self.at) * (1 - math.exp(-dt / opt.lag))
            self.at += max(-fastest * dt, min(fastest * dt, step))
        self.then = now
        return self.at


def low_first(value, size):
    return bytes((value >> (8 * i)) & 0xFF for i in range(size))


def number(data):
    return sum(b << (8 * i) for i, b in enumerate(data))


# ---- Feetech STS and SMS: FF FF, id, length, instruction, values, checksum ----

class Sts:
    middle, low, high, fastest = 2048, 0, 4095, 4000.0
    values_at = 5  # where the values of an answer start
    mode = 0  # going to a place
    # address: (name, bytes, can be written)
    registers = {33: ("mode", 1, False), 40: ("power", 1, True), 42: ("goal", 2, True), 56: ("place", 2, False), 58: ("speed", 2, False)}

    @staticmethod
    def checksum(body):
        return ~sum(body) & 0xFF

    def take(self, b):
        """How many bytes at the start of b are one packet. 0: not all here yet."""
        if b[0] != 0xFF or (len(b) > 1 and b[1] != 0xFF):
            raise Refused("no FF FF where a packet starts")
        if len(b) < 4:
            return 0
        if b[2] == 0xFF:
            raise Refused("255 is no id")
        if b[3] < 2:
            raise Refused(f"a length of {b[3]}")
        if len(b) < b[3] + 4:
            return 0
        n = b[3] + 4
        if self.checksum(b[2:n - 1]) != b[n - 1]:
            raise Refused(f"checksum {b[n - 1]:02X}, and it is {self.checksum(b[2:n - 1]):02X}")
        return n

    def answer(self, id, values=b""):
        body = bytes([id, len(values) + 2, 0]) + values
        return b"\xFF\xFF" + body + bytes([self.checksum(body)])

    def do(self, packet, bus):
        id, what, values = packet[2], packet[4], packet[5:-1]
        if what == 0x01 and not values:  # ping
            return self.answer(id) if id in bus.servos else None
        if what == 0x02 and len(values) == 2:  # read
            if id not in bus.servos:
                return None
            return self.answer(id, bus.read(id, values[0], values[1]))
        if what == 0x03 and len(values) >= 2:  # write
            if id not in bus.servos:
                return None
            bus.write(id, values[0], values[1:])
            return self.answer(id)
        if what == 0x83 and len(values) >= 2:  # the same register of several servos, and nobody answers
            if id != 0xFE:
                raise Refused("a write to several servos that is not sent to all (FE)")
            first, size, rest = values[0], values[1], values[2:]
            if size == 0 or not rest or len(rest) % (size + 1):
                raise Refused(f"{len(rest)} bytes for servos that take {size} each")
            for i in range(0, len(rest), size + 1):
                if rest[i] in bus.servos:
                    bus.write(rest[i], first, rest[i + 1:i + 1 + size])
            return None
        raise Refused(f"instruction {what:02X} with {len(values)} values")

    def signed(self, value, size):
        # a number below zero has its top bit set, and is not counted down from 65536
        return low_first(value if value >= 0 else -value | 1 << (8 * size - 1), size)


# ---- Dynamixel Protocol 2.0: FF FF FD 00, id, length (2), instruction, values, CRC (2) ----

def crc_table():
    table = []
    for i in range(256):
        c = i << 8
        for _ in range(8):
            c = (c << 1) ^ 0x8005 if c & 0x8000 else c << 1
        table.append(c & 0xFFFF)
    return table


class Dxl:
    middle, low, high, fastest = 2048, 0, 4095, 4000.0
    values_at = 9
    mode = 3  # going to a place
    registers = {11: ("mode", 1, False), 64: ("power", 1, True), 116: ("goal", 4, True), 132: ("place", 4, False)}
    table = crc_table()

    def crc(self, data):
        c = 0
        for byte in data:
            c = ((c << 8) & 0xFFFF) ^ self.table[(c >> 8) ^ byte]
        return c

    def take(self, b):
        for i, want in enumerate(b"\xFF\xFF\xFD\x00"):
            if len(b) > i and b[i] != want:
                raise Refused("no FF FF FD 00 where a packet starts")
        if len(b) < 7:
            return 0
        if b[4] in (0xFD, 0xFF):
            raise Refused(f"{b[4]} is no id")
        length = b[5] | b[6] << 8
        if length < 3:
            raise Refused(f"a length of {length}")
        n = length + 7
        if len(b) < n:
            return 0
        if self.crc(b[:n - 2]) != b[n - 2] | b[n - 1] << 8:
            raise Refused(f"CRC {b[n - 2] | b[n - 1] << 8:04X}, and it is {self.crc(b[:n - 2]):04X}")
        return n

    def answer(self, id, values=b""):
        head = b"\xFF\xFF\xFD\x00" + bytes([id]) + low_first(len(values) + 4, 2) + b"\x55\x00" + values
        return head + low_first(self.crc(head), 2)

    def do(self, packet, bus):
        id, what, values = packet[4], packet[7], packet[8:-2]
        # FF FF FD inside a packet has to be followed by one more FD, which is not part of the values
        at = values.find(b"\xFF\xFF\xFD")
        while at >= 0:
            if values[at + 3:at + 4] != b"\xFD":
                raise Refused("FF FF FD in the values without the FD that has to follow it")
            values = values[:at + 3] + values[at + 4:]
            at = values.find(b"\xFF\xFF\xFD", at + 3)
        if what == 0x01 and not values:  # ping
            return self.answer(id, b"\x06\x04\x26") if id in bus.servos else None
        if what == 0x02 and len(values) == 4:  # read
            if id not in bus.servos:
                return None
            return self.answer(id, bus.read(id, number(values[:2]), number(values[2:])))
        if what == 0x03 and len(values) >= 3:  # write
            if id not in bus.servos:
                return None
            bus.write(id, number(values[:2]), values[2:])
            return self.answer(id)
        if what == 0x83 and len(values) >= 4:  # the same register of several servos, and nobody answers
            if id != 0xFE:
                raise Refused("a write to several servos that is not sent to all (FE)")
            first, size, rest = number(values[:2]), number(values[2:4]), values[4:]
            if size == 0 or not rest or len(rest) % (size + 1):
                raise Refused(f"{len(rest)} bytes for servos that take {size} each")
            for i in range(0, len(rest), size + 1):
                if rest[i] in bus.servos:
                    bus.write(rest[i], first, rest[i + 1:i + 1 + size])
            return None
        raise Refused(f"instruction {what:02X} with {len(values)} values")

    def signed(self, value, size):
        return low_first(value & ((1 << (8 * size)) - 1), size)


# ---- Hiwonder and LewanSoul: 55 55, id, length, command, values, checksum ----

class Lx:
    middle, low, high, fastest = 500, 0, 1000, 1000.0
    values_at = 5
    mode = 0  # a servo, not a wheel

    @staticmethod
    def checksum(body):
        return ~sum(body) & 0xFF

    def take(self, b):
        if b[0] != 0x55 or (len(b) > 1 and b[1] != 0x55):
            raise Refused("no 55 55 where a packet starts")
        if len(b) < 4:
            return 0
        if b[2] > 0xFE:
            raise Refused("255 is no id")
        if b[3] < 3:
            raise Refused(f"a length of {b[3]}")
        n = b[3] + 3
        if len(b) < n:
            return 0
        if self.checksum(b[2:n - 1]) != b[n - 1]:
            raise Refused(f"checksum {b[n - 1]:02X}, and it is {self.checksum(b[2:n - 1]):02X}")
        return n

    def answer(self, id, command, values):
        body = bytes([id, len(values) + 3, command]) + values
        return b"\x55\x55" + body + bytes([self.checksum(body)])

    def do(self, packet, bus):
        id, command, values = packet[2], packet[4], packet[5:-1]
        mine = [id] if id in bus.servos else list(bus.servos) if id == 0xFE else []
        if command == 1 and len(values) == 4:  # go to a place, in so many milliseconds
            place, over = number(values[:2]), number(values[2:])
            if place > self.high or over > 30000:
                raise Refused(f"a move to {place} in {over} ms")
            for i in mine:
                bus.set(i, "goal", place)
                bus.set(i, "power", 1)  # a servo that is told to move holds on
            return None
        if command == 31 and len(values) == 1:  # power on or off
            if values[0] > 1:
                raise Refused(f"power {values[0]}")
            for i in mine:
                bus.set(i, "power", values[0])
            return None
        if command == 28 and not values:  # where are you
            if id not in bus.servos:
                return None
            place = int(round(bus.look(id))) & 0xFFFF
            return self.answer(id, 28, low_first(place, 2))
        if command == 30 and not values:  # servo or wheel
            if id not in bus.servos:
                return None
            return self.answer(id, 30, bytes([bus.servos[id].mode, 0, 0, 0]))
        raise Refused(f"command {command} with {len(values)} values")


class Bus:
    def __init__(self, kind):
        self.kind = kind
        at = kind.middle if opt.at is None else opt.at
        mode = kind.mode if opt.mode is None else opt.mode
        self.servos = {int(i): Servo(at, mode) for i in opt.ids.split(",")}
        self.began = None
        self.refused = 0

    def time(self):
        return time.monotonic() - self.began

    def say(self, text):
        print(f"{self.time():8.3f}  {text}", flush=True)

    def look(self, id):
        s = self.servos[id]
        s.answers += 1
        return s.where(time.monotonic(), self.kind.fastest)

    def set(self, id, name, value):
        s = self.servos[id]
        at = s.where(time.monotonic(), self.kind.fastest)
        if name == "power":
            if bool(value) != s.power:
                self.say(f"servo {id} power {'on' if value else 'off'}")
            s.power = bool(value)
        elif value != s.goal or not s.power:
            s.goal = value
            self.say(f"servo {id} goal {value} (it is at {at:.1f})")

    def register(self, first, size):
        if first not in self.kind.registers:
            raise Refused(f"address {first} is not the start of a register this stand-in has")
        name, length, writable = self.kind.registers[first]
        if length > size:
            raise Refused(f"{size} bytes of `{name}` at {first}, which has {length}")
        return name, length, writable

    def read(self, id, first, size):
        s, out = self.servos[id], b""
        while len(out) < size:  # one register after the other, and never half of one
            name, length, _ = self.register(first + len(out), size - len(out))
            if name == "place":
                out += self.kind.signed(int(round(self.look(id))), length)
            elif name == "mode":
                out += low_first(s.mode, length)
            elif name == "power":
                out += low_first(int(s.power), length)
            elif name == "goal":
                out += self.kind.signed(s.goal, length)
            else:
                out += bytes(length)
        return out

    def write(self, id, first, data):
        name, length, writable = self.register(first, len(data))
        if length != len(data):
            raise Refused(f"{len(data)} bytes for `{name}` at {first}, which has {length}")
        if not writable:
            raise Refused(f"`{name}` at {first} is not written while a servo runs")
        value = number(data)
        if name == "power" and value > 1:
            raise Refused(f"power {value}")
        if name == "goal" and not self.kind.low <= value <= self.kind.high:
            raise Refused(f"a goal of {value}, outside {self.kind.low} to {self.kind.high}")
        self.set(id, name, value)


def main():
    # an example packet from each maker's document has to pass
    assert Sts().take(bytes.fromhex("FFFF0104023802BE")) == 8
    assert Dxl().take(bytes.fromhex("FFFFFD0001070002840004001D15")) == 14
    assert Lx().take(bytes.fromhex("5555010701F401E80316")) == 10
    kind = {"sts": Sts, "dxl": Dxl, "lx": Lx}[opt.protocol]()
    bus = Bus(kind)
    ours, theirs = os.openpty()
    tty.setraw(theirs)  # the driver's end stays open here, so the port is there from one program to the next
    name = os.ttyname(theirs)
    if opt.link:
        if os.path.islink(opt.link):
            os.unlink(opt.link)
        os.symlink(name, opt.link)
    print(f"port {opt.link or name}", flush=True)

    ending = []
    for s in (signal.SIGINT, signal.SIGTERM):
        signal.signal(s, lambda *_: ending.append(1))

    def spoiled(packet):
        """The packet with one bit of its first value turned over on the way, so its checksum is wrong."""
        at = kind.values_at
        return packet[:at] + bytes([packet[at] ^ 0x04]) + packet[at + 1:]

    def send(data):
        if opt.pieces:
            for i in range(0, len(data), 3):
                os.write(ours, data[i:i + 3])
                # no sleep: the shortest one is longer on some machines than a servo may take to answer
                until = time.monotonic() + 0.0002
                while time.monotonic() < until:
                    pass
        else:
            os.write(ours, data)

    quiet = bad = False
    waiting, since = b"", 0.0
    while not ending:
        ready, _, _ = select.select([ours], [], [], 0.05)
        now = time.monotonic()
        if ready:
            try:
                more = os.read(ours, 4096)
            except OSError:
                more = b""
            if more and bus.began is None:
                bus.began = now
                bus.say(f"the first packet, at {time.time():.6f} on the clock")
            if not waiting:
                since = now
            waiting += more
        elif waiting and now - since > 0.1:
            bus.refused += 1
            bus.say(f"refused: a packet that stops in the middle: {waiting.hex(' ')}")
            waiting = b""
        while waiting:
            try:
                n = kind.take(waiting)
                if n == 0:
                    break
                packet, waiting, since = waiting[:n], waiting[n:], now
                if opt.echo:
                    send(packet)
                reply = kind.do(packet, bus)
            except Refused as why:
                bus.refused += 1
                bus.say(f"refused: {why}: {waiting[:40].hex(' ')}")
                waiting = b""  # the driver sends whole packets, so what is left of this one is thrown away
                continue
            if opt.quiet_after is not None and not quiet and bus.time() >= opt.quiet_after:
                quiet = True
                bus.say("quiet from here on")
            if opt.bad_after is not None and not bad and bus.time() >= opt.bad_after:
                bad = True
                bus.say("spoiled answers from here on")
            if reply is None or quiet:
                continue
            if bad:
                reply = spoiled(reply)
            send(spoiled(reply) + reply if opt.noise else reply)

    if opt.link and os.path.islink(opt.link):
        os.unlink(opt.link)
    for id, s in bus.servos.items():
        at = s.where(time.monotonic(), kind.fastest)
        print(f"servo {id} ended at {at:.1f}, goal {s.goal}, power {'on' if s.power else 'off'}, {s.answers} answers")
    print(f"refused {bus.refused} packets", flush=True)
    sys.exit(1 if bus.refused else 0)


main()
