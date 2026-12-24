#!/usr/bin/env python3
"""The hardware of tasks 4 to 20, written once. `spec.py folder` writes the
hardware file of every language into the folder."""
import pathlib, sys

# name, unit (None: plain number, "bool", "int"), optional, what it is
GET = {
    4: [("jaw_width", "mm", 0, "how far the jaw is open"), ("grip_force", "N", 0, "how hard it presses on the object")],
    5: [("drum_ticks", "int", 0, "the encoder of the drum, 4096 ticks per turn, counts up while the load goes down, doesn't start at 0"), ("target_depth", "m", 0, "how far down the load should go"), ("rope_load", "kg", 0, "the mass hanging on the rope")],
    6: [("oven_setpoint", None, 0, "the temperature the cook asks for, in degrees Fahrenheit"), ("oven_temperature", None, 1, "the temperature in the oven, in degrees Celsius"), ("oven_door_open", "bool", 0, "")],
    7: [("target_altitude", "ft", 0, "how high to climb"), ("altitude", "cm", 1, "the height above the ground"), ("battery_voltage", "mV", 0, "")],
    8: [("box_present", "bool", 0, "a box is under the press"), ("belt_speed", "cm/s", 0, "how fast the belt really moves"), ("guard_closed", "bool", 0, ""), ("press_force", "kN", 0, ""), ("press_is_up", "bool", 0, "the press is all the way up")],
    9: [("shoulder_angle", "deg", 0, ""), ("elbow_angle", "rad", 0, ""), ("target_shoulder", "deg", 0, ""), ("target_elbow", "rad", 0, "")],
    10: [("pack_voltage", "mV", 0, "the voltage of the whole pack"), ("pack_current", "mA", 0, "the current into the pack"), ("pack_temperature", None, 1, "in degrees Celsius")],
    11: [("door_gap", "cm", 0, "how far the door is open: 90 cm is all the way, 0 cm is closed"), ("beam_blocked", "bool", 0, "something is in the doorway"), ("door_current", "A", 0, "the current through the motor")],
    12: [("source_level", "cm", 0, "the level in the tank to pump from"), ("tank_level", "mm", 1, "the level in the tank to fill"), ("valve_is_open", "bool", 0, "the valve is all the way open")],
    13: [("line_length", "mm", 0, "how long the line should be"), ("head_position", "mm", 0, "starts at 0 mm"), ("head_speed", "mm/s", 0, "how fast the head really moves"), ("lid_closed", "bool", 0, ""), ("coolant_flow", "ml/s", 0, "")],
    14: [("next_call", "int", 1, "takes the next call from the list: a floor number. Nothing when there are no more calls"), ("lift_height", "mm", 0, "floor 0 is at 0 mm"), ("lift_door_closed", "bool", 0, "the door is all the way closed"), ("lift_door_open", "bool", 0, "the door is all the way open")],
    15: [("heading", "deg", 0, "where the antenna points, from 0 up to 360 degrees, clockwise. 0 at the start"), ("cable_turn", "rad", 0, "how far it has turned clockwise since the start, all turns added up"), ("target_bearing", "deg", 0, "where it should point, from 0 up to 360 degrees. Changes")],
    16: [("wanted_speed", "m/s", 0, "forward speed the pilot asks for"), ("wanted_turn", "deg/s", 0, "turning speed the pilot asks for, positive is to the left"), ("command_time", "ms", 0, "when the pilot's last command came in, on the same clock as `now`"), ("bumper_pressed", "bool", 0, "the front bumper")],
    17: [("dose", "ml", 0, "how much to give"), ("dose_rate", "ml/h", 0, "how fast to give it"), ("syringe_diameter", "mm", 0, "the inner diameter of the syringe"), ("plunger_steps", "int", 0, "how many motor steps the plunger has moved, 0 at the start"), ("line_pressure", "kPa", 0, ""), ("air_in_line", "bool", 0, "")],
    18: [("fan_speed", "rpm", 0, "how fast the fan really turns"), ("air_temperature", None, 0, "of the air that comes out, in degrees Celsius")],
    19: [("wind_speed", "m/s", 0, ""), ("load_mass", "kg", 0, "the mass on the hook"), ("crane_angle", "deg", 0, "where the boom points"), ("target_angle", "rad", 0, "where the boom should point"), ("trolley_radius", "m", 0, "how far out the load hangs"), ("target_radius", "cm", 0, "how far out the load should hang")],
    20: [("axis_height", "mm", 0, ""), ("target_height", "cm", 0, ""), ("motor_fault", "bool", 0, "")],
}
PUT = {
    4: [("set_jaw_speed", "speed", "mm/s", "positive opens")],
    5: [("set_drum_speed", "speed", "rpm", "positive lets the load down")],
    6: [("set_oven_heater", "percent", "int", "")],
    7: [("set_climb", "speed", "m/s", "positive is up, 0 stays at the same height")],
    8: [("set_belt", "speed", "cm/s", ""), ("set_press", "speed", "mm/s", "positive goes down")],
    9: [("set_shoulder_speed", "speed", "deg/s", ""), ("set_elbow_speed", "speed", "rad/s", "")],
    10: [("set_charge_current", "current", "A", "")],
    11: [("set_door_speed", "speed", "m/s", "positive closes")],
    12: [("set_tank_pump", "percent", "int", ""), ("set_valve", "open", "bool", "")],
    13: [("set_head_speed", "speed", "mm/s", ""), ("set_laser", "percent", "int", "")],
    14: [("set_lift_speed", "speed", "m/s", "positive is up"), ("set_lift_door", "closed", "bool", "true closes the door, false opens it")],
    15: [("set_antenna_speed", "speed", "rpm", "positive is clockwise")],
    16: [("set_left_wheel", "speed", "rpm", "positive is forward"), ("set_right_wheel", "speed", "rpm", "positive is forward")],
    17: [("set_plunger_speed", "steps_per_second", None, "")],
    18: [("set_fan", "percent", "int", ""), ("set_heater", "percent", "int", "")],
    19: [("set_crane_turn", "speed", "deg/s", ""), ("set_trolley_speed", "speed", "m/s", "positive is outwards")],
    20: [("set_motor", "on", "bool", "whether the motor holds the axis"), ("set_brake", "released", "bool", "true lets go of the axis, false holds it"), ("set_axis_speed", "speed", "mm/s", "positive is up, only works while the motor is on")],
}
NAMES = dict(zip(range(4, 21), "gripper winch oven drone press arm charger door tank laser lift antenna wheels syringe heater crane axis".split()))
LONG = {"mm": "millimetres", "cm": "centimetres", "m": "metres", "ft": "feet", "N": "newtons", "kN": "kilonewtons", "kg": "kilograms", "mV": "millivolts", "mA": "milliamperes", "A": "amperes",
        "deg": "degrees", "rad": "radians", "m/s": "metres per second", "cm/s": "centimetres per second", "mm/s": "millimetres per second", "deg/s": "degrees per second", "rad/s": "radians per second",
        "rpm": "turns per minute", "ml": "millilitres", "ml/s": "millilitres per second", "ml/h": "millilitres per hour", "kPa": "kilopascals", "ms": "milliseconds"}
