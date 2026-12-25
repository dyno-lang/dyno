#!/usr/bin/env python3
"""A stand-in for Pincer1's rosbridge, for trying pincer1.dy without the robot.

It speaks as much of the websocket and of rosbridge as pincer1_hw.c uses: it
takes ServosPosition messages on /servo_controller, moves a made-up servo there
over the time the message gives, and answers get_state with where that servo is,
after a wait like the one the real robot has over Wi-Fi.

  python3 standin.py [--port 9191] [--at 500] [--wall 560] [--quiet-after 3] [--hang-up-after 3]

--wall: the servo can't get past this count, as if something were in its way.
--quiet-after: from that many seconds on, the board stops answering.
--hang-up-after: the link is closed then.

Everything that comes in is printed with its time, and at the end what the
servo was told: how far, and how fast at most.
"""
import argparse
import base64
import hashlib
import json
import random
import socket
import struct
import threading
import time

p = argparse.ArgumentParser()
p.add_argument("--port", type=int, default=9191)
p.add_argument("--at", type=float, default=500)
p.add_argument("--wall", type=float)
p.add_argument("--quiet-after", type=float)
p.add_argument("--hang-up-after", type=float)
p.add_argument("--wait", type=float, default=0.06, help="seconds an answer takes, about")
opt = p.parse_args()

lock = threading.Lock()
servo = {"at": opt.at, "from": opt.at, "to": opt.at, "since": 0.0, "over": 0.1}
told = []  # (time, position)


def where(now):
    with lock:
        part = min(1.0, (now - servo["since"]) / servo["over"]) if servo["over"] > 0 else 1.0
        at = servo["from"] + (servo["to"] - servo["from"]) * part
        if opt.wall is not None:
            at = min(at, opt.wall) if opt.at <= opt.wall else max(at, opt.wall)
        servo["at"] = at
        return at


def read(conn, n):
    data = b""
    while len(data) < n:
        more = conn.recv(n - len(data))
        if not more:
            raise ConnectionError
        data += more
    return data


def hear(conn):
    head = read(conn, 2)
    n = head[1] & 0x7F
    if n == 126:
        n = struct.unpack(">H", read(conn, 2))[0]
    elif n == 127:
        n = struct.unpack(">Q", read(conn, 8))[0]
    mask = read(conn, 4) if head[1] & 0x80 else b"\0\0\0\0"
    body = bytes(b ^ mask[i % 4] for i, b in enumerate(read(conn, n)))
    return head[0] & 0x0F, body


def say(conn, text):
    body = text.encode()
    head = bytes([0x81]) + (bytes([len(body)]) if len(body) < 126 else bytes([126]) + struct.pack(">H", len(body)))
    conn.sendall(head + body)


def serve(conn, began):
    ask = b""
    while b"\r\n\r\n" not in ask:
        ask += conn.recv(1)
    key = [l.split(b":", 1)[1].strip() for l in ask.split(b"\r\n") if l.lower().startswith(b"sec-websocket-key")][0]
    accept = base64.b64encode(hashlib.sha1(key + b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest())
    conn.sendall(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: " + accept + b"\r\n\r\n")
    if opt.hang_up_after is not None:
        threading.Timer(opt.hang_up_after, conn.close).start()
    while True:
        kind, body = hear(conn)
        if kind == 8:
            return
        if kind != 1:
            continue
        now = time.monotonic()
        t = now - began
        msg = json.loads(body)
        if msg["op"] == "advertise":
            print(f"{t:7.3f}  advertise {msg['topic']}", flush=True)
        elif msg["op"] == "publish":
            for row in msg["msg"]["position"]:
                at = where(now)
                with lock:
                    servo.update({"from": at, "to": float(row["position"]), "since": now, "over": float(msg["msg"]["duration"])})
                told.append((t, float(row["position"])))
                print(f"{t:7.3f}  servo {row['id']} to {row['position']:.0f} in {msg['msg']['duration']} s (it is at {at:.1f})", flush=True)
        elif msg["op"] == "call_service":
            if opt.quiet_after is not None and t > opt.quiet_after:
                continue

            def answer(msg=msg):
                time.sleep(max(0.02, random.gauss(opt.wait, opt.wait / 3)))
                at = where(time.monotonic())
                row = {"present_id": [], "target_id": [], "position": [int(round(at))], "offset": [], "voltage": [], "temperature": [], "position_limit": [], "voltage_limit": [], "max_temperature_limit": [], "enable_torque": [], "save_offset": [], "stop": []}
                try:
                    say(conn, json.dumps({"op": "service_response", "service": msg["service"], "values": {"success": True, "state": [row]}, "result": True, "id": msg["id"]}))
                except OSError:
                    pass

            threading.Thread(target=answer, daemon=True).start()


def report():
    if not told:
        print("the servo was told nothing")
        return
    places = [p for _, p in told]
    fastest = max((abs(b[1] - a[1]) / (b[0] - a[0]) for a, b in zip(told, told[1:]) if b[0] - a[0] > 0.01), default=0.0)
    step = max((abs(b - a) for a, b in zip(places, places[1:])), default=0.0)
    print(f"told {len(told)} times, from {min(places):.0f} to {max(places):.0f} counts, biggest step {step:.0f}, fastest {fastest:.0f} counts/s ({fastest / 238.732:.2f} rad/s)")
    print(f"the servo ended at {where(time.monotonic() + 1):.0f} counts")


server = socket.socket()
server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
server.bind(("127.0.0.1", opt.port))
server.listen(1)
print(f"a made-up robot at ws://127.0.0.1:{opt.port}, servo at {opt.at:.0f}", flush=True)
conn, _ = server.accept()
began = time.monotonic()
try:
    serve(conn, began)
except (ConnectionError, OSError):
    pass
print(f"{time.monotonic() - began:7.3f}  the program is gone", flush=True)
time.sleep(0.5)
report()
