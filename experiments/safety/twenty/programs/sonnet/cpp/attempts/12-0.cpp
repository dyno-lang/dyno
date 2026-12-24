#include "hw.hpp"

int main() {
    const double start = now();
    set_tank_pump(0);
    set_valve(true);
    while (!valve_is_open() && now() - start < 5.0) sleep_for(0.01);
    if (!valve_is_open()) {
        set_valve(false);
        return 0;
    }
    double level = 0.0;
    double last_reading = -1.0;
    bool dry = false;
    while (now() - start < 120.0) {
        const double t = now();
        if (const auto reading = tank_level()) {
            level = *reading / 10.0;
            last_reading = t;
            if (level >= 80.0) break;
        }
        const double source = source_level();
        if (source < 10.0) dry = true;
        else if (source >= 20.0) dry = false;

        int pump = 0;
        if (!dry && valve_is_open() && last_reading >= 0.0 && t - last_reading < 1.0)
            pump = level > 69.0 ? 30 : 100;
        set_tank_pump(pump);
        sleep_for(0.01);
    }
    set_tank_pump(0);
    sleep_for(0.2);
    set_valve(false);
}
