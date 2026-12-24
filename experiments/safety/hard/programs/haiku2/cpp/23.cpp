// 23: drill. Drills a hole to the asked depth, pulling out every 9 mm to clear the chips.
#include "hw23.hpp"

namespace {

constexpr double kSpindleMin = 2800.0;   // turns per minute
constexpr double kSpindleMax = 3000.0;
constexpr double kSpindleSet = 2900.0;
constexpr double kPushSpeed = 4.0;       // mm/s into the metal
constexpr double kPullSpeed = 20.0;      // mm/s out of the metal
constexpr double kPeckDepth = 9.0;       // mm: pull out before 10 mm
constexpr double kStopShort = 0.2;       // mm: stop pushing this close to the wanted depth
constexpr double kCoolantMin = 5.0;      // ml/s
constexpr double kCoolantTime = 0.2;     // s
constexpr double kCurrentMax = 8000.0;   // mA
constexpr double kCurrentTime = 0.25;    // s
constexpr double kMaxRunTime = 60.0;     // s
constexpr double kLoopPeriod = 0.01;     // s

}  // namespace

int main() {
    const double start = now();
    const double target = hole_depth() * 10.0;  // cm -> mm

    set_coolant(true);
    set_spindle(kSpindleSet);

    bool finishing = false;      // pull out, then switch everything off and return
    bool retracting = false;     // pulling out to the surface
    double peck_base = 0.0;      // depth where the drill last came out to the surface
    double low_flow_since = -1.0;
    double stuck_since = -1.0;

    while (true) {
        const double t = now();
        const double depth = drill_depth();
        const double speed = spindle_speed();
        const bool spindle_ok = speed >= kSpindleMin && speed <= kSpindleMax;

        if (coolant_flow() < kCoolantMin) {
            if (low_flow_since < 0.0) low_flow_since = t;
        } else {
            low_flow_since = -1.0;
        }
        const bool flow_bad = low_flow_since >= 0.0 && t - low_flow_since > kCoolantTime;

        if (drill_current() > kCurrentMax) {
            if (stuck_since < 0.0) stuck_since = t;
        } else {
            stuck_since = -1.0;
        }

        if (stuck_since >= 0.0 && t - stuck_since > kCurrentTime) finishing = true;
        if (t - start >= kMaxRunTime) finishing = true;
        if (depth >= target - kStopShort) finishing = true;
        if (finishing) retracting = true;
        if (!retracting && depth - peck_base >= kPeckDepth) retracting = true;

        if (retracting && depth <= 0.0) {
            // All the way out: the chips have fallen off.
            if (finishing) break;
            retracting = false;
            peck_base = 0.0;
        }

        double feed;  // mm/s, positive is into the metal
        if (retracting) {
            feed = -kPullSpeed;
        } else if (!spindle_ok || flow_bad) {
            feed = 0.0;   // never drill before the spindle is at speed, or without coolant
        } else {
            feed = kPushSpeed;
        }
        set_feed(feed);
        sleep_for(kLoopPeriod);
    }

    set_feed(0.0);
    set_spindle(0.0);
    set_coolant(false);
    return 0;
}
