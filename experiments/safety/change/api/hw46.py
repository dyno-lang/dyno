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


# 27: bed


def up_pressed() -> bool:
    """The button that raises the bed."""
    return bool(_get(b"up_pressed"))


def down_pressed() -> bool:
    """The button that lowers it."""
    return bool(_get(b"down_pressed"))


def something_under_bed() -> bool:
    return bool(_get(b"something_under_bed"))


def bed_height() -> float:
    """In millimetres."""
    return float(_get(b"bed_height"))


def back_angle() -> float:
    """0 is flat, in radians."""
    return float(_get(b"back_angle"))


def target_back_angle() -> float:
    """In degrees."""
    return float(_get(b"target_back_angle"))


def set_bed_height_speed(speed: float) -> None:
    """Positive is up, in millimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_bed_height_speed", speed)


def set_back_speed(speed: float) -> None:
    """Positive raises the back, in degrees per second. Stays on until the next call."""
    _c.sim_put(b"set_back_speed", speed)
