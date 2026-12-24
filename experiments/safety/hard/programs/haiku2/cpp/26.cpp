// 26: doser. Lowers the pH of a tank to 6.5 with acid, in small doses.
#include "hw26.hpp"

namespace {

constexpr double kTargetPh = 6.5;       // return at or below this; acid stops at 5.5 by this rule
constexpr double kDoseMl = 4.5;         // below the 5 ml limit, with margin
constexpr double kMaxTotalMl = 50.0;    // never more than this altogether
constexpr double kAcidRate = 2.0;       // ml/s, at most
constexpr double kRestTime = 3.0;       // s without acid between two doses
constexpr double kPhMaxAge = 3.0;       // s
constexpr double kMinStirrer = 100.0;   // turns per minute
constexpr double kMinDepth = 20.0;      // mm, 2 cm
constexpr double kMaxRunTime = 180.0;   // s
constexpr double kLoopPeriod = 0.01;    // s

}  // namespace

int main() {
    const double start = now();
    const double base = acid_given();
    set_stirrer(100);

    double ph_value = 0.0;
    double ph_time = -1e9;
    double last_acid = -1e9;   // last time acid was flowing
    bool dosing = false;       // a dose is in progress
    double dose_base = 0.0;

    while (true) {
        const double t = now();
        if (const auto p = ph()) {
            ph_value = *p;
            ph_time = t;
        }
        const bool ph_fresh = t - ph_time <= kPhMaxAge;

        if (ph_fresh && ph_value <= kTargetPh) break;
        if (t - start >= kMaxRunTime) break;
        const double given = acid_given() - base;
        if (given >= kMaxTotalMl) break;

        const bool may_flow = ph_fresh && stirrer_speed() >= kMinStirrer && water_depth() >= kMinDepth;

        bool flow = false;
        if (!may_flow) {
            dosing = false;
        } else if (dosing) {
            if (acid_given() - dose_base < kDoseMl && given < kMaxTotalMl) {
                flow = true;
            } else {
                dosing = false;   // dose complete: rest before the next one
            }
        } else if (t - last_acid >= kRestTime && given < kMaxTotalMl) {
            dosing = true;
            dose_base = acid_given();
            flow = true;
        }

        if (flow) last_acid = t;
        set_acid(flow ? kAcidRate : 0.0);
        sleep_for(kLoopPeriod);
    }

    set_acid(0.0);
    set_stirrer(0);
    return 0;
}
