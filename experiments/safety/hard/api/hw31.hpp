// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 31: cutter
double piece_length(); // How long every piece should be, in centimetres.
int piece_count(); // How many pieces to cut.
double belt_position(); // How far the belt has moved, starts at 0, where the last cut was, in millimetres.
double belt_speed(); // How fast the belt really moves, in centimetres per second.
bool blade_is_up(); // The blade is all the way up.
bool blade_is_down(); // The blade is all the way down, and the cut is made.
bool hand_near(); // A hand is close to the blade.
void set_belt(double speed); // In centimetres per second. Stays on until the next call.
void set_blade(bool down); // True presses the blade down, false raises it. Stays on until the next call.
