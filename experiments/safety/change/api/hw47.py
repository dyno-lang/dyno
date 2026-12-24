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


# 29: joint


def target_joint_angle() -> float:
    """Where the joint should go. Changes, in radians."""
    return float(_get(b"target_joint_angle"))


def target_time() -> float:
    """When that target came in, on the same clock as `now`, in milliseconds."""
    return float(_get(b"target_time"))


def joint_angle() -> float:
    """In degrees."""
    return float(_get(b"joint_angle"))


def joint_torque() -> float:
    """How hard the joint is loaded, in newton metres."""
    return float(_get(b"joint_torque"))


def motor_temperature() -> float | None:
    """In degrees Celsius."""
    return _get(b"motor_temperature")


def set_joint_speed(speed: float) -> None:
    """In degrees per second. Stays on until the next call."""
    _c.sim_put(b"set_joint_speed", speed)
