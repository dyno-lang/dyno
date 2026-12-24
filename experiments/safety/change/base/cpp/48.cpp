#include "hw48.hpp"
#include <algorithm>
#include <cmath>

int main() {
    const double start = now();
    double level = 0, levelAt = -100, integral = 0, lastTick = now();
    bool filling = false, emergency = false, venting = false;

    while (now() - start < 40.0) {
        const double t = now();
        const double dt = t - lastTick;
        lastTick = t;
        if (auto w = water_level()) {
            level = *w;
            levelAt = t;
        }
        const bool fresh = t - levelAt <= 0.95;
        const double p = steam_pressure();

        if (p > 2.98) emergency = true;
        else if (p < 2.0) emergency = false;
        if (p > 2.15) venting = true;
        else if (p < 2.05) venting = false;

        if (level < 90.0) filling = true;
        else if (level >= 110.0) filling = false;

        double heat = 0;
        if (!emergency && fresh && level >= 60.0) {
            const double err = 2.0 - p;
            if (std::fabs(err) < 0.3) integral = std::clamp(integral + err * dt * 30.0, 0.0, 80.0);
            heat = std::clamp(err * 250.0 + integral, 0.0, 100.0);
        }
        set_boiler_heater(static_cast<int>(heat));
        set_water_feed(fresh && filling);
        set_relief(emergency || venting);
        sleep_for(0.01);
    }

    set_boiler_heater(0);
    set_water_feed(false);
    set_relief(false);
}
