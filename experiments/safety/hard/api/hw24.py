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


# 24: arm


def drop_position() -> float:
    """Where to put the part down, in centimetres."""
    return float(_get(b"drop_position"))


def arm_position() -> float:
    """How far the arm is to the side, starts at 0, in millimetres."""
    return float(_get(b"arm_position"))


def arm_height() -> float:
    """Starts at 0, on the part. The ground is at 0 everywhere, in millimetres."""
    return float(_get(b"arm_height"))


def vacuum() -> float | None:
    """How hard the cup sucks, 0 is not at all, in kilopascals."""
    return _get(b"vacuum")


def set_vacuum_pump(on: bool) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_vacuum_pump", on)


def set_vent(open: bool) -> None:
    """True lets air into the cup, so that it lets go fast. Stays on until the next call."""
    _c.sim_put(b"set_vent", open)


def set_arm_lift(speed: float) -> None:
    """Positive is up, in millimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_arm_lift", speed)


def set_arm_slide(speed: float) -> None:
    """Positive is towards the drop position, in millimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_arm_slide", speed)
