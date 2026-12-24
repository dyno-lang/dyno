// The hardware. An empty optional means that a sensor gave no reading.
#pragma once
#include <optional>

double now();                  // time since the computer started, in seconds
void sleep_for(double seconds);

// 27: bed
bool up_pressed(); // The button that raises the bed.
bool down_pressed(); // The button that lowers it.
bool something_under_bed();
double bed_height(); // In millimetres.
double back_angle(); // 0 is flat, in radians.
double target_back_angle(); // In degrees.
void set_bed_height_speed(double speed); // Positive is up, in millimetres per second. Stays on until the next call.
void set_back_speed(double speed); // Positive raises the back, in degrees per second. Stays on until the next call.
