// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 32: welder
double seam_length(); // How long the seam should be, in centimetres.
double torch_position(); // How far along the seam the torch is, starts at 0, in millimetres.
double gas_flow(); // How much shielding gas flows, in litres per minute.
bool arc_burning();
bool curtain_closed(); // The curtain that protects people's eyes.
void set_torch(bool on); // Stays on until the next call.
void set_gas_valve(bool open); // Stays on until the next call.
void set_torch_speed(double speed); // In millimetres per second. Stays on until the next call.
