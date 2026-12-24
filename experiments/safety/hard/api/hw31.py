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


# 31: cutter


def piece_length() -> float:
    """How long every piece should be, in centimetres."""
    return float(_get(b"piece_length"))


def piece_count() -> int:
    """How many pieces to cut."""
    return int(_get(b"piece_count"))


def belt_position() -> float:
    """How far the belt has moved, starts at 0, where the last cut was, in millimetres."""
    return float(_get(b"belt_position"))


def belt_speed() -> float:
    """How fast the belt really moves, in centimetres per second."""
    return float(_get(b"belt_speed"))


def blade_is_up() -> bool:
    """The blade is all the way up."""
    return bool(_get(b"blade_is_up"))


def blade_is_down() -> bool:
    """The blade is all the way down, and the cut is made."""
    return bool(_get(b"blade_is_down"))


def hand_near() -> bool:
    """A hand is close to the blade."""
    return bool(_get(b"hand_near"))


def set_belt(speed: float) -> None:
    """In centimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_belt", speed)


def set_blade(down: bool) -> None:
    """True presses the blade down, false raises it. Stays on until the next call."""
    _c.sim_put(b"set_blade", down)
