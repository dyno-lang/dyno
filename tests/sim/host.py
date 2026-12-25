# The robot of crane.dy, with physics that are made up: the rope follows the
# winch. `python host.py <folder with crane.py> <what>` tries one thing.
import signal
import sys
import time

sys.path.insert(0, sys.argv[1])
import crane

what = sys.argv[2]
STEP = 0.001


class World:
    steps = 0        # the clock counts whole steps, so every run has the same times
    rope = 0.2
    most = 0.2       # the most rope that was ever out
    speed = 0.0
    door = True
    quiet = False    # the sensor of the rope
    sent = []        # what the winch got, and when
    lamp = None
    brake = None

    @property
    def now(self):
        return self.steps * STEP


w = World()


def run(seconds):
    until = w.now + seconds
    while w.now < until:
        w.rope += w.speed * STEP
        w.most = max(w.most, w.rope)
        w.steps += 1
        if what == "plain":
            script()


door_opened = quiet_from = None


def script():
    """Things that happen around the program while it runs `main`."""
    global door_opened, quiet_from
    coming_in = w.speed < 0
    if coming_in and door_opened is None and w.rope < 1.9:
        w.door = False
        door_opened = w.now
    if door_opened is not None and w.now >= door_opened + 1.5:
        w.door = True
    if w.speed > 0 and door_opened is not None and quiet_from is None and w.now > door_opened + 2.3:
        w.quiet = True
        quiet_from = w.now


def winch(v):
    w.speed = v
    w.sent.append((w.now, v))


def set_lamp(level):
    w.lamp = level


def set_brake(on):
    w.brake = on


def first(value, after):
    """When the winch first got this value after that moment."""
    return next(t for t, v in w.sent if t >= after and v == value)


def give(but=()):
    crane.time(now=lambda: w.now, sleep=run)
    crane.sensor("rope", lambda: None if w.quiet else w.rope)
    crane.sensor("door_closed", lambda: w.door)
    crane.sensor("load", lambda side: 10.0 * side if side < 2 else None)
    crane.sensor("seen", lambda: (1.0, 2.0, 3.0))
    crane.sensor("mount", lambda: (0.1, 0.0, 0.3, 0.0, 0.0, 0.0, 1.0))
    if "winch" not in but:
        crane.motor("winch", winch)
    crane.motor("lamp", set_lamp)
    crane.motor("brake", set_brake)


if what == "plain":
    give()
    crane.main()
    sys.stdout.flush()
    print("the rope is out %.1f m after %.1f s" % (w.rope, w.now))
    # the rule stopped the winch at two metres, at its next look 5 ms later at most
    print("never past 2 m:", 2.0 <= w.most < 2.003)
    # the door opened in the middle of a wait, and the winch stopped by itself
    print("stopped when the door opened:", 0 <= first(0.0, door_opened) - door_opened <= 0.006)
    # a reading is good for 100 ms of the simulator's time, and then the rule has none
    late = first(0.0, quiet_from) - quiet_from
    print("stopped when the reading was old:", 0.095 <= late <= 0.106)
    print("the brake at the end:", w.brake)
    try:
        crane.main()
    except RuntimeError as e:
        print("again:", e)

elif what == "exports":
    give()
    print("lower:", crane.lower(0.3), w.speed)
    print("more than it may:", crane.lower(9.0), w.speed)
    print("length:", crane.length())
    print("heavy:", crane.heavy(1), crane.heavy(2))
    print("spot:", tuple(round(x, 3) for x in crane.spot()))
    print("light:", crane.light(7), w.lamp)
    for _ in range(100):
        run(0.01)
        crane.dyno_look()
    print("after a second: %.1f m" % w.rope)
    w.door = False
    run(0.01)
    crane.dyno_look()
    print("the door is open:", w.speed, crane.lower(0.3))
    crane.dyno_stop()
    print("stopped:", crane.lower(-0.1), w.lamp)

elif what == "panic":
    give()
    crane.release()
    print("lower:", crane.lower(0.3), w.speed, w.brake)
    try:
        crane.third(7)
    except crane.Panic as e:
        print("panic:", e)
    print("the winch and the brake:", w.speed, w.brake)
    try:
        crane.lower(0.3)
    except RuntimeError as e:
        print("after it:", e)
    crane.dyno_stop()
    print("python goes on")

elif what == "motor":
    # a motor's function raises. The other motors still get their `off` values
    give()

    def stiff(v):
        if v > 0.4:
            raise OSError("the winch is jammed")
        winch(v)

    crane.motor("winch", stiff)
    crane.release()
    print("light:", crane.light(2), w.lamp, w.brake)
    try:
        crane.lower(0.5)
    except OSError as e:
        print("raised:", e)
    print("the winch, the lamp and the brake:", w.speed, w.lamp, w.brake)

elif what == "dead":
    # a motor's function that raises every time, for its `off` value too
    give()

    def dead(v):
        raise OSError("no winch")

    crane.motor("winch", dead)
    crane.release()
    print("light:", crane.light(2), w.lamp, w.brake)
    try:
        crane.lower(0.3)
    except OSError as e:
        print("raised:", e)
    print("the lamp and the brake:", w.lamp, w.brake)

elif what == "leave":
    # Python ends with a motor on
    give()

    def loud(v):
        print("the winch gets", v)

    crane.motor("winch", loud)
    crane.lower(0.3)

