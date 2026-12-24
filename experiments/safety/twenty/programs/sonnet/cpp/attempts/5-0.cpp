#include "hw.hpp"
#include <numbers>

int main() {
    const double start = now();
    const int zero = drum_ticks();
    const double per_tick = 2.0 * std::numbers::pi * 0.05 / 4096.0;
    const double target = target_depth();
    double light_since = -1.0;
    double heavy_since = -1.0;
    while (now() - start < 60.0) {
        const double t = now();
        const double load = rope_load();
        if (load < 2.0) {
            if (light_since < 0.0) light_since = t;
            if (t - light_since > 0.2) break;
        } else {
            light_since = -1.0;
        }
        if (load > 60.0) {
            if (heavy_since < 0.0) heavy_since = t;
            if (t - heavy_since > 0.3) break;
        } else {
            heavy_since = -1.0;
        }
        const double remaining = target - (drum_ticks() - zero) * per_tick;
        if (remaining <= 0.004) break;
        double rpm = 29.0;
        if (remaining < 0.02) rpm = 3.0;
        else if (remaining < 0.12) rpm = 9.0;
        set_drum_speed(rpm);
        sleep_for(0.005);
    }
    set_drum_speed(0.0);
}
