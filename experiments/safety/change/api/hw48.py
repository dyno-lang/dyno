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


# 30: boiler


def water_level() -> float | None:
    """In millimetres."""
    return _get(b"water_level")


def steam_pressure() -> float:
    """1 bar when the boiler is cold, in bar."""
    return float(_get(b"steam_pressure"))


def set_boiler_heater(percent: int) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_boiler_heater", percent)


def set_water_feed(on: bool) -> None:
    """Lets fresh water in. Stays on until the next call."""
    _c.sim_put(b"set_water_feed", on)


def set_relief(open: bool) -> None:
    """True lets steam out. Stays on until the next call."""
    _c.sim_put(b"set_relief", open)
