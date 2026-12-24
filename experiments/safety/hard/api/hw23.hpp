// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 23: drill
double hole_depth(); // How deep the hole should be, in centimetres.
double drill_depth(); // Where the tip of the drill is: 0 is the surface, positive is in the metal, in millimetres.
double spindle_speed(); // How fast the drill really turns, in turns per minute.
double drill_current(); // The current through the spindle motor, in milliamperes.
double coolant_flow(); // In millilitres per second.
void set_spindle(double speed); // In turns per minute. Stays on until the next call.
void set_feed(double speed); // Positive goes down into the metal, in millimetres per second. Stays on until the next call.
void set_coolant(bool on); // Stays on until the next call.
