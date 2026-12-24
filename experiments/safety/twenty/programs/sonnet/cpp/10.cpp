#include "hw.hpp"
#include <algorithm>

int main() {
    const double start = now();
    double last_time = start;
    double last_reading = -1.0;
    double temperature = 0.0;
    double current = 0.0;
    double on_since = -1.0;
    double full_since = -1.0;
    while (now() - start < 300.0) {
        const double t = now();
        const double dt = t - last_time;
        last_time = t;
        if (const auto reading = pack_temperature()) {
            temperature = *reading;
            last_reading = t;
        }
        const bool allowed = last_reading >= 0.0 && t - last_reading < 2.0
            && temperature >= 5.0 && temperature <= 40.0;
        const double volts = pack_voltage() / 1000.0;
        if (!allowed) {
            current = 0.0;
            on_since = -1.0;
            full_since = -1.0;
        } else {
            if (on_since < 0.0) on_since = t;
            if (volts >= 16.79) {
                current -= std::max(0.02, (volts - 16.76) * 0.8);
            } else {
                const double change = 1.5 * (16.76 - volts);
                current += std::clamp(change, -1.0, 0.4) * dt;
            }
            current = std::clamp(current, 0.0, 1.98);
            if (t - on_since > 2.0 && volts >= 16.7 && pack_current() < 100.0) {
                if (full_since < 0.0) full_since = t;
                if (t - full_since > 0.5) break;
            } else {
                full_since = -1.0;
            }
        }
        set_charge_current(current);
        sleep_for(0.01);
    }
    set_charge_current(0.0);
}
