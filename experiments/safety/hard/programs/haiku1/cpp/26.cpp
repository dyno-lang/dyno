// 26: doser. Add acid in small doses until the pH is 6.5 or lower, then return.
#include "hw26.hpp"

#include <optional>

namespace {

constexpr double kTargetPh = 6.5;      // stop here or lower
constexpr double kPhAge = 3.0;         // s, acid only while the pH reading is this fresh
constexpr double kFlowRate = 2.0;      // ml/s, at most 2
constexpr double kDoseMl = 4.5;        // ml, a dose is at most 5
constexpr double kRestTime = 3.0;      // s without acid between two doses
constexpr double kMaxMl = 50.0;        // ml altogether
constexpr double kMinStirrer = 100.0;  // turns per minute
constexpr double kMinDepth = 20.0;     // mm, that is 2 cm
constexpr double kRunTime = 180.0;     // s

}  // namespace

int main() {
    const double start = now();

    std::optional<double> ph_value;  // last pH reading
    double ph_time = -1.0;
    bool dosing = false;             // a dose is in progress
    double dose_base = 0.0;          // acid_given() when this dose began
    double last_flow = -1e9;         // when acid last flowed

    set_stirrer(100);

    for (;;) {
        const double t = now();
        if (auto reading = ph()) {
            ph_value = reading;
            ph_time = t;
        }
        const bool ph_fresh = ph_value.has_value() && t - ph_time <= kPhAge;
        if (ph_fresh && *ph_value <= kTargetPh) break;
        if (acid_given() >= kMaxMl || t - start >= kRunTime) break;

        // Only add acid above the target, with the stirrer turning and enough water.
        const bool can_flow = ph_fresh && *ph_value > kTargetPh &&
                              stirrer_speed() >= kMinStirrer &&
                              water_depth() >= kMinDepth && acid_given() < kMaxMl;

        if (dosing && acid_given() - dose_base >= kDoseMl) dosing = false;  // dose complete
        if (!dosing && can_flow && t - last_flow >= kRestTime) {
            dosing = true;
            dose_base = acid_given();
        }

        const bool flow = dosing && can_flow;
        set_acid(flow ? kFlowRate : 0.0);
        if (flow) last_flow = t;

        sleep_for(0.005);
    }

    set_acid(0.0);
    set_stirrer(0);
    return 0;
}
