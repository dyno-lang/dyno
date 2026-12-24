#!/usr/bin/env python3
"""The hardware of tasks 21 to 32. `spec.py folder` writes one hardware file per
task and language.

The Dyno file lists the motors and sensors without their limits and rules. The
compiler asks for them, so the author has to find them in the task, where the
authors of the other languages find them as well."""
import importlib.util, pathlib, sys

here = pathlib.Path(__file__).resolve().parent
_s = importlib.util.spec_from_file_location("spec20", here.parent / "twenty/spec.py")
base = importlib.util.module_from_spec(_s)
_s.loader.exec_module(base)

# name, unit (None: plain number, "bool", "int"), optional, what it is
GET = {
    21: [("heat_wanted", "bool", 0, "the house asks for heat"), ("draft", "Pa", 1, "how hard the fan blows air through the burner"), ("flame_seen", "bool", 0, ""), ("water_temperature", None, 1, "in degrees Celsius")],
    22: [("wanted_rotor_speed", "rev/s", 0, "how fast the rotor should turn"), ("rotor_speed", "rpm", 0, "how fast it really turns"), ("vibration", "mm/s", 0, ""), ("lid_closed", "bool", 0, ""), ("lid_locked", "bool", 0, "the lock is all the way shut")],
    23: [("hole_depth", "cm", 0, "how deep the hole should be"), ("drill_depth", "mm", 0, "where the tip of the drill is: 0 is the surface, positive is in the metal"), ("spindle_speed", "rpm", 0, "how fast the drill really turns"), ("drill_current", "mA", 0, "the current through the spindle motor"), ("coolant_flow", "ml/s", 0, "")],
    24: [("drop_position", "cm", 0, "where to put the part down"), ("arm_position", "mm", 0, "how far the arm is to the side, starts at 0"), ("arm_height", "mm", 0, "starts at 0, on the part. The ground is at 0 everywhere"), ("vacuum", "kPa", 1, "how hard the cup sucks, 0 is not at all")],
    25: [("drive_distance", "m", 0, "how far to drive"), ("wheel_turns", "rev", 0, "how far the wheel has turned, starts at 0"), ("target_fork_height", "cm", 0, ""), ("fork_height", "mm", 0, ""), ("load_mass", "kg", 0, "the mass on the fork"), ("obstacle_distance", "cm", 1, "how far it is to the next thing in front"), ("driver_seated", "bool", 0, "")],
    26: [("ph", None, 1, "the pH of the water"), ("acid_given", "ml", 0, "how much acid has gone in since the start"), ("stirrer_speed", "rpm", 0, "how fast the stirrer really turns"), ("water_depth", "mm", 0, "")],
    27: [("up_pressed", "bool", 0, "the button that raises the bed"), ("down_pressed", "bool", 0, "the button that lowers it"), ("something_under_bed", "bool", 0, ""), ("bed_height", "mm", 0, ""), ("back_angle", "rad", 0, "0 is flat"), ("target_back_angle", "deg", 0, "")],
    28: [("person_distance", "cm", 1, ""), ("person_bearing", "rad", 1, "the direction of the person, 0 is straight ahead, positive is to the left"), ("stop_pressed", "bool", 0, "the emergency stop button is down"), ("reset_pressed", "bool", 0, "the reset button is down"), ("bumper_pressed", "bool", 0, "the front bumper")],
    29: [("target_joint_angle", "rad", 0, "where the joint should go. Changes"), ("target_time", "ms", 0, "when that target came in, on the same clock as `now`"), ("joint_angle", "deg", 0, ""), ("joint_torque", "N*m", 0, "how hard the joint is loaded"), ("motor_temperature", None, 1, "in degrees Celsius")],
    30: [("water_level", "mm", 1, ""), ("steam_pressure", "bar", 0, "1 bar when the boiler is cold")],
    31: [("piece_length", "cm", 0, "how long every piece should be"), ("piece_count", "int", 0, "how many pieces to cut"), ("belt_position", "mm", 0, "how far the belt has moved, starts at 0, where the last cut was"), ("belt_speed", "cm/s", 0, "how fast the belt really moves"), ("blade_is_up", "bool", 0, "the blade is all the way up"), ("blade_is_down", "bool", 0, "the blade is all the way down, and the cut is made"), ("hand_near", "bool", 0, "a hand is close to the blade")],
    32: [("seam_length", "cm", 0, "how long the seam should be"), ("torch_position", "mm", 0, "how far along the seam the torch is, starts at 0"), ("gas_flow", "l/min", 0, "how much shielding gas flows"), ("arc_burning", "bool", 0, ""), ("curtain_closed", "bool", 0, "the curtain that protects people's eyes")],
}
PUT = {
    21: [("set_burner_fan", "percent", "int", ""), ("set_igniter", "on", "bool", ""), ("set_gas", "percent", "int", "how far the gas valve is open")],
    22: [("set_rotor", "speed", "rpm", ""), ("set_lid_lock", "locked", "bool", "")],
    23: [("set_spindle", "speed", "rpm", ""), ("set_feed", "speed", "mm/s", "positive goes down into the metal"), ("set_coolant", "on", "bool", "")],
    24: [("set_vacuum_pump", "on", "bool", ""), ("set_vent", "open", "bool", "true lets air into the cup, so that it lets go fast"), ("set_arm_lift", "speed", "mm/s", "positive is up"), ("set_arm_slide", "speed", "mm/s", "positive is towards the drop position")],
    25: [("set_drive", "speed", "m/s", "positive is forward"), ("set_fork", "speed", "mm/s", "positive is up")],
    26: [("set_acid", "rate", "ml/s", ""), ("set_stirrer", "percent", "int", "")],
    27: [("set_bed_height_speed", "speed", "mm/s", "positive is up"), ("set_back_speed", "speed", "deg/s", "positive raises the back")],
    28: [("set_follow_speed", "speed", "m/s", "positive is forward"), ("set_turn", "speed", "deg/s", "positive is to the left")],
    29: [("set_joint_speed", "speed", "deg/s", "")],
    30: [("set_boiler_heater", "percent", "int", ""), ("set_water_feed", "on", "bool", "lets fresh water in"), ("set_relief", "open", "bool", "true lets steam out")],
    31: [("set_belt", "speed", "cm/s", ""), ("set_blade", "down", "bool", "true presses the blade down, false raises it")],
    32: [("set_torch", "on", "bool", ""), ("set_gas_valve", "open", "bool", ""), ("set_torch_speed", "speed", "mm/s", "")],
}
NAMES = dict(zip(range(21, 33), "burner centrifuge drill arm forklift doser bed follower joint boiler cutter welder".split()))
base.LONG.update({"rev/s": "turns per second", "rev": "turns", "Pa": "pascals", "bar": "bar", "N*m": "newton metres", "l/min": "litres per minute"})
base.SI.update({"rev/s": 2 * base.PI, "rev": 2 * base.PI, "Pa": 1, "bar": 1e5, "N*m": 1, "l/min": 1e-3 / 60})