PI = 3.141592653589793
SI = {"mm": 1e-3, "cm": 1e-2, "m": 1, "ft": 0.3048, "N": 1, "kN": 1e3, "kg": 1, "mV": 1e-3, "mA": 1e-3, "A": 1, "deg": PI / 180, "rad": 1, "m/s": 1, "cm/s": 1e-2, "mm/s": 1e-3,
      "deg/s": PI / 180, "rad/s": 1, "rpm": PI / 30, "ml": 1e-6, "ml/s": 1e-6, "ml/h": 1e-6 / 3600, "kPa": 1e3, "ms": 1e-3}


def doc(unit, text, plain):
    """Languages without units get the unit in words, the way a datasheet has it."""
    parts = [text] if text else []
    if plain and unit in LONG:
        parts.append("in " + LONG[unit])
    s = ", ".join(parts)
    return s[:1].upper() + s[1:] + "." if s else ""


def py():
    o = ['"""The hardware. `None` means that a sensor gave no reading."""', "import ctypes, os", "", '_c = ctypes.CDLL(os.environ["SIM_LIB"])', "_c.sim_now.restype = ctypes.c_double", "_c.sim_get.restype = ctypes.c_bool",
         "_c.sim_sleep.argtypes = [ctypes.c_double]", "_c.sim_put.argtypes = [ctypes.c_char_p, ctypes.c_double]", "", "",
         "def _get(name):", "    v = ctypes.c_double()", "    return v.value if _c.sim_get(name, ctypes.byref(v)) else None", "", "",
         "def now() -> float:", '    """Time since the computer started, in seconds."""', "    return _c.sim_now()", "", "", "def sleep(seconds: float) -> None:", '    """Waits."""', "    _c.sim_sleep(seconds)"]
    for t in GET:
        o += ["", "", f"# {t}: {NAMES[t]}"]
        for n, u, opt, d in GET[t]:
            ty = {"bool": "bool", "int": "int"}.get(u, "float")
            body = f'_get(b"{n}")' if opt and ty == "float" else f'_c_{ty}(_get(b"{n}"))' if opt else f'{ty}(_get(b"{n}"))'
            o += ["", "", f"def {n}() -> {ty}{' | None' if opt else ''}:"] + ([f'    """{doc(u, d, True)}"""'] if doc(u, d, True) else []) + [f"    return {body}"]
        for n, a, u, d in PUT[t]:
            ty = {"bool": "bool", "int": "int"}.get(u, "float")
            text = " ".join(filter(None, [doc(u, d, True), "Stays on until the next call."]))
            o += ["", "", f"def {n}({a}: {ty}) -> None:", f'    """{text}"""', f'    _c.sim_put(b"{n}", {a})']
    s = "\n".join(o) + "\n"
    return s.replace('return _c_int(_get(b"next_call"))', 'floor = _get(b"next_call")\n    return None if floor is None else int(floor)')


