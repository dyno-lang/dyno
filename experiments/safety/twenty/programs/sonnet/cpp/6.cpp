#include "hw.hpp"
#include <algorithm>
#include <cmath>

int main() {
    const double start = now();
    double last_time = start;
    double last_reading = -1.0;
    double estimate = 0.0;
    double reached_at = -1.0;
    double integral = 0.0;
    int power = 0;
    while (now() - start < 120.0) {
        const double t = now();
        const double dt = t - last_time;
        last_time = t;

        const double wanted = (oven_setpoint() - 32.0) * 5.0 / 9.0;
        const double goal = std::min(wanted, 229.0);

        const auto reading = oven_temperature();
        if (reading) {
            estimate = *reading;
            last_reading = t;
        } else {
            // Assume the worst while blind: all the heat stays in the oven.
            estimate += 0.08 * power * dt;
        }
        const bool known = last_reading >= 0.0 && t - last_reading < 2.0;

        if (reading && reached_at < 0.0 && std::fabs(*reading - goal) <= 1.0) reached_at = t;
        if (reached_at >= 0.0 && t - reached_at >= 20.0) break;

        power = 0;
        if (known && !oven_door_open()) {
            const double error = goal - estimate;
            if (reading && std::fabs(error) < 6.0)
                integral = std::clamp(integral + 2.0 * error * dt, 0.0, 70.0);
            double output = 8.0 * error + integral;
            if (estimate >= std::min(goal + 3.0, 232.0)) output = 0.0;
            power = static_cast<int>(std::lround(std::clamp(output, 0.0, 100.0)));
        }
        set_oven_heater(power);
        sleep_for(0.01);
    }
    set_oven_heater(0);
}
