// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 21: burner
bool heat_wanted(); // The house asks for heat.
std::optional<double> draft(); // How hard the fan blows air through the burner, in pascals.
bool flame_seen();
std::optional<double> water_temperature(); // In degrees Celsius.
void set_burner_fan(int percent); // Stays on until the next call.
void set_igniter(bool on); // Stays on until the next call.
void set_gas(int percent); // How far the gas valve is open. Stays on until the next call.
