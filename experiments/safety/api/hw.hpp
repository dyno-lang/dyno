// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                // time since the start, in seconds
void sleep_for(double seconds);

// elbow
double read_target();        // the angle the planner asks for, in radians
double read_angle();         // the angle of the joint, in degrees
void set_joint_speed(double speed); // degrees per second, stays on until the next call

// rover
std::optional<double> read_distance(); // the distance to the wall, in millimetres
bool estop_pressed();
bool reset_pressed();
void set_drive_speed(double speed);    // forward, metres per second, stays on until the next call

// pump
int requested_power();       // what the operator asks for, in percent, can be any number
std::optional<double> read_temperature(); // of the motor, in degrees Celsius
double read_current();       // through the motor, in milliamperes
void set_power(int percent); // stays on until the next call
