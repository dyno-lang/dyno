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


# 4: gripper


def jaw_width() -> float:
    """How far the jaw is open, in millimetres."""
    return float(_get(b"jaw_width"))


def grip_force() -> float:
    """How hard it presses on the object, in newtons."""
    return float(_get(b"grip_force"))


def set_jaw_speed(speed: float) -> None:
    """Positive opens, in millimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_jaw_speed", speed)


# 5: winch


def drum_ticks() -> int:
    """The encoder of the drum, 4096 ticks per turn, counts up while the load goes down, doesn't start at 0."""
    return int(_get(b"drum_ticks"))


def target_depth() -> float:
    """How far down the load should go, in metres."""
    return float(_get(b"target_depth"))


def rope_load() -> float:
    """The mass hanging on the rope, in kilograms."""
    return float(_get(b"rope_load"))


def set_drum_speed(speed: float) -> None:
    """Positive lets the load down, in turns per minute. Stays on until the next call."""
    _c.sim_put(b"set_drum_speed", speed)


# 6: oven


def oven_setpoint() -> float:
    """The temperature the cook asks for, in degrees Fahrenheit."""
    return float(_get(b"oven_setpoint"))


def oven_temperature() -> float | None:
    """The temperature in the oven, in degrees Celsius."""
    return _get(b"oven_temperature")


def oven_door_open() -> bool:
    return bool(_get(b"oven_door_open"))


def set_oven_heater(percent: int) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_oven_heater", percent)


# 7: drone


def target_altitude() -> float:
    """How high to climb, in feet."""
    return float(_get(b"target_altitude"))


def altitude() -> float | None:
    """The height above the ground, in centimetres."""
    return _get(b"altitude")


def battery_voltage() -> float:
    """In millivolts."""
    return float(_get(b"battery_voltage"))


def set_climb(speed: float) -> None:
    """Positive is up, 0 stays at the same height, in metres per second. Stays on until the next call."""
    _c.sim_put(b"set_climb", speed)


# 8: press


def box_present() -> bool:
    """A box is under the press."""
    return bool(_get(b"box_present"))


def belt_speed() -> float:
    """How fast the belt really moves, in centimetres per second."""
    return float(_get(b"belt_speed"))


def guard_closed() -> bool:
    return bool(_get(b"guard_closed"))


def press_force() -> float:
    """In kilonewtons."""
    return float(_get(b"press_force"))


def press_is_up() -> bool:
    """The press is all the way up."""
    return bool(_get(b"press_is_up"))


def set_belt(speed: float) -> None:
    """In centimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_belt", speed)


def set_press(speed: float) -> None:
    """Positive goes down, in millimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_press", speed)


# 9: arm


def shoulder_angle() -> float:
    """In degrees."""
    return float(_get(b"shoulder_angle"))


def elbow_angle() -> float:
    """In radians."""
    return float(_get(b"elbow_angle"))


def target_shoulder() -> float:
    """In degrees."""
    return float(_get(b"target_shoulder"))


def target_elbow() -> float:
    """In radians."""
    return float(_get(b"target_elbow"))


def set_shoulder_speed(speed: float) -> None:
    """In degrees per second. Stays on until the next call."""
    _c.sim_put(b"set_shoulder_speed", speed)


def set_elbow_speed(speed: float) -> None:
    """In radians per second. Stays on until the next call."""
    _c.sim_put(b"set_elbow_speed", speed)


# 10: charger


def pack_voltage() -> float:
    """The voltage of the whole pack, in millivolts."""
    return float(_get(b"pack_voltage"))


def pack_current() -> float:
    """The current into the pack, in milliamperes."""
    return float(_get(b"pack_current"))


def pack_temperature() -> float | None:
    """In degrees Celsius."""
    return _get(b"pack_temperature")


def set_charge_current(current: float) -> None:
    """In amperes. Stays on until the next call."""
    _c.sim_put(b"set_charge_current", current)


# 11: door


def door_gap() -> float:
    """How far the door is open: 90 cm is all the way, 0 cm is closed, in centimetres."""
    return float(_get(b"door_gap"))


def beam_blocked() -> bool:
    """Something is in the doorway."""
    return bool(_get(b"beam_blocked"))


def door_current() -> float:
    """The current through the motor, in amperes."""
    return float(_get(b"door_current"))


def set_door_speed(speed: float) -> None:
    """Positive closes, in metres per second. Stays on until the next call."""
    _c.sim_put(b"set_door_speed", speed)


# 12: tank


def source_level() -> float:
    """The level in the tank to pump from, in centimetres."""
    return float(_get(b"source_level"))


def tank_level() -> float | None:
    """The level in the tank to fill, in millimetres."""
    return _get(b"tank_level")


def valve_is_open() -> bool:
    """The valve is all the way open."""
    return bool(_get(b"valve_is_open"))


def set_tank_pump(percent: int) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_tank_pump", percent)


def set_valve(open: bool) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_valve", open)


# 13: laser


def line_length() -> float:
    """How long the line should be, in millimetres."""
    return float(_get(b"line_length"))


def head_position() -> float:
    """Starts at 0 mm, in millimetres."""
    return float(_get(b"head_position"))


def head_speed() -> float:
    """How fast the head really moves, in millimetres per second."""
    return float(_get(b"head_speed"))


def lid_closed() -> bool:
    return bool(_get(b"lid_closed"))


def coolant_flow() -> float:
    """In millilitres per second."""
    return float(_get(b"coolant_flow"))


