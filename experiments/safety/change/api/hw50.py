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


# 32: welder


def seam_length() -> float:
    """How long the seam should be, in centimetres."""
    return float(_get(b"seam_length"))


def torch_position() -> float:
    """How far along the seam the torch is, starts at 0, in millimetres."""
    return float(_get(b"torch_position"))


def gas_flow() -> float:
    """How much shielding gas flows, in litres per minute."""
    return float(_get(b"gas_flow"))


def arc_burning() -> bool:
    return bool(_get(b"arc_burning"))


def curtain_closed() -> bool:
    """The curtain that protects people's eyes."""
    return bool(_get(b"curtain_closed"))


def set_torch(on: bool) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_torch", on)


def set_gas_valve(open: bool) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_gas_valve", open)


def set_torch_speed(speed: float) -> None:
    """In millimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_torch_speed", speed)
