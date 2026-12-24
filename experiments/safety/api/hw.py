"""The hardware. `None` means that a sensor gave no reading."""
import ctypes, os

_c = ctypes.CDLL(os.environ["SIM_LIB"])
for _n in ("sim_now", "sim_target", "sim_angle", "sim_current"):
    getattr(_c, _n).restype = ctypes.c_double
for _n in ("sim_distance", "sim_estop", "sim_reset", "sim_temperature"):
    getattr(_c, _n).restype = ctypes.c_bool
_c.sim_set.argtypes = _c.sim_sleep.argtypes = [ctypes.c_double]


def _maybe(f):
    v = ctypes.c_double()
    return v.value if f(ctypes.byref(v)) else None


def now() -> float:
    """Time since the start, in seconds."""
    return _c.sim_now()


def sleep(seconds: float) -> None:
    """Waits."""
    _c.sim_sleep(seconds)


# elbow


def read_target() -> float:
    """The angle the planner asks for, in radians."""
    return _c.sim_target()


def read_angle() -> float:
    """The angle of the joint, in degrees."""
    return _c.sim_angle()


def set_joint_speed(speed: float) -> None:
    """Turns the joint, in degrees per second. Stays on until the next call."""
    _c.sim_set(speed)


# rover


def read_distance() -> float | None:
    """The distance to the wall, in millimetres."""
    return _maybe(_c.sim_distance)


def estop_pressed() -> bool:
    return _c.sim_estop()


def reset_pressed() -> bool:
    return _c.sim_reset()


def set_drive_speed(speed: float) -> None:
    """Drives forward, in metres per second. Stays on until the next call."""
    _c.sim_set(speed)


# pump


def requested_power() -> int:
    """What the operator asks for, in percent. Can be any number."""
    return _c.sim_request()


def read_temperature() -> float | None:
    """The temperature of the motor, in degrees Celsius."""
    return _maybe(_c.sim_temperature)


def read_current() -> float:
    """The current through the motor, in milliamperes."""
    return _c.sim_current()


def set_power(percent: int) -> None:
    """Runs the pump, in percent. Stays on until the next call."""
    _c.sim_set(percent)
