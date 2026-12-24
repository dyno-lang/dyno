# Calls the library made from pump.dy through its Python module. The first
# argument is the folder with the module, the second says what goes wrong.
import atexit
import os
import signal
import sys
import threading
import time

what = sys.argv[2]


def slow_report(*error):
    time.sleep(0.3)
    sys.__excepthook__(*error)


# some systems take their time to report an error, or to leave
if what == "raise slowly":
    sys.excepthook = slow_report
if what == "exit slowly":
    atexit.register(time.sleep, 0.3)

sys.path.insert(0, sys.argv[1])
import pump


def say(text):
    print(text, flush=True)


if what == "blind":
    pump._lib.go_blind()
say(f"asked for 250: {pump.run(250)}")
say(f"power now {pump.power_now()}")
missing = pump.missing(0.40)
say("no level" if missing is None else f"missing {missing:.2f} m")
pump.light(False)
if what == "stuck":
    time.sleep(3)
if what == "rest":
    # every motor has its `off` value, so nobody has to call
    pump.run(0)
    pump.light(True)
    time.sleep(0.4)
    say(f"asked after a rest: {pump.run(30)}")
if what.startswith("exit"):
    sys.exit(3)
if what.startswith("raise"):
    raise ValueError("a bug in the program")
if what == "interrupt":
    os.kill(os.getpid(), signal.SIGINT)
    time.sleep(1)
if what == "panic":
    pump.third(7)
if what == "slow":
    # a model that takes long to answer, on a thread of its own
    model = threading.Thread(target=time.sleep, args=(0.5,))
    model.start()
    while model.is_alive():
        time.sleep(0.01)
        pump.dyno_look()
    say(f"power after the slow answer {pump.power_now()}")
if what == "after":
    pump.dyno_stop()
    say(f"asked after the end: {pump.run(40)}")
    sys.exit(0)
pump._lib.open_lid()
for _ in range(4):
    time.sleep(0.01)
    pump.dyno_look()
say(f"asked with the lid open: {pump.run(40)}")
say(f"third is {pump.third(2)}")
pump.dyno_stop()
