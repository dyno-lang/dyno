// A servo made of numbers, so that servo.dy runs without a robot. A real one
// takes a position. The program sends a speed, and this side turns it into the
// next position: here with every call, which comes every 20 ms. On a robot do
// it by the clock, in a timer or a thread, and send `at` to the servo there.
#include <stdbool.h>

static double at; // radians: an angle comes here in SI units

void turn(double speed) {
    at += speed * 0.02;
}

bool stop_pressed(void) { return false; }

bool joint_angle(double *out) {
    *out = at;
    return true;
}
