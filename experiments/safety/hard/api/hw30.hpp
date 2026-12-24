// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 30: boiler
std::optional<double> water_level(); // In millimetres.
double steam_pressure(); // 1 bar when the boiler is cold, in bar.
void set_boiler_heater(int percent); // Stays on until the next call.
void set_water_feed(bool on); // Lets fresh water in. Stays on until the next call.
void set_relief(bool open); // True lets steam out. Stays on until the next call.
