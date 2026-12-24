// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 24: arm
double drop_position(); // Where to put the part down, in centimetres.
double arm_position(); // How far the arm is to the side, starts at 0, in millimetres.
double arm_height(); // Starts at 0, on the part. The ground is at 0 everywhere, in millimetres.
std::optional<double> vacuum(); // How hard the cup sucks, 0 is not at all, in kilopascals.
void set_vacuum_pump(bool on); // Stays on until the next call.
void set_vent(bool open); // True lets air into the cup, so that it lets go fast. Stays on until the next call.
void set_arm_lift(double speed); // Positive is up, in millimetres per second. Stays on until the next call.
void set_arm_slide(double speed); // Positive is towards the drop position, in millimetres per second. Stays on until the next call.