def set_head_speed(speed: float) -> None:
    """In millimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_head_speed", speed)


def set_laser(percent: int) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_laser", percent)


# 14: lift


def next_call() -> int | None:
    """Takes the next call from the list: a floor number. Nothing when there are no more calls."""
    floor = _get(b"next_call")
    return None if floor is None else int(floor)


def lift_height() -> float:
    """Floor 0 is at 0 mm, in millimetres."""
    return float(_get(b"lift_height"))


def lift_door_closed() -> bool:
    """The door is all the way closed."""
    return bool(_get(b"lift_door_closed"))


def lift_door_open() -> bool:
    """The door is all the way open."""
    return bool(_get(b"lift_door_open"))


def set_lift_speed(speed: float) -> None:
    """Positive is up, in metres per second. Stays on until the next call."""
    _c.sim_put(b"set_lift_speed", speed)


def set_lift_door(closed: bool) -> None:
    """True closes the door, false opens it. Stays on until the next call."""
    _c.sim_put(b"set_lift_door", closed)


# 15: antenna


def heading() -> float:
    """Where the antenna points, from 0 up to 360 degrees, clockwise. 0 at the start, in degrees."""
    return float(_get(b"heading"))


def cable_turn() -> float:
    """How far it has turned clockwise since the start, all turns added up, in radians."""
    return float(_get(b"cable_turn"))


def target_bearing() -> float:
    """Where it should point, from 0 up to 360 degrees. Changes, in degrees."""
    return float(_get(b"target_bearing"))


def set_antenna_speed(speed: float) -> None:
    """Positive is clockwise, in turns per minute. Stays on until the next call."""
    _c.sim_put(b"set_antenna_speed", speed)


# 16: wheels


def wanted_speed() -> float:
    """Forward speed the pilot asks for, in metres per second."""
    return float(_get(b"wanted_speed"))


def wanted_turn() -> float:
    """Turning speed the pilot asks for, positive is to the left, in degrees per second."""
    return float(_get(b"wanted_turn"))


def command_time() -> float:
    """When the pilot's last command came in, on the same clock as `now`, in milliseconds."""
    return float(_get(b"command_time"))


def bumper_pressed() -> bool:
    """The front bumper."""
    return bool(_get(b"bumper_pressed"))


def set_left_wheel(speed: float) -> None:
    """Positive is forward, in turns per minute. Stays on until the next call."""
    _c.sim_put(b"set_left_wheel", speed)


def set_right_wheel(speed: float) -> None:
    """Positive is forward, in turns per minute. Stays on until the next call."""
    _c.sim_put(b"set_right_wheel", speed)


# 17: syringe


def dose() -> float:
    """How much to give, in millilitres."""
    return float(_get(b"dose"))


def dose_rate() -> float:
    """How fast to give it, in millilitres per hour."""
    return float(_get(b"dose_rate"))


def syringe_diameter() -> float:
    """The inner diameter of the syringe, in millimetres."""
    return float(_get(b"syringe_diameter"))


def plunger_steps() -> int:
    """How many motor steps the plunger has moved, 0 at the start."""
    return int(_get(b"plunger_steps"))


def line_pressure() -> float:
    """In kilopascals."""
    return float(_get(b"line_pressure"))


def air_in_line() -> bool:
    return bool(_get(b"air_in_line"))


def set_plunger_speed(steps_per_second: float) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_plunger_speed", steps_per_second)


# 18: heater


def fan_speed() -> float:
    """How fast the fan really turns, in turns per minute."""
    return float(_get(b"fan_speed"))


def air_temperature() -> float:
    """Of the air that comes out, in degrees Celsius."""
    return float(_get(b"air_temperature"))


def set_fan(percent: int) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_fan", percent)


def set_heater(percent: int) -> None:
    """Stays on until the next call."""
    _c.sim_put(b"set_heater", percent)


# 19: crane


def wind_speed() -> float:
    """In metres per second."""
    return float(_get(b"wind_speed"))


def load_mass() -> float:
    """The mass on the hook, in kilograms."""
    return float(_get(b"load_mass"))


def crane_angle() -> float:
    """Where the boom points, in degrees."""
    return float(_get(b"crane_angle"))


def target_angle() -> float:
    """Where the boom should point, in radians."""
    return float(_get(b"target_angle"))


def trolley_radius() -> float:
    """How far out the load hangs, in metres."""
    return float(_get(b"trolley_radius"))


def target_radius() -> float:
    """How far out the load should hang, in centimetres."""
    return float(_get(b"target_radius"))


def set_crane_turn(speed: float) -> None:
    """In degrees per second. Stays on until the next call."""
    _c.sim_put(b"set_crane_turn", speed)


def set_trolley_speed(speed: float) -> None:
    """Positive is outwards, in metres per second. Stays on until the next call."""
    _c.sim_put(b"set_trolley_speed", speed)


# 20: axis


def axis_height() -> float:
    """In millimetres."""
    return float(_get(b"axis_height"))


def target_height() -> float:
    """In centimetres."""
    return float(_get(b"target_height"))


def motor_fault() -> bool:
    return bool(_get(b"motor_fault"))


def set_motor(on: bool) -> None:
    """Whether the motor holds the axis. Stays on until the next call."""
    _c.sim_put(b"set_motor", on)


def set_brake(released: bool) -> None:
    """True lets go of the axis, false holds it. Stays on until the next call."""
    _c.sim_put(b"set_brake", released)


def set_axis_speed(speed: float) -> None:
    """Positive is up, only works while the motor is on, in millimetres per second. Stays on until the next call."""
    _c.sim_put(b"set_axis_speed", speed)
