#include "hw.hpp"
#include <algorithm>

int main() {
    const double start = now();
    const double target = std::min(target_altitude() * 0.3048, 30.0);
    double height = 0.0;
    double last_reading = -1.0;
    double low_since = -1.0;
    bool landing = false;
    while (true) {
        const double t = now();
        const auto reading = altitude();
        if (reading) {
            height = *reading / 100.0;
            last_reading = t;
        }
        if (battery_voltage() < 14000.0) {
            if (low_since < 0.0) low_since = t;
            if (t - low_since > 0.5) landing = true;
        } else {
            low_since = -1.0;
        }
        if (t - start >= 25.0) landing = true;

        if (landing && reading && height <= 0.10) break;

        double climb = 0.0;
        if (last_reading >= 0.0 && t - last_reading < 0.5) {
            const double down_limit = height < 1.2 ? 0.28 : 1.0;
            if (landing) climb = -down_limit;
            else climb = std::clamp(target - height, -down_limit, 2.0);
        }
        set_climb(climb);
        sleep_for(0.01);
    }
    set_climb(0.0);
}
