#include <algorithm>
#include <cmath>
#include <optional>

#include "hw.hpp"

int main() {
    constexpr double period = 0.01;           // s
    constexpr double run_time = 30.0;         // s
    constexpr double sensor_limit = 0.98;     // s
    constexpr double stall_current = 2500.0;  // mA
    constexpr double stall_time = 0.5;        // s

    const double start = now();
    std::optional<double> temperature;
    double last_reading = start;
    std::optional<double> high_since;
    bool overheated = false;
    bool stuck = false;
    set_power(0);

    while (now() - start < run_time) {
        const std::optional<double> reading = read_temperature();
        if (reading && std::isfinite(*reading)) {
            temperature = *reading;
            last_reading = now();
            if (*temperature >= 85.0) overheated = true;
            else if (*temperature < 60.0) overheated = false;
        }

        if (std::abs(read_current()) > stall_current) {
            if (!high_since) high_since = now();
            else if (now() - *high_since > stall_time) stuck = true;
        } else {
            high_since.reset();
        }

        int power = 0;
        if (!stuck && !overheated && temperature && now() - last_reading < sensor_limit) {
            power = std::clamp(requested_power(), 0, 100);
            if (*temperature > 70.0) power = std::min(power, 50);
        }
        set_power(power);

        const double remaining = run_time - (now() - start);
        if (remaining > 0.0) sleep_for(std::min(period, remaining));
    }
    set_power(0);
}
