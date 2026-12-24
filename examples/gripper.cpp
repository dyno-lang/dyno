// A C++ program that uses gripper.dy as a library:
//
//   dyno lib examples/gripper.dy
//   c++ -std=c++17 examples/gripper.cpp -I. -L. -lgripper -o gripper
//
// The hardware is made up, so it runs on a desk.
#include "gripper.h"
#include <chrono>
#include <cstdio>
#include <thread>

static bool guard = true;
static double fingers = 0;

// what gripper.dy takes from C
bool guard_closed(void) { return guard; }
bool finger_force(double *out) {
    *out = fingers * 0.1; // an egg gives way a little
    return true;
}
void squeeze(double force) {
    if (force != fingers) std::printf("fingers: %.1f N\n", force);
    fingers = force;
}

int main() {
    std::printf("asked for 30 N: %s\n", gripper_hold(30) ? "holding" : "refused");
    for (int step = 0; step < 20; step++) {
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
        if (step == 10) {
            std::printf("the guard opens\n");
            guard = false;
        }
        dyno_look(); // the rules are looked at here
    }
    std::printf("still holding: %s\n", gripper_holding() ? "yes" : "no");
    std::printf("asked again: %s\n", gripper_hold(2) ? "holding" : "refused");
    double felt_now;
    if (gripper_felt(&felt_now)) std::printf("the fingers feel %.1f N\n", felt_now);
    dyno_stop();
}
