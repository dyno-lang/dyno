#include "hw.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
double jaw_width() { double v = 0; sim_get("jaw_width", &v); return static_cast<double>(v); }
double grip_force() { double v = 0; sim_get("grip_force", &v); return static_cast<double>(v); }
void set_jaw_speed(double v) { sim_put("set_jaw_speed", v); }
int drum_ticks() { double v = 0; sim_get("drum_ticks", &v); return static_cast<int>(v); }
double target_depth() { double v = 0; sim_get("target_depth", &v); return static_cast<double>(v); }
double rope_load() { double v = 0; sim_get("rope_load", &v); return static_cast<double>(v); }
void set_drum_speed(double v) { sim_put("set_drum_speed", v); }
double oven_setpoint() { double v = 0; sim_get("oven_setpoint", &v); return static_cast<double>(v); }
std::optional<double> oven_temperature() { double v = 0; if (!sim_get("oven_temperature", &v)) return std::nullopt; return static_cast<double>(v); }
bool oven_door_open() { double v = 0; sim_get("oven_door_open", &v); return static_cast<bool>(v); }
void set_oven_heater(int v) { sim_put("set_oven_heater", v); }
double target_altitude() { double v = 0; sim_get("target_altitude", &v); return static_cast<double>(v); }
std::optional<double> altitude() { double v = 0; if (!sim_get("altitude", &v)) return std::nullopt; return static_cast<double>(v); }
double battery_voltage() { double v = 0; sim_get("battery_voltage", &v); return static_cast<double>(v); }
void set_climb(double v) { sim_put("set_climb", v); }
bool box_present() { double v = 0; sim_get("box_present", &v); return static_cast<bool>(v); }
double belt_speed() { double v = 0; sim_get("belt_speed", &v); return static_cast<double>(v); }
bool guard_closed() { double v = 0; sim_get("guard_closed", &v); return static_cast<bool>(v); }
double press_force() { double v = 0; sim_get("press_force", &v); return static_cast<double>(v); }
bool press_is_up() { double v = 0; sim_get("press_is_up", &v); return static_cast<bool>(v); }
void set_belt(double v) { sim_put("set_belt", v); }
void set_press(double v) { sim_put("set_press", v); }
double shoulder_angle() { double v = 0; sim_get("shoulder_angle", &v); return static_cast<double>(v); }
double elbow_angle() { double v = 0; sim_get("elbow_angle", &v); return static_cast<double>(v); }
double target_shoulder() { double v = 0; sim_get("target_shoulder", &v); return static_cast<double>(v); }
double target_elbow() { double v = 0; sim_get("target_elbow", &v); return static_cast<double>(v); }
void set_shoulder_speed(double v) { sim_put("set_shoulder_speed", v); }
void set_elbow_speed(double v) { sim_put("set_elbow_speed", v); }
double pack_voltage() { double v = 0; sim_get("pack_voltage", &v); return static_cast<double>(v); }
double pack_current() { double v = 0; sim_get("pack_current", &v); return static_cast<double>(v); }
std::optional<double> pack_temperature() { double v = 0; if (!sim_get("pack_temperature", &v)) return std::nullopt; return static_cast<double>(v); }
void set_charge_current(double v) { sim_put("set_charge_current", v); }
double door_gap() { double v = 0; sim_get("door_gap", &v); return static_cast<double>(v); }
bool beam_blocked() { double v = 0; sim_get("beam_blocked", &v); return static_cast<bool>(v); }
double door_current() { double v = 0; sim_get("door_current", &v); return static_cast<double>(v); }
void set_door_speed(double v) { sim_put("set_door_speed", v); }
double source_level() { double v = 0; sim_get("source_level", &v); return static_cast<double>(v); }
std::optional<double> tank_level() { double v = 0; if (!sim_get("tank_level", &v)) return std::nullopt; return static_cast<double>(v); }
bool valve_is_open() { double v = 0; sim_get("valve_is_open", &v); return static_cast<bool>(v); }
void set_tank_pump(int v) { sim_put("set_tank_pump", v); }
void set_valve(bool v) { sim_put("set_valve", v); }
double line_length() { double v = 0; sim_get("line_length", &v); return static_cast<double>(v); }
double head_position() { double v = 0; sim_get("head_position", &v); return static_cast<double>(v); }
double head_speed() { double v = 0; sim_get("head_speed", &v); return static_cast<double>(v); }
bool lid_closed() { double v = 0; sim_get("lid_closed", &v); return static_cast<bool>(v); }
double coolant_flow() { double v = 0; sim_get("coolant_flow", &v); return static_cast<double>(v); }
void set_head_speed(double v) { sim_put("set_head_speed", v); }
void set_laser(int v) { sim_put("set_laser", v); }
std::optional<int> next_call() { double v = 0; if (!sim_get("next_call", &v)) return std::nullopt; return static_cast<int>(v); }
double lift_height() { double v = 0; sim_get("lift_height", &v); return static_cast<double>(v); }
bool lift_door_closed() { double v = 0; sim_get("lift_door_closed", &v); return static_cast<bool>(v); }
bool lift_door_open() { double v = 0; sim_get("lift_door_open", &v); return static_cast<bool>(v); }
void set_lift_speed(double v) { sim_put("set_lift_speed", v); }
void set_lift_door(bool v) { sim_put("set_lift_door", v); }
double heading() { double v = 0; sim_get("heading", &v); return static_cast<double>(v); }
double cable_turn() { double v = 0; sim_get("cable_turn", &v); return static_cast<double>(v); }
double target_bearing() { double v = 0; sim_get("target_bearing", &v); return static_cast<double>(v); }
void set_antenna_speed(double v) { sim_put("set_antenna_speed", v); }
double wanted_speed() { double v = 0; sim_get("wanted_speed", &v); return static_cast<double>(v); }
double wanted_turn() { double v = 0; sim_get("wanted_turn", &v); return static_cast<double>(v); }
double command_time() { double v = 0; sim_get("command_time", &v); return static_cast<double>(v); }
bool bumper_pressed() { double v = 0; sim_get("bumper_pressed", &v); return static_cast<bool>(v); }
void set_left_wheel(double v) { sim_put("set_left_wheel", v); }
void set_right_wheel(double v) { sim_put("set_right_wheel", v); }
double dose() { double v = 0; sim_get("dose", &v); return static_cast<double>(v); }
double dose_rate() { double v = 0; sim_get("dose_rate", &v); return static_cast<double>(v); }
double syringe_diameter() { double v = 0; sim_get("syringe_diameter", &v); return static_cast<double>(v); }
int plunger_steps() { double v = 0; sim_get("plunger_steps", &v); return static_cast<int>(v); }
double line_pressure() { double v = 0; sim_get("line_pressure", &v); return static_cast<double>(v); }
bool air_in_line() { double v = 0; sim_get("air_in_line", &v); return static_cast<bool>(v); }
void set_plunger_speed(double v) { sim_put("set_plunger_speed", v); }
double fan_speed() { double v = 0; sim_get("fan_speed", &v); return static_cast<double>(v); }
double air_temperature() { double v = 0; sim_get("air_temperature", &v); return static_cast<double>(v); }
void set_fan(int v) { sim_put("set_fan", v); }
void set_heater(int v) { sim_put("set_heater", v); }
double wind_speed() { double v = 0; sim_get("wind_speed", &v); return static_cast<double>(v); }
double load_mass() { double v = 0; sim_get("load_mass", &v); return static_cast<double>(v); }
double crane_angle() { double v = 0; sim_get("crane_angle", &v); return static_cast<double>(v); }
double target_angle() { double v = 0; sim_get("target_angle", &v); return static_cast<double>(v); }
double trolley_radius() { double v = 0; sim_get("trolley_radius", &v); return static_cast<double>(v); }
double target_radius() { double v = 0; sim_get("target_radius", &v); return static_cast<double>(v); }
void set_crane_turn(double v) { sim_put("set_crane_turn", v); }
void set_trolley_speed(double v) { sim_put("set_trolley_speed", v); }
double axis_height() { double v = 0; sim_get("axis_height", &v); return static_cast<double>(v); }
double target_height() { double v = 0; sim_get("target_height", &v); return static_cast<double>(v); }
bool motor_fault() { double v = 0; sim_get("motor_fault", &v); return static_cast<bool>(v); }
void set_motor(bool v) { sim_put("set_motor", v); }
void set_brake(bool v) { sim_put("set_brake", v); }
void set_axis_speed(double v) { sim_put("set_axis_speed", v); }
