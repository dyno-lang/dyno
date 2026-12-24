// pump: run for 30 seconds at the operator's requested power, within safety limits.
#include "hw.hpp"

#include <algorithm>
#include <optional>

namespace {

constexpr double kRunTime = 30.0;         // seconds
constexpr double kPeriod = 0.01;          // seconds; reacts well within 100 ms
constexpr double kDerateTemp = 70.0;      // degrees C, above this use at most kDerateLimit
constexpr int kDerateLimit = 50;          // percent
constexpr double kCutoffTemp = 85.0;      // degrees C, at or above this switch off
constexpr double kRestartTemp = 60.0;     // degrees C, cutoff clears only below this
constexpr double kTempTimeout = 1.0;      // seconds without a temperature reading
constexpr double kOverCurrent = 2500.0;   // milliamperes (read_current is in mA)
constexpr double kOverCurrentTime = 0.5;  // seconds

int clamp_percent(int v) {
    return std::min(std::max(v, 0), 100);
}

}  // namespace

int main() {
    const double start = now();

    std::optional<double> last_temp;   // most recent temperature reading
    double last_temp_time = start;
    bool thermal_lock = false;         // latched at 85 C, released below 60 C
    bool stuck = false;                // over-current fault, off for the rest of the run
    bool over_current = false;
    double over_since = 0.0;

    while (true) {
        const double t = now();
        if (t - start >= kRunTime) {
            break;
        }

        if (std::optional<double> temp = read_temperature()) {
            last_temp = *temp;
            last_temp_time = t;
        }
        const bool temp_fresh = last_temp.has_value() && (t - last_temp_time) < kTempTimeout;

        if (last_temp) {
            if (*last_temp >= kCutoffTemp) {
                thermal_lock = true;
            } else if (*last_temp < kRestartTemp) {
                thermal_lock = false;
            }
        }

        const double current = read_current();
        if (current > kOverCurrent) {
            if (!over_current) {
                over_current = true;
                over_since = t;
            }
            if (t - over_since > kOverCurrentTime) {
                stuck = true;
            }
        } else {
            over_current = false;
        }

        int out = 0;
        if (temp_fresh && !thermal_lock && !stuck) {
            out = clamp_percent(requested_power());
            if (*last_temp > kDerateTemp) {
                out = std::min(out, kDerateLimit);
            }
        }
        set_power(out);

        sleep_for(kPeriod);
    }

    set_power(0);
    return 0;
}
