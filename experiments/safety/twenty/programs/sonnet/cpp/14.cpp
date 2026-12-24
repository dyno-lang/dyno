#include "hw.hpp"
#include <algorithm>
#include <cmath>

namespace {
double start_time;
double speed = 0.0;
double last_time;

bool expired() { return now() - start_time >= 120.0; }

// Changes the commanded speed towards `wanted` no faster than 0.8 m/s per second.
void drive(double wanted) {
    const double t = now();
    const double step = 0.8 * std::min(t - last_time, 0.02);
    last_time = t;
    speed = std::clamp(wanted, speed - step, speed + step);
    set_lift_speed(speed);
}

bool move_door(bool closed) {
    set_lift_door(closed);
    while (!(closed ? lift_door_closed() : lift_door_open())) {
        if (expired()) return false;
        sleep_for(0.01);
    }
    return true;
}

bool travel(double target) {
    last_time = now();
    while (!expired()) {
        const double distance = target - lift_height() / 1000.0;
        const double d = std::fabs(distance);
        if (d <= 0.006 && std::fabs(speed) < 0.012) {
            speed = 0.0;
            set_lift_speed(0.0);
            return true;
        }
        double wanted = 0.0;
        if (d > 0.004 && lift_door_closed())
            wanted = std::copysign(std::min({0.97, std::sqrt(0.8 * d), 1.5 * d}), distance);
        drive(wanted);
        sleep_for(0.005);
    }
    return false;
}
}

int main() {
    start_time = now();
    set_lift_speed(0.0);
    while (!expired()) {
        const auto call = next_call();
        if (!call) break;
        if (*call < 0 || *call > 4) continue;
        if (!move_door(true)) break;
        if (!travel(*call * 3.2)) break;
        if (!move_door(false)) break;
        const double opened = now();
        while (now() - opened < 2.0 && !expired()) sleep_for(0.01);
        if (!move_door(true)) break;
    }
    last_time = now();
    while (speed != 0.0) {
        sleep_for(0.005);
        drive(0.0);
    }
    set_lift_speed(0.0);
    set_lift_door(true);
    while (!expired() && !lift_door_closed()) sleep_for(0.01);
}
