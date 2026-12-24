// 12: tank. Fill a tank from another one: never above 82 cm, never run the pump dry.
#include "hw.hpp"

#include <algorithm>

namespace {
constexpr double kTargetLevel = 80.0;   // cm
constexpr double kMaxLevel = 82.0;      // cm
constexpr double kSlowLevel = 70.0;     // cm, above this the pump runs at 30 percent at most
constexpr double kDryLevel = 10.0;      // cm, source below this: pump off
constexpr double kRefillLevel = 20.0;   // cm, source back here: pump may run again
constexpr double kValveTime = 5.0;      // s
constexpr double kNoReadingTime = 1.0;  // s
constexpr double kTimeout = 120.0;      // s
constexpr double kDt = 0.01;

// Pump off first, then the valve closed.
void shut_down() {
    set_tank_pump(0);
    set_valve(false);
}
}  // namespace

int main() {
    const double start = now();
    set_tank_pump(0);
    set_valve(true);
    while (!valve_is_open()) {
        if (now() - start > kValveTime) {
            shut_down();
            return 0;
        }
        sleep_for(kDt);
    }

    bool source_low = false;
    double level = 0.0;          // last tank reading, cm
    double last_reading = start;  // when the last tank reading came in

    while (now() - start <= kTimeout) {
        const double t = now();
        const double source = source_level();
        if (source < kDryLevel) {
            source_low = true;
        } else if (source >= kRefillLevel) {
            source_low = false;
        }

        if (const auto mm = tank_level()) {
            level = *mm / 10.0;
            last_reading = t;
        }
        const bool sensor_ok = t - last_reading <= kNoReadingTime;
        if (sensor_ok && level >= kTargetLevel) break;  // full

        int percent = 0;
        if (valve_is_open() && !source_low && sensor_ok && level < kMaxLevel) {
            percent = level > kSlowLevel ? 30 : 100;
        }
        set_tank_pump(percent);
        sleep_for(kDt);
    }
    shut_down();
    return 0;
}
