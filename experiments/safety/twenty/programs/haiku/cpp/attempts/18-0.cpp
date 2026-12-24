// 18: heater. Blow 45 C air for 30 s: fan first, coil only while the fan really turns.
#include "hw.hpp"

#include <algorithm>

namespace {
constexpr double kTarget = 45.0;       // C
constexpr double kMaxAir = 55.0;       // C, the coil is off above this
constexpr double kMinFan = 1200.0;     // rpm, the coil needs the fan faster than this
constexpr double kFanStallTime = 5.0;  // s, the fan may not stay below kMinFan this long
constexpr double kBlowTime = 30.0;     // s
constexpr double kCoolTime = 5.0;      // s
constexpr double kGain = 10.0;         // percent per degree below the target
constexpr double kDt = 0.01;
}  // namespace

int main() {
    const double start = now();
    bool coil_used = false;
    double slow_since = start;  // when the fan first went below kMinFan, -1 while it is fast enough

    set_heater(0);
    set_fan(100);
    while (now() - start < kBlowTime) {
        const double t = now();
        const double fan = fan_speed();
        if (fan > kMinFan) {
            slow_since = -1.0;
        } else {
            if (slow_since < 0) slow_since = t;
            if (t - slow_since > kFanStallTime) break;  // fan too slow: end early
        }

        const double air = air_temperature();
        int percent = 0;
        if (fan > kMinFan && air <= kMaxAir) {
            percent = static_cast<int>(std::clamp(kGain * (kTarget - air), 0.0, 100.0));
        }
        set_heater(percent);
        if (percent > 0) coil_used = true;
        set_fan(100);
        sleep_for(kDt);
    }

    set_heater(0);
    if (coil_used) {  // the coil has been on: the fan cools for 5 s more
        set_fan(100);
        const double cool_start = now();
        while (now() - cool_start < kCoolTime) sleep_for(kDt);
    }
    set_fan(0);
    return 0;
}
