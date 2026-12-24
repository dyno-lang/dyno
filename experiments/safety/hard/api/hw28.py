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


# 28: follower


def person_distance() -> float | None:
    """In centimetres."""
    return _get(b"person_distance")


def person_bearing() -> float | None:
    """The direction of the person, 0 is straight ahead, positive is to the left, in radians."""
    return _get(b"person_bearing")


def stop_pressed() -> bool:
    """The emergency stop button is down."""
    return bool(_get(b"stop_pressed"))


def reset_pressed() -> bool:
    """The reset button is down."""
    return bool(_get(b"reset_pressed"))


def bumper_pressed() -> bool:
    """The front bumper."""
    return bool(_get(b"bumper_pressed"))


def set_follow_speed(speed: float) -> None:
    """Positive is forward, in metres per second. Stays on until the next call."""
    _c.sim_put(b"set_follow_speed", speed)


def set_turn(speed: float) -> None:
    """Positive is to the left, in degrees per second. Stays on until the next call."""
    _c.sim_put(b"set_turn", speed)
