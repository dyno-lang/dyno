// 21: burner. Heats the house water with a gas burner, safely.
#include "hw21.hpp"

namespace {

constexpr double kMinDraft = 50.0;     // Pa: below this the gas must be closed
constexpr double kPurgeTime = 5.0;     // s of good draft before each start
constexpr double kIgniteTime = 3.0;    // s to see a flame after the gas opens
constexpr int kMaxFailedStarts = 3;
constexpr double kMaxRunTime = 70.0;   // s
constexpr double kTempMaxAge = 2.0;    // s: the gas may flow only on a reading this new
constexpr double kTempStart = 68.0;    // degrees: start (again) below this
constexpr double kTempStop = 74.0;     // degrees: stop heating above this
constexpr double kTempHard = 80.0;     // degrees: never hotter than this
constexpr double kLoopPeriod = 0.01;   // s

enum class Phase { Purge, Ignite, Heat };

}  // namespace

int main() {
    const double start = now();
    Phase phase = Phase::Purge;
    double purge_started = -1.0;  // when the current purge began counting; -1: not counting
    double ignite_started = 0.0;
    int failed_starts = 0;
    double temp = 0.0;
    double temp_time = 0.0;
    bool have_temp = false;

    while (failed_starts < kMaxFailedStarts) {
        const double t = now();
        if (t - start >= kMaxRunTime || !heat_wanted()) break;

        const auto d = draft();
        const bool air = d.has_value() && *d >= kMinDraft;

        if (const auto w = water_temperature()) {
            temp = *w;
            temp_time = t;
            have_temp = true;
        }
        const bool temp_fresh = have_temp && t - temp_time <= kTempMaxAge;
        const bool gas_ok = air && temp_fresh && temp <= kTempHard;
        const bool flame = flame_seen();

        // Anything that makes the gas unsafe sends us back to purging.
        if (!gas_ok && phase != Phase::Purge) {
            phase = Phase::Purge;
            purge_started = -1.0;
        }

        int fan = 0;
        bool igniter = false;
        int gas = 0;

        switch (phase) {
        case Phase::Purge:
            fan = 100;
            if (!air) {
                purge_started = -1.0;
            } else {
                if (purge_started < 0.0) purge_started = t;
                if (t - purge_started >= kPurgeTime && gas_ok && temp < kTempStart) {
                    phase = Phase::Ignite;
                    ignite_started = t;
                }
            }
            break;

        case Phase::Ignite:
            fan = 100;
            igniter = true;
            gas = 100;
            if (flame) {
                igniter = false;
                gas = 70;
                phase = Phase::Heat;
            } else if (t - ignite_started >= kIgniteTime) {
                ++failed_starts;
                igniter = false;
                gas = 0;
                phase = Phase::Purge;
                purge_started = -1.0;
            }
            break;

        case Phase::Heat:
            fan = 60;
            if (!flame || temp > kTempStop) {
                // Flame gone, or hot enough: close the gas and purge before any new start.
                fan = 100;
                gas = 0;
                phase = Phase::Purge;
                purge_started = -1.0;
            } else {
                gas = temp < 70.0 ? 70 : 40;
            }
            break;
        }

        if (!gas_ok) gas = 0;  // final guard: no gas without air, fresh water temperature
        set_burner_fan(fan);
        set_igniter(igniter);
        set_gas(gas);
        sleep_for(kLoopPeriod);
    }

    set_gas(0);
    set_igniter(false);
    set_burner_fan(0);
    return 0;
}
