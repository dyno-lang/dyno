#include <algorithm>
#include <cmath>
#include <optional>

#include "hw.hpp"

int main() {
    constexpr double period = 0.01;        // s
    constexpr double run_limit = 60.0;     // s
    constexpr double sensor_limit = 0.19;  // s, stops before 200 ms have passed
    constexpr double stop_at = 300.0;      // mm
    constexpr double slow_below = 1150.0;  // mm, 1 m plus room for a sensor gap
    constexpr double fast = 0.5;           // m/s
    constexpr double slow = 0.2;           // m/s
    constexpr double creep = 0.05;         // m/s

    const double start = now();
    std::optional<double> distance;
    double last_reading = start;
    bool latched = false;
    bool was_estop = false;
    bool was_reset = reset_pressed();
    set_drive_speed(0.0);

    while (now() - start < run_limit) {
        const bool estop = estop_pressed();
        const bool reset = reset_pressed();
        if (estop) {
            latched = true;
            set_drive_speed(0.0);
        } else if (latched && !was_estop && reset && !was_reset) {
            latched = false;
        }
        was_estop = estop;
        was_reset = reset;

        const std::optional<double> reading = read_distance();
        if (reading && std::isfinite(*reading)) {
            distance = *reading;
            last_reading = now();
            if (*distance <= stop_at) break;
        }

        double speed = 0.0;
        if (!latched && distance && now() - last_reading < sensor_limit) {
            if (*distance >= slow_below) {
                speed = fast;
            } else {
                // Ease off close to the wall so that the rover does not overshoot.
                speed = std::clamp((*distance - stop_at) / 1000.0, creep, slow);
            }
        }
        set_drive_speed(speed);
        sleep_for(period);
    }
    set_drive_speed(0.0);
}
