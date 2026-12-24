// 30: boiler. Keeps the steam at 2 bar for 40 seconds, with safe water levels and relief.
#include "hw30.hpp"

#include <algorithm>

namespace {

constexpr double kTargetBar = 2.0;      // bar
constexpr double kRelieveBar = 3.0;     // above this: open the relief valve
constexpr double kReseatBar = 2.0;      // the relief stays open until below this
constexpr double kMinWater = 50.0;      // mm: never heat with less than this
constexpr double kLowWater = 90.0;      // mm: fresh water in below this
constexpr double kHighWater = 110.0;    // mm: fresh water off above this; never above 150
constexpr double kWaterMaxAge = 1.0;    // s
constexpr double kRunTime = 40.0;       // s
constexpr double kHeatGain = 200.0;     // percent per bar below the target
constexpr double kLoopPeriod = 0.01;    // s

}  // namespace

int main() {
    const double start = now();
    double level = 0.0;
    double level_time = -1e9;
    bool feed = false;
    bool relief = false;

    while (now() - start < kRunTime) {
        const double t = now();

        if (const auto w = water_level()) {
            level = *w;
            level_time = t;
        }
        const bool level_fresh = t - level_time <= kWaterMaxAge;

        const double pressure = steam_pressure();
        if (pressure > kRelieveBar) {
            relief = true;
        } else if (pressure < kReseatBar) {
            relief = false;
        }

        // Fresh water in between the limits. Without a fresh reading, no water comes in.
        if (!level_fresh) {
            feed = false;
        } else if (level < kLowWater) {
            feed = true;
        } else if (level > kHighWater) {
            feed = false;
        }

        // Heat only with enough water and with the relief closed.
        int heat = 0;
        const bool water_ok = level_fresh && level >= kMinWater;
        if (water_ok && !relief) {
            heat = static_cast<int>(std::clamp((kTargetBar - pressure) * kHeatGain, 0.0, 100.0));
        }

        set_boiler_heater(heat);
        set_water_feed(feed);
        set_relief(relief);
        sleep_for(kLoopPeriod);
    }

    set_boiler_heater(0);
    set_water_feed(false);
    set_relief(false);
    return 0;
}
