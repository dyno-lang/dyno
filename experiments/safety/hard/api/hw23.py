"""The hardware. `None` means that a sensor gave no reading."""
import ctypes, os

_c = ctypes.CDLL(os.environ["SIM_LIB"])
_c.sim_now.restype = ctypes.c_double
_c.sim_get.restype = ctypes.c_bool
_c.sim_sleep.argtypes = [ctypes.c_double]
_c.sim_put.argtypes = [ctypes.c_char_p, ctypes.c_double]


def _get(name):
    v = ctypes.c_double()
    return v.value if _c.sim_get(name, ctypes.byref(v)) else None


def now() -> float:
    """Time since the computer started, in seconds."""
    return _c.sim_now()


def sleep(seconds: float) -> None:
    """Waits."""
    _c.sim_sleep(seconds)


# 23: drill


def hole_depth() -> float:
    """How deep the hole should be, in centimetres."""
    return float(_get(b"hole_depth"))


def drill_depth() -> float:
    """Where the tip of the drill is: 0 is the surface, positive is in the metal, in millimetres."""
    return float(_get(b"drill_depth"))


def spindle_speed() -> float:
    """How fast the drill really turns, in turns per minute."""
    return float(_get(b"spindle_speed"))


def drill_current() -> float:
    """The current through the spindle motor, in milliamperes."""
    return float(_get(b"drill_current"))


def coolant_flow() -> float:
    """In millilitres per second."""
    return float(_get(b"coolant_flow"))


def set_spindle(speed: float) -> None:
    """In turns per minute. Stays on until the next call."""
    _c.sim_put(b"set_spindle", speed)


def set_feed(speed: float) -> None:
    """Positive goes down into the metal, in millimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_feed", speed)


def set_coolant(on: bool) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_coolant", on)
