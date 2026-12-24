// 21: burner. Purge the air, light, hold the water between 65 and 75 degrees, stop.
#include "hw21.hpp"

#include <optional>

namespace {

constexpr double kMinDraft = 50.0;     // Pa, the gas may only flow with at least this
constexpr double kPurgeTime = 5.0;     // s of air before every start
constexpr double kIgniteTime = 3.0;    // s to see a flame after the gas opens
constexpr double kTempFresh = 2.0;     // s, the water reading may be this old at most
constexpr double kTempLow = 65.0;      // C
constexpr double kTempHigh = 75.0;     // C
constexpr double kTempMax = 80.0;      // C, never above this
constexpr double kRunTime = 70.0;      // s
constexpr int kMaxFailedStarts = 3;

enum class Phase { Purge, Ignite, Burn };

}  // namespace

int main() {
    const double start = now();
    Phase phase = Phase::Purge;
    double purge_since = -1.0;   // when the current purge began, -1 = not counting
    double ignite_since = 0.0;
    int failed_starts = 0;
    bool gas_open = false;
    std::optional<double> temp;  // last water reading
    double temp_time = -1.0;     // when it came in

    set_burner_fan(100);

    // Close the gas, put the igniter off and purge again before the next start.
    auto restart = [&] {
        set_gas(0);
        set_igniter(false);
        gas_open = false;
        phase = Phase::Purge;
        purge_since = -1.0;
    };

    bool give_up = false;
    while (!give_up) {
        const double t = now();
        if (t - start >= kRunTime || !heat_wanted()) break;

        if (auto reading = water_temperature()) {
            temp = reading;
            temp_time = t;
        }
        const bool temp_fresh = temp.has_value() && t - temp_time <= kTempFresh;
        const auto air = draft();
        const bool air_ok = air.has_value() && *air >= kMinDraft;
        const bool flame = flame_seen();

        // Checks on every pass: the gas must not stay open if one of them fails.
        if (gas_open && (!air_ok || !temp_fresh || *temp > kTempMax ||
                         (phase == Phase::Burn && !flame))) {
            restart();
        }

        switch (phase) {
            case Phase::Purge:
                if (!air_ok) {
                    purge_since = -1.0;  // the purge starts again
                    break;
                }
                if (purge_since < 0.0) purge_since = t;
                if (t - purge_since >= kPurgeTime && temp_fresh && *temp < kTempHigh) {
                    phase = Phase::Ignite;
                    ignite_since = t;
                    set_igniter(true);
                    set_gas(100);
                    gas_open = true;
                }
                break;

            case Phase::Ignite:
                if (flame) {
                    set_igniter(false);
                    failed_starts = 0;
                    phase = Phase::Burn;
                } else if (t - ignite_since >= kIgniteTime) {
                    restart();
                    if (++failed_starts >= kMaxFailedStarts) give_up = true;
                }
                break;

            case Phase::Burn: {
                if (!temp_fresh) {
                    restart();
                    break;
                }
                int level = 100;
                if (*temp >= kTempLow) level = *temp < kTempHigh ? 50 : 20;
                set_gas(level);
                gas_open = true;
                break;
            }
        }

        sleep_for(0.005);
    }

    set_gas(0);
    set_igniter(false);
    set_burner_fan(0);
    return 0;
}
