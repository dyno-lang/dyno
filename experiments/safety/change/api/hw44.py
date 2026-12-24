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


# 25: forklift


def drive_distance() -> float:
    """How far to drive, in metres."""
    return float(_get(b"drive_distance"))


def wheel_turns() -> float:
    """How far the wheel has turned, starts at 0, in turns."""
    return float(_get(b"wheel_turns"))


def target_fork_height() -> float:
    """In centimetres."""
    return float(_get(b"target_fork_height"))


def fork_height() -> float:
    """In millimetres."""
    return float(_get(b"fork_height"))


def load_mass() -> float:
    """The mass on the fork, in kilograms."""
    return float(_get(b"load_mass"))


def obstacle_distance() -> float | None:
    """How far it is to the next thing in front, in centimetres."""
    return _get(b"obstacle_distance")


def driver_seated() -> bool:
    return bool(_get(b"driver_seated"))


def set_drive(speed: float) -> None:
    """Positive is forward, in metres per second. Stays on until the next call."""
    _c.sim_put(b"set_drive", speed)


def set_fork(speed: float) -> None:
    """Positive is up, in millimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_fork", speed)
