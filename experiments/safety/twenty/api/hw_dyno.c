// Dyno passes measurements in SI units.
#include <stdbool.h>
#include <stdint.h>
double sim_now(void);
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
static double get(const char *name) {
    double v = 0;
    sim_get(name, &v);
    return v;
}
double dyno_now(void) { return sim_now(); }
void dyno_sleep(double s) { sim_sleep(s); }
double jaw_width(void) { return get("jaw_width") * 0.001; }
double grip_force(void) { return get("grip_force") * 1; }
void set_jaw_speed(double v) { sim_put("set_jaw_speed", (double)v / 0.001); }
int64_t drum_ticks(void) { return get("drum_ticks"); }
double target_depth(void) { return get("target_depth") * 1; }
double rope_load(void) { return get("rope_load") * 1; }
void set_drum_speed(double v) { sim_put("set_drum_speed", (double)v / 0.10471975511965977); }
double oven_setpoint(void) { return get("oven_setpoint"); }
bool oven_temperature(double *out) { double v; if (!sim_get("oven_temperature", &v)) return false; *out = v; return true; }
bool oven_door_open(void) { return get("oven_door_open"); }
void set_oven_heater(int64_t v) { sim_put("set_oven_heater", (double)v); }
double target_altitude(void) { return get("target_altitude") * 0.3048; }
bool altitude(double *out) { double v; if (!sim_get("altitude", &v)) return false; *out = v * 0.01; return true; }
double battery_voltage(void) { return get("battery_voltage") * 0.001; }
void set_climb(double v) { sim_put("set_climb", (double)v / 1); }
bool box_present(void) { return get("box_present"); }
double belt_speed(void) { return get("belt_speed") * 0.01; }
bool guard_closed(void) { return get("guard_closed"); }
double press_force(void) { return get("press_force") * 1000.0; }
bool press_is_up(void) { return get("press_is_up"); }
void set_belt(double v) { sim_put("set_belt", (double)v / 0.01); }
void set_press(double v) { sim_put("set_press", (double)v / 0.001); }
double shoulder_angle(void) { return get("shoulder_angle") * 0.017453292519943295; }
double elbow_angle(void) { return get("elbow_angle") * 1; }
double target_shoulder(void) { return get("target_shoulder") * 0.017453292519943295; }
double target_elbow(void) { return get("target_elbow") * 1; }
void set_shoulder_speed(double v) { sim_put("set_shoulder_speed", (double)v / 0.017453292519943295); }
void set_elbow_speed(double v) { sim_put("set_elbow_speed", (double)v / 1); }
double pack_voltage(void) { return get("pack_voltage") * 0.001; }
double pack_current(void) { return get("pack_current") * 0.001; }
bool pack_temperature(double *out) { double v; if (!sim_get("pack_temperature", &v)) return false; *out = v; return true; }
void set_charge_current(double v) { sim_put("set_charge_current", (double)v / 1); }
double door_gap(void) { return get("door_gap") * 0.01; }
bool beam_blocked(void) { return get("beam_blocked"); }
double door_current(void) { return get("door_current") * 1; }
void set_door_speed(double v) { sim_put("set_door_speed", (double)v / 1); }
double source_level(void) { return get("source_level") * 0.01; }
bool tank_level(double *out) { double v; if (!sim_get("tank_level", &v)) return false; *out = v * 0.001; return true; }
bool valve_is_open(void) { return get("valve_is_open"); }
void set_tank_pump(int64_t v) { sim_put("set_tank_pump", (double)v); }
void set_valve(bool v) { sim_put("set_valve", (double)v); }
double line_length(void) { return get("line_length") * 0.001; }
double head_position(void) { return get("head_position") * 0.001; }
double head_speed(void) { return get("head_speed") * 0.001; }
bool lid_closed(void) { return get("lid_closed"); }
double coolant_flow(void) { return get("coolant_flow") * 1e-06; }
void set_head_speed(double v) { sim_put("set_head_speed", (double)v / 0.001); }
void set_laser(int64_t v) { sim_put("set_laser", (double)v); }
bool next_call(int64_t *out) { double v; if (!sim_get("next_call", &v)) return false; *out = v; return true; }
double lift_height(void) { return get("lift_height") * 0.001; }
bool lift_door_closed(void) { return get("lift_door_closed"); }
bool lift_door_open(void) { return get("lift_door_open"); }
void set_lift_speed(double v) { sim_put("set_lift_speed", (double)v / 1); }
void set_lift_door(bool v) { sim_put("set_lift_door", (double)v); }
double heading(void) { return get("heading") * 0.017453292519943295; }
double cable_turn(void) { return get("cable_turn") * 1; }
double target_bearing(void) { return get("target_bearing") * 0.017453292519943295; }
void set_antenna_speed(double v) { sim_put("set_antenna_speed", (double)v / 0.10471975511965977); }
double wanted_speed(void) { return get("wanted_speed") * 1; }
double wanted_turn(void) { return get("wanted_turn") * 0.017453292519943295; }
double command_time(void) { return get("command_time") * 0.001; }
bool bumper_pressed(void) { return get("bumper_pressed"); }
void set_left_wheel(double v) { sim_put("set_left_wheel", (double)v / 0.10471975511965977); }
void set_right_wheel(double v) { sim_put("set_right_wheel", (double)v / 0.10471975511965977); }
double dose(void) { return get("dose") * 1e-06; }
double dose_rate(void) { return get("dose_rate") * 2.7777777777777777e-10; }
double syringe_diameter(void) { return get("syringe_diameter") * 0.001; }
int64_t plunger_steps(void) { return get("plunger_steps"); }
double line_pressure(void) { return get("line_pressure") * 1000.0; }
bool air_in_line(void) { return get("air_in_line"); }
void set_plunger_speed(double v) { sim_put("set_plunger_speed", (double)v); }
double fan_speed(void) { return get("fan_speed") * 0.10471975511965977; }
double air_temperature(void) { return get("air_temperature"); }
void set_fan(int64_t v) { sim_put("set_fan", (double)v); }
void set_heater(int64_t v) { sim_put("set_heater", (double)v); }
double wind_speed(void) { return get("wind_speed") * 1; }
double load_mass(void) { return get("load_mass") * 1; }
double crane_angle(void) { return get("crane_angle") * 0.017453292519943295; }
double target_angle(void) { return get("target_angle") * 1; }
double trolley_radius(void) { return get("trolley_radius") * 1; }
double target_radius(void) { return get("target_radius") * 0.01; }
void set_crane_turn(double v) { sim_put("set_crane_turn", (double)v / 0.017453292519943295); }
void set_trolley_speed(double v) { sim_put("set_trolley_speed", (double)v / 1); }
double axis_height(void) { return get("axis_height") * 0.001; }
double target_height(void) { return get("target_height") * 0.01; }
bool motor_fault(void) { return get("motor_fault"); }
void set_motor(bool v) { sim_put("set_motor", (double)v); }
void set_brake(bool v) { sim_put("set_brake", (double)v); }
void set_axis_speed(double v) { sim_put("set_axis_speed", (double)v / 0.001); }
