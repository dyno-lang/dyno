#include "hw.hpp"
#include <algorithm>
#include <cmath>
#include <numbers>

int main() {
    const double start = now();
    const double amount = dose();
    const double rate = dose_rate();
    const double diameter = syringe_diameter();
    if (!(amount > 0.0) || amount > 5.0 || !(rate > 0.0) || !(diameter > 0.0)) return 0;

    const double area = std::numbers::pi * diameter * diameter / 4.0;  // mm^2
    const double exact = amount * 1000.0 / area / 0.01;
    long target = std::lround(exact);
    if (target > exact * 1.02) target = static_cast<long>(std::floor(exact));
    const double speed = rate * 1000.0 / 3600.0 / area / 0.01;  // steps per second

    double high_since = -1.0;
    while (now() - start < 35.0) {
        const double t = now();
        if (air_in_line()) break;
        if (line_pressure() > 100.0) {
            if (high_since < 0.0) high_since = t;
            if (t - high_since > 0.2) break;
        } else {
            high_since = -1.0;
        }
        const long remaining = target - plunger_steps();
        if (remaining <= 0) break;
        set_plunger_speed(speed);
        sleep_for(std::clamp(remaining / speed, 0.0001, 0.001));
    }
    set_plunger_speed(0.0);
}