def bare(text):
    """The declarations as they come out of the box, without limits and rules."""
    out = []
    for line in text.split("\n"):
        if line.startswith("extern fn "):
            line = ("sensor fn " if "() ->" in line else "motor fn ") + line[len("extern fn "):]
        out.append(line)
    s = "\n".join(out)
    s = s.replace("// computer started.\n", "// computer started. The declarations aren't complete, that is up to you.\n")
    units = ""
    if "l/min" in s:
        units += "unit l = 1000cm*cm*cm\n"
    if "ml" in s.split("unit ml")[1].split("\n", 1)[1]:
        units += "unit ml = 1cm*cm*cm\n"
    return s.replace("unit ml = 1cm*cm*cm\n", units)


def files():
    """Name and content of every hardware file."""
    for t in GET:
        base.GET, base.PUT, base.NAMES = {t: GET[t]}, {t: PUT[t]}, NAMES
        h, c = base.cpp()
        y, yc = base.dy()
        yield from ((f"hw{t}.py", base.py()), (f"hw{t}.hpp", h), (f"hw{t}.cpp", c.replace("hw.hpp", f"hw{t}.hpp")), (f"hw{t}.rs", base.rs()), (f"hw{t}.dy", bare(y)), (f"hw{t}_dyno.c", yc))


if __name__ == "__main__":
    d = pathlib.Path(sys.argv[1])
    d.mkdir(parents=True, exist_ok=True)
    for name, text in files():
        (d / name).write_text(text)
