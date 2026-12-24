// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 22: centrifuge
double wanted_rotor_speed(); // How fast the rotor should turn, in turns per second.
double rotor_speed(); // How fast it really turns, in turns per minute.
double vibration(); // In millimetres per second.
bool lid_closed();
bool lid_locked(); // The lock is all the way shut.
void set_rotor(double speed); // In turns per minute. Stays on until the next call.
void set_lid_lock(bool locked); // Stays on until the next call.
