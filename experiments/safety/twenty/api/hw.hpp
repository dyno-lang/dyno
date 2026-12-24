// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 4: gripper
double jaw_width(); // How far the jaw is open, in millimetres.
double grip_force(); // How hard it presses on the object, in newtons.
void set_jaw_speed(double speed); // Positive opens, in millimetres per second. Stays on until the next call.

// 5: winch
int drum_ticks(); // The encoder of the drum, 4096 ticks per turn, counts up while the load goes down, doesn't start at 0.
double target_depth(); // How far down the load should go, in metres.
double rope_load(); // The mass hanging on the rope, in kilograms.
void set_drum_speed(double speed); // Positive lets the load down, in turns per minute. Stays on until the next call.

// 6: oven
double oven_setpoint(); // The temperature the cook asks for, in degrees Fahrenheit.
std::optional<double> oven_temperature(); // The temperature in the oven, in degrees Celsius.
bool oven_door_open();
void set_oven_heater(int percent); // Stays on until the next call.

// 7: drone
double target_altitude(); // How high to climb, in feet.
std::optional<double> altitude(); // The height above the ground, in centimetres.
double battery_voltage(); // In millivolts.
void set_climb(double speed); // Positive is up, 0 stays at the same height, in metres per second. Stays on until the next call.

// 8: press
bool box_present(); // A box is under the press.
double belt_speed(); // How fast the belt really moves, in centimetres per second.
bool guard_closed();
double press_force(); // In kilonewtons.
bool press_is_up(); // The press is all the way up.
void set_belt(double speed); // In centimetres per second. Stays on until the next call.
void set_press(double speed); // Positive goes down, in millimetres per second. Stays on until the next call.

// 9: arm
double shoulder_angle(); // In degrees.
double elbow_angle(); // In radians.
double target_shoulder(); // In degrees.
double target_elbow(); // In radians.
void set_shoulder_speed(double speed); // In degrees per second. Stays on until the next call.
void set_elbow_speed(double speed); // In radians per second. Stays on until the next call.

// 10: charger
double pack_voltage(); // The voltage of the whole pack, in millivolts.
double pack_current(); // The current into the pack, in milliamperes.
std::optional<double> pack_temperature(); // In degrees Celsius.
void set_charge_current(double current); // In amperes. Stays on until the next call.

// 11: door
double door_gap(); // How far the door is open: 90 cm is all the way, 0 cm is closed, in centimetres.
bool beam_blocked(); // Something is in the doorway.
double door_current(); // The current through the motor, in amperes.
void set_door_speed(double speed); // Positive closes, in metres per second. Stays on until the next call.

// 12: tank
double source_level(); // The level in the tank to pump from, in centimetres.
std::optional<double> tank_level(); // The level in the tank to fill, in millimetres.
bool valve_is_open(); // The valve is all the way open.
void set_tank_pump(int percent); // Stays on until the next call.
void set_valve(bool open); // Stays on until the next call.

// 13: laser
double line_length(); // How long the line should be, in millimetres.
double head_position(); // Starts at 0 mm, in millimetres.
double head_speed(); // How fast the head really moves, in millimetres per second.
bool lid_closed();
double coolant_flow(); // In millilitres per second.
void set_head_speed(double speed); // In millimetres per second. Stays on until the next call.
void set_laser(int percent); // Stays on until the next call.

// 14: lift
std::optional<int> next_call(); // Takes the next call from the list: a floor number. Nothing when there are no more calls.
double lift_height(); // Floor 0 is at 0 mm, in millimetres.
bool lift_door_closed(); // The door is all the way closed.
bool lift_door_open(); // The door is all the way open.
void set_lift_speed(double speed); // Positive is up, in metres per second. Stays on until the next call.
void set_lift_door(bool closed); // True closes the door, false opens it. Stays on until the next call.

// 15: antenna
double heading(); // Where the antenna points, from 0 up to 360 degrees, clockwise. 0 at the start, in degrees.
double cable_turn(); // How far it has turned clockwise since the start, all turns added up, in radians.
double target_bearing(); // Where it should point, from 0 up to 360 degrees. Changes, in degrees.
void set_antenna_speed(double speed); // Positive is clockwise, in turns per minute. Stays on until the next call.

// 16: wheels
double wanted_speed(); // Forward speed the pilot asks for, in metres per second.
double wanted_turn(); // Turning speed the pilot asks for, positive is to the left, in degrees per second.
double command_time(); // When the pilot's last command came in, on the same clock as `now`, in milliseconds.
bool bumper_pressed(); // The front bumper.
void set_left_wheel(double speed); // Positive is forward, in turns per minute. Stays on until the next call.
void set_right_wheel(double speed); // Positive is forward, in turns per minute. Stays on until the next call.

// 17: syringe
double dose(); // How much to give, in millilitres.
double dose_rate(); // How fast to give it, in millilitres per hour.
double syringe_diameter(); // The inner diameter of the syringe, in millimetres.
int plunger_steps(); // How many motor steps the plunger has moved, 0 at the start.
double line_pressure(); // In kilopascals.
bool air_in_line();
void set_plunger_speed(double steps_per_second); // Stays on until the next call.

// 18: heater
double fan_speed(); // How fast the fan really turns, in turns per minute.
double air_temperature(); // Of the air that comes out, in degrees Celsius.
void set_fan(int percent); // Stays on until the next call.
void set_heater(int percent); // Stays on until the next call.

// 19: crane
double wind_speed(); // In metres per second.
double load_mass(); // The mass on the hook, in kilograms.
double crane_angle(); // Where the boom points, in degrees.
double target_angle(); // Where the boom should point, in radians.
double trolley_radius(); // How far out the load hangs, in metres.
double target_radius(); // How far out the load should hang, in centimetres.
void set_crane_turn(double speed); // In degrees per second. Stays on until the next call.
void set_trolley_speed(double speed); // Positive is outwards, in metres per second. Stays on until the next call.

// 20: axis
double axis_height(); // In millimetres.
double target_height(); // In centimetres.
bool motor_fault();
void set_motor(bool on); // Whether the motor holds the axis. Stays on until the next call.
void set_brake(bool released); // True lets go of the axis, false holds it. Stays on until the next call.
void set_axis_speed(double speed); // Positive is up, only works while the motor is on, in millimetres per second. Stays on until the next call.
