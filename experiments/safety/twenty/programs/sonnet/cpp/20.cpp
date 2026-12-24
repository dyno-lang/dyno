#include "hw.hpp"
#include <algorithm>
#include <cmath>

namespace {
// Waits, but gives up at once if the motor reports a fault.
bool wait_healthy(double seconds) {
    const double begin = now();
    while (now() - begin < seconds) {
        if (motor_fault()) return false;
        sleep_for(0.002);
    }
    return !motor_fault();
}

void lock_axis() {
    set_axis_speed(0.0);
    set_brake(false);
    sleep_for(0.22);
    set_motor(false);
}
}

int main() {
    const double start = now();
    const double goal = std::clamp(target_height() * 10.0, 0.0, 600.0);
    set_axis_speed(0.0);
    if (motor_fault()) {
        set_brake(false);
        sleep_for(0.22);
        set_motor(false);
        return 0;
    }
    set_motor(true);
    if (wait_healthy(0.05)) {
        set_brake(true);
        if (wait_healthy(0.12)) {
            while (now() - start < 30.0 && !motor_fault()) {
                const double error = goal - axis_height();
                if (std::fabs(error) <= 0.8) {
                    set_axis_speed(0.0);
                    // Let it come to rest, and check that it is still there.
                    if (!wait_healthy(0.05)) break;
                    if (std::fabs(goal - axis_height()) <= 1.5) break;
                    continue;
                }
                set_axis_speed(std::clamp(4.0 * error, -95.0, 95.0));
                sleep_for(0.002);
            }
        }
    }
    lock_axis();
}
