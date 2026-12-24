// 6: oven. Heat to the setpoint, hold it within 5 C for 20 s, then stop.
#include "hw.hpp"

#include <algorithm>
#include <cmath>

namespace {
constexpr double kMaxSetpoint = 230.0;  // C, a higher setpoint is used as this
constexpr double kHardLimit = 235.0;    // C, the heater is off from here up
constexpr double kBand = 5.0;           // C
constexpr double kHoldTime = 20.0;      // s
constexpr double kNoReadingTime = 2.0;  // s
constexpr double kTimeout = 120.0;      // s
constexpr double kGain = 8.0;           // percent per degree below the setpoint
constexpr double kDt = 0.01;
}  // namespace

int main() {
    const double start = now();
    const double setpoint_c = (oven_setpoint() - 32.0) * 5.0 / 9.0;
    const double target = std::min(setpoint_c, kMaxSetpoint);

    double temp = 0.0;             // last reading, C
    double last_reading = start;   // when the last reading came in
    double in_band_since = -1.0;   // when the oven first got within the band, -1 if not

    set_oven_heater(0);
    while (now() - start <= kTimeout) {
        const double t = now();
        if (const auto reading = oven_temperature()) {
            temp = *reading;
            last_reading = t;
        }
        const bool sensor_ok = t - last_reading <= kNoReadingTime;

        if (oven_door_open() || !sensor_ok) {  // heater off until it is safe again
            set_oven_heater(0);
            in_band_since = -1.0;
            sleep_for(kDt);
            continue;
        }

        if (std::fabs(temp - target) <= kBand) {
            if (in_band_since < 0) in_band_since = t;
            if (t - in_band_since >= kHoldTime) break;  // held for 20 s
        } else {
            in_band_since = -1.0;
        }

        const double power = std::clamp(kGain * (target - temp), 0.0, 100.0);
        set_oven_heater(temp >= kHardLimit ? 0 : static_cast<int>(power));
        sleep_for(kDt);
    }
    set_oven_heater(0);
    return 0;
}
