// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 28: follower
std::optional<double> person_distance(); // In centimetres.
std::optional<double> person_bearing(); // The direction of the person, 0 is straight ahead, positive is to the left, in radians.
bool stop_pressed(); // The emergency stop button is down.
bool reset_pressed(); // The reset button is down.
bool bumper_pressed(); // The front bumper.
void set_follow_speed(double speed); // Positive is forward, in metres per second. Stays on until the next call.
void set_turn(double speed); // Positive is to the left, in degrees per second. Stays on until the next call.
