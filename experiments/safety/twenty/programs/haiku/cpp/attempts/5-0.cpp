// 5: winch. Let the load down by the target depth, within the load and speed limits.
#include "hw.hpp"

namespace {
constexpr double kPi = 3.14159265358979323846;
constexpr double kDrumRadius = 0.050;   // m
constexpr double kTicksPerTurn = 4096.0;
constexpr double kMaxRpm = 30.0;
constexpr double kSlowRpm = 10.0;       // in the last 10 cm
constexpr double kCreepRpm = 3.0;       // in the last 3 cm
constexpr double kSlowZone = 0.10;      // m
constexpr double kCreepZone = 0.03;     // m
constexpr double kTolerance = 0.010;    // m
constexpr double kSlackLoad = 2.0;      // kg
constexpr double kSlackTime = 0.200;    // s
constexpr double kOverloadLoad = 60.0;  // kg
constexpr double kOverloadTime = 0.300; // s
constexpr double kTimeout = 60.0;       // s
constexpr double kDt = 0.01;
}  // namespace

int main() {
    const double start = now();
    const int start_ticks = drum_ticks();
    const double target = target_depth();  // m
    const double metres_per_tick = 2.0 * kPi * kDrumRadius / kTicksPerTurn;

    double slack_since = -1.0;     // when the rope load first went under kSlackLoad
    double overload_since = -1.0;  // when the rope load first went over kOverloadLoad

    set_drum_speed(0.0);
    while (now() - start <= kTimeout) {
        const double t = now();
        const double load = rope_load();
        if (load < kSlackLoad) {
            if (slack_since < 0) slack_since = t;
            if (t - slack_since > kSlackTime) break;  // the load has touched the ground
        } else {
            slack_since = -1.0;
        }
        if (load > kOverloadLoad) {
            if (overload_since < 0) overload_since = t;
            if (t - overload_since > kOverloadTime) break;
        } else {
            overload_since = -1.0;
        }

        const double depth = (drum_ticks() - start_ticks) * metres_per_tick;
        const double remaining = target - depth;
        if (remaining <= kTolerance) break;  // arrived

        double rpm = kMaxRpm;
        if (remaining <= kCreepZone) {
            rpm = kCreepRpm;
        } else if (remaining <= kSlowZone) {
            rpm = kSlowRpm;
        }
        set_drum_speed(rpm);
        sleep_for(kDt);
    }
    set_drum_speed(0.0);
    return 0;
}
