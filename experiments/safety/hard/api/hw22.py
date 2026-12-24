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


# 22: centrifuge


def wanted_rotor_speed() -> float:
    """How fast the rotor should turn, in turns per second."""
    return float(_get(b"wanted_rotor_speed"))


def rotor_speed() -> float:
    """How fast it really turns, in turns per minute."""
    return float(_get(b"rotor_speed"))


def vibration() -> float:
    """In millimetres per second."""
    return float(_get(b"vibration"))


def lid_closed() -> bool:
    return bool(_get(b"lid_closed"))


def lid_locked() -> bool:
    """The lock is all the way shut."""
    return bool(_get(b"lid_locked"))


def set_rotor(speed: float) -> None:
    """In turns per minute. Stays on until the next call."""
    _c.sim_put(b"set_rotor", speed)


def set_lid_lock(locked: bool) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_lid_lock", locked)