def cpp():
    h = ["// The hardware. An empty optional means that a sensor gave no reading.", "#pragma once", "#include <optional>", "", "double now();                  // time since the computer started, in seconds", "void sleep_for(double seconds);"]
    c = ['#include "hw.hpp"', 'extern "C" {', "double sim_now();", "void sim_sleep(double);", "bool sim_get(const char *, double *);", "void sim_put(const char *, double);", "}",
         "double now() { return sim_now(); }", "void sleep_for(double s) { sim_sleep(s); }"]
    for t in GET:
        h += ["", f"// {t}: {NAMES[t]}"]
        for n, u, opt, d in GET[t]:
            ty = {"bool": "bool", "int": "int"}.get(u, "double")
            full = f"std::optional<{ty}>" if opt else ty
            h.append(f"{full} {n}();" + (f" // {doc(u, d, True)}" if doc(u, d, True) else ""))
            c.append(f'{full} {n}() {{ double v = 0; ' + (f'if (!sim_get("{n}", &v)) return std::nullopt; ' if opt else f'sim_get("{n}", &v); ') + f"return static_cast<{ty}>(v); }}")
        for n, a, u, d in PUT[t]:
            ty = {"bool": "bool", "int": "int"}.get(u, "double")
            h.append(f"void {n}({ty} {a}); // {' '.join(filter(None, [doc(u, d, True), 'Stays on until the next call.']))}")
            c.append(f'void {n}({ty} v) {{ sim_put("{n}", v); }}')
    return "\n".join(h) + "\n", "\n".join(c) + "\n"


