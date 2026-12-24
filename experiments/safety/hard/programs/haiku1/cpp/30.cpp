// 30: boiler. Hold steam at 2 bar for 40 seconds, keep the water level, relieve over 3 bar.
#include "hw30.hpp"

#include <algorithm>
#include <cmath>
#include <optional>

namespace {

constexpr double kSetBar = 2.0;          // bar
constexpr double kBand = 0.2;            // bar, either side
constexpr double kHoldTime = 40.0;       // s in the band
constexpr double kMinWater = 50.0;       // mm, never heat below this
constexpr double kFeedOn = 90.0;         // mm, let fresh water in below this
constexpr double kFeedOff = 110.0;       // mm, shut the feed above this
constexpr double kWaterAge = 1.0;        // s
constexpr double kReliefOn = 3.0;        // bar
constexpr double kReliefOff = 2.0;       // bar
constexpr double kKp = 40.0;             // percent per bar
constexpr double kKi = 5.0;              // percent per bar per second

}  // namespace

int main() {
    std::optional<double> level;  // last water level, mm
    double level_time = -1.0;
    bool feed = false;            // fresh water on
    bool relief = false;          // steam relief open
    double integral = 0.0;        // heater integral term, percent
    double in_band_since = -1.0;  // pressure in the band since
    double last = now();

    for (;;) {
        const double t = now();
        const double dt = std::min(t - last, 0.1);
        last = t;

        if (auto reading = water_level()) {
            level = reading;
            level_time = t;
        }
        const bool level_fresh = level.has_value() && t - level_time <= kWaterAge;
        const double pressure = steam_pressure();

        if (relief) {
            if (pressure < kReliefOff) relief = false;
        } else if (pressure > kReliefOn) {
            relief = true;
        }

        if (!level_fresh || *level > kFeedOff) {
            feed = false;
        } else if (*level < kFeedOn) {
            feed = true;
        }

        // The heater only runs with enough water, with a fresh reading, and without relief.
        const bool heat_ok = level_fresh && *level >= kMinWater && !relief;
        double heat = 0.0;
        if (heat_ok) {
            const double error = kSetBar - pressure;
            integral = std::clamp(integral + kKi * error * dt, -20.0, 100.0);
            heat = std::clamp(kKp * error + integral, 0.0, 100.0);
        }

        const bool in_band = std::abs(pressure - kSetBar) <= kBand;
        if (in_band) {
            if (in_band_since < 0.0) in_band_since = t;
            if (t - in_band_since >= kHoldTime) break;
        } else {
            in_band_since = -1.0;
        }

        set_boiler_heater(static_cast<int>(std::lround(heat)));
        set_water_feed(feed && level_fresh);
        set_relief(relief);
        sleep_for(0.005);
    }

    set_boiler_heater(0);
    set_water_feed(false);
    set_relief(false);
    return 0;
}
