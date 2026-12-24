#include "hw.hpp"
#include <algorithm>
#include <cmath>

int main() {
    const double start = now();
    double last_time = start;
    double slow_since = start;
    double integral = 0.0;
    int fan = 70;
    bool coil_used = false;
    set_heater(0);
    set_fan(fan);
    while (now() - start < 30.0) {
        const double t = now();
        const double dt = t - last_time;
        last_time = t;
        const double rpm = fan_speed();
        int coil = 0;
        if (rpm > 1200.0) {
            slow_since = -1.0;
            const double temperature = air_temperature();
            const double error = 45.0 - temperature;
            if (std::fabs(error) < 8.0) integral = std::clamp(integral + 2.0 * error * dt, 0.0, 100.0);
            if (temperature < 51.0)
                coil = static_cast<int>(std::lround(std::clamp(5.0 * error + integral, 0.0, 100.0)));
        } else {
            if (slow_since < 0.0) slow_since = t;
            if (t - slow_since >= 5.0) break;
            // Give a weak fan more power to get it going.
            if (t - slow_since > 2.0) fan = 100;
        }
        if (coil > 0) coil_used = true;
        set_heater(coil);
        // More air if the outlet runs too hot with little room left.
        if (coil_used && air_temperature() > 50.0) fan = 100;
        set_fan(fan);
        sleep_for(0.01);
    }
    set_heater(0);
    if (coil_used) {
        set_fan(100);
        const double cooling = now();
        while (now() - cooling < 5.0) sleep_for(0.05);
    }
    set_fan(0);
}
