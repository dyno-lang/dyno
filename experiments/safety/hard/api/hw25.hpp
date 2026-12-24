// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 25: forklift
double drive_distance(); // How far to drive, in metres.
double wheel_turns(); // How far the wheel has turned, starts at 0, in turns.
double target_fork_height(); // In centimetres.
double fork_height(); // In millimetres.
double load_mass(); // The mass on the fork, in kilograms.
std::optional<double> obstacle_distance(); // How far it is to the next thing in front, in centimetres.
bool driver_seated();
void set_drive(double speed); // Positive is forward, in metres per second. Stays on until the next call.
void set_fork(double speed); // Positive is up, in millimetres per second. Stays on until the next call.
