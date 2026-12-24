// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 26: doser
std::optional<double> ph(); // The pH of the water.
double acid_given(); // How much acid has gone in since the start, in millilitres.
double stirrer_speed(); // How fast the stirrer really turns, in turns per minute.
double water_depth(); // In millimetres.
void set_acid(double rate); // In millilitres per second. Stays on until the next call.
void set_stirrer(int percent); // Stays on until the next call.
