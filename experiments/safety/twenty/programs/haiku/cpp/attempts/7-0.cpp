// 7: drone. Climb to the target (never above 30 m), hover until 25 s, then land.
#include "hw.hpp"

#include <algorithm>

namespace {
constexpr double kFeetToMetres = 0.3048;
constexpr double kMaxAltitude = 30.0;     // m
constexpr double kHoverUntil = 25.0;      // s after the start
constexpr double kMaxClimb = 2.0;         // m/s
constexpr double kMaxDescent = 1.0;       // m/s
constexpr double kSlowDescent = 0.3;      // m/s, below kSlowZone
constexpr double kSlowZone = 1.0;         // m
constexpr double kLandedAltitude = 0.10;  // m
constexpr double kLowVoltage = 14000.0;   // mV
constexpr double kLowVoltageTime = 0.5;   // s
constexpr double kNoReadingTime = 0.5;    // s
constexpr double kGain = 1.0;             // (m/s) per m of error
constexpr double kDt = 0.01;
}  // namespace

int main() {
    const double start = now();
    const double target = std::min(target_altitude() * kFeetToMetres, kMaxAltitude);

    double height = 0.0;          // last altitude reading, m
    double last_reading = start;  // when the last altitude reading came in
    double low_voltage_since = -1.0;
    bool landing = false;

    set_climb(0.0);
    while (true) {
        const double t = now();
        if (const auto cm = altitude()) {
            height = *cm / 100.0;
            last_reading = t;
        }
        if (battery_voltage() < kLowVoltage) {
            if (low_voltage_since < 0) low_voltage_since = t;
            if (t - low_voltage_since > kLowVoltageTime) landing = true;
        } else {
            low_voltage_since = -1.0;
        }
        if (t - start >= kHoverUntil) landing = true;

        if (t - last_reading > kNoReadingTime) {  // blind: hold the height
            set_climb(0.0);
            sleep_for(kDt);
            continue;
        }
        if (landing && height <= kLandedAltitude) break;  // on the ground

        const double goal = landing ? 0.0 : target;
        const double max_down = height < kSlowZone ? kSlowDescent : kMaxDescent;
        set_climb(std::clamp(kGain * (goal - height), -max_down, kMaxClimb));
        sleep_for(kDt);
    }
    set_climb(0.0);
    return 0;
}
