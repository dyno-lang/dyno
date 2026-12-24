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


# 21: burner


def heat_wanted() -> bool:
    """The house asks for heat."""
    return bool(_get(b"heat_wanted"))


def draft() -> float | None:
    """How hard the fan blows air through the burner, in pascals."""
    return _get(b"draft")


def flame_seen() -> bool:
    return bool(_get(b"flame_seen"))


def water_temperature() -> float | None:
    """In degrees Celsius."""
    return _get(b"water_temperature")


def set_burner_fan(percent: int) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_burner_fan", percent)


def set_igniter(on: bool) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_igniter", on)


def set_gas(percent: int) -> None:
    """How far the gas valve is open. Stays on until the next call."""
    _c.sim_put(b"set_gas", percent)
