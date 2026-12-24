// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 29: joint
double target_joint_angle(); // Where the joint should go. Changes, in radians.
double target_time(); // When that target came in, on the same clock as `now`, in milliseconds.
double joint_angle(); // In degrees.
double joint_torque(); // How hard the joint is loaded, in newton metres.
std::optional<double> motor_temperature(); // In degrees Celsius.
void set_joint_speed(double speed); // In degrees per second. Stays on until the next call.