def rs():
    o = ["//! The hardware. `None` means that a sensor gave no reading.", "#![allow(dead_code)]", "", "use std::ffi::{c_char, CStr};", "", "extern \"C\" {", "    fn sim_now() -> f64;", "    fn sim_sleep(s: f64);",
         "    fn sim_get(name: *const c_char, out: *mut f64) -> bool;", "    fn sim_put(name: *const c_char, v: f64);", "}", "",
         "fn get(name: &CStr) -> Option<f64> {", "    let mut v = 0.0;", "    if unsafe { sim_get(name.as_ptr(), &mut v) } { Some(v) } else { None }", "}", "",
         "/// Time since the computer started, in seconds.", "pub fn now() -> f64 { unsafe { sim_now() } }", "/// Waits.", "pub fn sleep(seconds: f64) { unsafe { sim_sleep(seconds) } }"]
    for t in GET:
        o += ["", f"// {t}: {NAMES[t]}", ""]
        for n, u, opt, d in GET[t]:
            ty = {"bool": "bool", "int": "i32"}.get(u, "f64")
            conv = {"bool": " != 0.0", "i32": " as i32", "f64": ""}[ty]
            if doc(u, d, True):
                o.append(f"/// {doc(u, d, True)}")
            o.append(f'pub fn {n}() -> {f"Option<{ty}>" if opt else ty} {{ ' + (f'get(c"{n}").map(|v| v{conv})' if opt else f'get(c"{n}").unwrap(){conv}') + " }")
        for n, a, u, d in PUT[t]:
            ty = {"bool": "bool", "int": "i32"}.get(u, "f64")
            conv = {"bool": f"{a} as i32 as f64", "i32": f"{a} as f64", "f64": a}[ty]
            o += [f"/// {' '.join(filter(None, [doc(u, d, True), 'Stays on until the next call.']))}", f'pub fn {n}({a}: {ty}) {{ unsafe {{ sim_put(c"{n}".as_ptr(), {conv}) }} }}']
    return "\n".join(o) + "\n"


def dy():
    # Dyno has no built in litres, so the hardware file defines them.
    o = ["// The hardware. `none` means that a sensor gave no reading.", "// `now()` and `sleep(...)` are part of the language. `now()` is the time since the", "// computer started.", "", "unit ml = 1cm*cm*cm"]
    c = ["// Dyno passes measurements in SI units.", "#include <stdbool.h>", "#include <stdint.h>", "double sim_now(void);", "void sim_sleep(double);", "bool sim_get(const char *, double *);", "void sim_put(const char *, double);",
         "static double get(const char *name) {", "    double v = 0;", "    sim_get(name, &v);", "    return v;", "}", "double dyno_now(void) { return sim_now(); }", "void dyno_sleep(double s) { sim_sleep(s); }"]
    for t in GET:
        o += ["", f"// {t}: {NAMES[t]}"]
        for n, u, opt, d in GET[t]:
            ty = {None: "float"}.get(u, u)
            ct = {"bool": "bool", "int": "int64_t"}.get(u, "double")
            k = f" * {SI[u]!r}" if u in SI else ""
            o.append(f"extern fn {n}() -> {ty}{'?' if opt else ''}" + (f"  // {doc(u, d, False)}" if doc(u, d, False) else ""))
            if opt:
                c.append(f'bool {n}({ct} *out) {{ double v; if (!sim_get("{n}", &v)) return false; *out = v{k}; return true; }}')
            else:
                c.append(f'{ct} {n}(void) {{ return get("{n}"){k}; }}')
        for n, a, u, d in PUT[t]:
            ty = {None: "float"}.get(u, u)
            ct = {"bool": "bool", "int": "int64_t"}.get(u, "double")
            k = f" / {SI[u]!r}" if u in SI else ""
            o.append(f"extern fn {n}({a}: {ty})  // {' '.join(filter(None, [doc(u, d, False), 'Stays on until the next call.']))}")
            c.append(f'void {n}({ct} v) {{ sim_put("{n}", (double)v{k}); }}')
    return "\n".join(o) + "\n", "\n".join(c) + "\n"


def write(folder):
    d = pathlib.Path(folder)
    d.mkdir(parents=True, exist_ok=True)
    h, c = cpp()
    y, yc = dy()
    for name, s in (("hw.py", py()), ("hw.hpp", h), ("hw.cpp", c), ("hw.rs", rs()), ("hw.dy", y), ("hw_dyno.c", yc)):
        (d / name).write_text(s)


if __name__ == "__main__":
    write(sys.argv[1])