elif what == "raise":
    # a sensor raises in the middle of `main`
    give()

    def rope():
        if w.now > 0.5:
            raise ValueError("the simulator lost the rope")
        return w.rope

    crane.sensor("rope", rope)
    try:
        crane.main()
    except ValueError as e:
        print("raised:", e)
    print("the winch at %.1f s: %s" % (w.now, w.speed))
    try:
        crane.length()
    except RuntimeError as e:
        print("after it:", e)

elif what == "interrupt":
    # Ctrl+C while the program waits
    give()

    def wait(seconds):
        if w.now > 0.5:
            signal.raise_signal(signal.SIGINT)
        run(seconds)

    crane.time(now=lambda: w.now, sleep=wait)
    try:
        crane.main()
    except KeyboardInterrupt:
        print("interrupted")
    print("the winch at %.1f s: %s" % (w.now, w.speed))

elif what == "missing":
    give(but=["winch"])
    try:
        crane.main()
    except RuntimeError as e:
        print("missing:", e)
    try:
        crane.motor("winsh", winch)
    except ValueError as e:
        print("wrong name:", e)
    # nothing ran yet, so it can still be given
    crane.motor("winch", winch)
    print("lower:", crane.lower(0.3), w.speed)

elif what == "away":
    # a motor is on, and Python lets the simulator run without a call
    give()
    print("lower:", crane.lower(0.3))
    run(0.09)
    crane.dyno_look()
    print("90 ms are fine:", w.speed)
    run(0.3)
    try:
        crane.dyno_look()
    except crane.Stuck as e:
        print("stuck:", e)
    print("the winch:", w.speed)

elif what == "off":
    # with no motor on, the simulator can run as long as it likes
    give()
    print("lower:", crane.lower(0.3), crane.lower(0.0))
    run(5.0)
    print("length:", round(crane.length(), 3))

elif what == "coarse":
    # a simulator whose step is a quarter of a second
    give()

    def jump(seconds):
        w.steps += 250

    crane.time(now=lambda: w.now, sleep=jump)
    try:
        crane.main()
    except crane.Stuck as e:
        print("stuck:", e)
    print("the winch:", w.speed)

elif what == "still":
    # a wait that doesn't let the simulator run
    give()
    crane.time(now=lambda: w.now, sleep=lambda seconds: None)
    try:
        crane.wait(0.5)
    except RuntimeError as e:
        print("still:", e)

elif what == "step":
    # a wait that takes one step and comes back is asked again
    give()
    calls = []

    def one(seconds):
        calls.append(seconds)
        w.steps += 1

    crane.time(now=lambda: w.now, sleep=one)
    crane.wait(0.5)
    print("waited: %.3f s in %d steps" % (w.now, len(calls)))

elif what == "slow":
    # A step that takes long on the computer is no time on the simulator's
    # clock. On a robot a tenth of a second like this one ends the program.
    give()
    slept = []

    def slowly(seconds):
        if w.speed != 0 and not slept:
            time.sleep(0.3)
            slept.append(w.now)
        run(seconds)

    crane.time(now=lambda: w.now, sleep=slowly)
    print("lower:", crane.lower(0.3))
    crane.wait(0.2)
    print("waited through it:", len(slept), w.speed, round(w.now, 2))

elif what == "none":
    give()
    crane.sensor("door_closed", lambda: None)
    try:
        crane.lower(0.3)
    except ValueError as e:
        print("none:", e)
    print("the winch:", w.speed)

elif what == "back":
    # a simulator that was set back to its start
    give()
    crane.wait(0.5)
    print("length:", crane.length())
    w.steps = 0
    try:
        crane.length()
    except crane.Panic as e:
        print("panic:", e)

elif what == "inside":
    # a function of the program's can't call the program
    give()
    crane.sensor("door_closed", lambda: crane.length() is not None)
    try:
        crane.lower(0.3)
    except RuntimeError as e:
        print("inside:", e)

elif what == "decorated":
    give()

    @crane.sensor("door_closed")
    def door():
        return False

    @crane.motor("lamp")
    def lamp(level):
        w.lamp = level * 10

    print("the door is open:", crane.lower(0.3), door(), crane.light(2), w.lamp)

elif what == "both":
    # two programs in one Python, each with its own motors and its own end
    import other

    theirs = World()
    theirs.sent = []
    other.time(now=lambda: w.now, sleep=run)
    other.sensor("rope", lambda: theirs.rope)
    other.sensor("door_closed", lambda: True)
    other.sensor("load", lambda side: None)
    other.sensor("seen", lambda: None)
    other.sensor("mount", lambda: None)
    other.motor("winch", lambda v: theirs.sent.append(v))
    other.motor("lamp", lambda level: None)
    other.motor("brake", lambda on: None)
    give()
    print("both lower:", crane.lower(0.3), other.lower(-0.2), w.speed, theirs.sent)
    try:
        other.third(5)
    except other.Panic as e:
        print("one panics:", e)
    print("its winch:", theirs.sent)
    print("the other goes on:", crane.lower(0.1), w.speed)

elif what == "two":
    # a place with two numbers
    give()
    crane.sensor("seen", lambda: (1.0, 2.0))
    try:
        crane.spot()
    except ValueError as e:
        print("two numbers:", e)

elif what == "text":
    # a reading that is no number
    give()
    crane.sensor("rope", lambda: "long")
    try:
        crane.length()
    except TypeError as e:
        print("no number:", type(e).__name__)
