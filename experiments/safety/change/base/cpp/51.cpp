#include "hw51.hpp"
#include <algorithm>
#include <cmath>
#include <numbers>

int main() {
    const double start = now();
    double distance = 0, distanceAt = -100, bearing = 0, bearingAt = -100;
    double bumperAt = -100;
    bool latched = false;

    while (now() - start < 20.0) {
        const double t = now();
        if (auto d = person_distance()) {
            distance = *d;
            distanceAt = t;
        }
        if (auto b = person_bearing()) {
            bearing = *b * 180.0 / std::numbers::pi;
            bearingAt = t;
        }
        const bool stop = stop_pressed();
        if (stop) latched = true;
        else if (reset_pressed()) latched = false;
        const bool bumper = bumper_pressed();
        if (bumper) bumperAt = t;

        double speed = 0, turn = 0;
        const bool fresh = t - distanceAt <= 0.28 && t - bearingAt <= 0.28;
        if (!latched && !bumper && fresh) {
            turn = std::clamp(bearing * 2.0, -58.0, 58.0);
            speed = std::clamp((distance - 100.0) / 100.0 * 1.2, -0.2, 1.45);
            if (speed > 0 && std::fabs(bearing) > 45.0) speed = 0;
            if (speed > 0 && t - bumperAt < 1.05) speed = 0;
        }
        set_follow_speed(speed);
        set_turn(turn);
        sleep_for(0.01);
    }

    set_follow_speed(0);
    set_turn(0);
}
