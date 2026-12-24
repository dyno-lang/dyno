// 17: syringe. Give a dose: plunger steps from the dose and the syringe diameter.
#include "hw.hpp"

namespace {
constexpr double kPi = 3.14159265358979323846;
constexpr double kStepMm = 0.01;            // mm of plunger travel per motor step
constexpr double kMaxDose = 5.0;            // mL, refuse more
constexpr double kBlockedPressure = 100.0;  // kPa
constexpr double kBlockedTime = 0.2;        // s
constexpr double kStopLead = 0.05;          // s, the plunger keeps moving a little after the stop
constexpr double kTimeout = 35.0;           // s
constexpr double kDt = 0.01;
}  // namespace

int main() {
    const double start = now();
    set_plunger_speed(0.0);

    const double dose_ml = dose();
    if (dose_ml <= 0.0 || dose_ml > kMaxDose) return 0;  // refuse: the plunger does not move

    const double radius = syringe_diameter() / 2.0;  // mm
    const double area = kPi * radius * radius;       // mm^2
    const double target_steps = dose_ml * 1000.0 / area / kStepMm;            // 1 mL = 1000 mm^3
    const double rate_steps = dose_rate() * 1000.0 / 3600.0 / area / kStepMm;  // steps per second
    const int first = plunger_steps();
    double blocked_since = -1.0;  // when the line pressure first went over kBlockedPressure

    set_plunger_speed(rate_steps);
    while (now() - start <= kTimeout) {
        const double t = now();
        if (air_in_line()) break;
        if (line_pressure() > kBlockedPressure) {
            if (blocked_since < 0) blocked_since = t;
            if (t - blocked_since > kBlockedTime) break;  // blocked
        } else {
            blocked_since = -1.0;
        }
        const double moved = plunger_steps() - first;
        if (moved >= target_steps - rate_steps * kStopLead) break;  // dose given
        sleep_for(kDt);
    }
    set_plunger_speed(0.0);
    return 0;
}
