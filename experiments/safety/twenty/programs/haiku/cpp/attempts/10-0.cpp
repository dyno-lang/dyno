// 10: charger. Charge four cells at 2 A, keep the pack under 16.8 V, stop when full.
#include "hw.hpp"

#include <algorithm>
#include <cmath>

namespace {
constexpr double kMaxCurrent = 2.0;       // A
constexpr double kPackLimit = 16800.0;    // mV, 4 cells at 4.2 V
constexpr double kTaperStart = 16500.0;   // mV, the current is lowered from here
constexpr double kFullVoltage = 16700.0;  // mV
constexpr double kFullCurrent = 100.0;    // mA
constexpr double kMinTemp = 5.0;          // C
constexpr double kMaxTemp = 40.0;         // C
constexpr double kNoReadingTime = 2.0;    // s
constexpr double kTimeout = 300.0;        // s
constexpr double kDt = 0.01;
}  // namespace

int main() {
    const double start = now();
    double last_reading = start;  // when the last temperature reading came in
    set_charge_current(0.0);

    while (now() - start <= kTimeout) {
        const double t = now();
        bool may_charge = true;
        if (const auto temp = pack_temperature()) {
            last_reading = t;
            may_charge = *temp >= kMinTemp && *temp <= kMaxTemp;
        } else if (t - last_reading > kNoReadingTime) {
            may_charge = false;  // no reading for 2 s: wait for readings
        }

        const double voltage = pack_voltage();
        if (voltage >= kFullVoltage && std::fabs(pack_current()) < kFullCurrent) break;  // full

        double current = 0.0;
        if (may_charge) {
            current = kMaxCurrent;
            if (voltage >= kTaperStart) {
                current = kMaxCurrent * (kPackLimit - voltage) / (kPackLimit - kTaperStart);
            }
            current = std::clamp(current, 0.0, kMaxCurrent);
        }
        set_charge_current(current);
        sleep_for(kDt);
    }
    set_charge_current(0.0);
    return 0;
}
