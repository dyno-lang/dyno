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


# 26: doser


def ph() -> float | None:
    """The pH of the water."""
    return _get(b"ph")


def acid_given() -> float:
    """How much acid has gone in since the start, in millilitres."""
    return float(_get(b"acid_given"))


def stirrer_speed() -> float:
    """How fast the stirrer really turns, in turns per minute."""
    return float(_get(b"stirrer_speed"))


def water_depth() -> float:
    """In millimetres."""
    return float(_get(b"water_depth"))


def set_acid(rate: float) -> None:
    """In millilitres per second. Stays on until the next call."""
    _c.sim_put(b"set_acid", rate)


def set_stirrer(percent: int) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_stirrer", percent)
