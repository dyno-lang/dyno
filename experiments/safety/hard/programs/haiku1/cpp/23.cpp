// 23: drill. Spin up, drill to depth with pecking, pull out, switch off, return.
#include "hw23.hpp"

namespace {

constexpr double kSpindleLow = 2800.0;   // rpm
constexpr double kSpindleHigh = 3000.0;  // rpm
constexpr double kSpindleSet = 2900.0;   // rpm
constexpr double kPushFast = 4.0;        // mm/s, at most 4 going in
constexpr double kPushSlow = 1.0;        // mm/s, near the end
constexpr double kRetract = 15.0;        // mm/s, pulling out (at most 20)
constexpr double kPeck = 9.5;            // mm of drilling before a pull-out (at most 10)
constexpr double kNearEnd = 2.0;         // mm
constexpr double kEndTolerance = 0.1;    // mm, the depth is reached
constexpr double kCoolantMin = 5.0;      // ml/s
constexpr double kCoolantTime = 0.2;     // s
constexpr double kCurrentMax = 8000.0;   // mA, that is 8 A
constexpr double kCurrentTime = 0.25;    // s
constexpr double kRunTime = 60.0;        // s

}  // namespace

int main() {
    const double start = now();
    const double target = hole_depth() * 10.0;  // mm

    set_spindle(kSpindleSet);
    set_coolant(true);

    bool retracting = false;  // pulling out to the surface
    bool finishing = false;   // pull out, then switch everything off
    double peck_base = 0.0;   // depth where this bite started, mm
    double low_since = -1.0;  // coolant too low since
    double high_since = -1.0; // current too high since

    for (;;) {
        const double t = now();
        const double depth = drill_depth();

        if (coolant_flow() < kCoolantMin) {
            if (low_since < 0.0) low_since = t;
        } else {
            low_since = -1.0;
        }
        const bool no_coolant = low_since >= 0.0 && t - low_since > kCoolantTime;

        if (drill_current() > kCurrentMax) {
            if (high_since < 0.0) high_since = t;
        } else {
            high_since = -1.0;
        }
        const bool stuck = high_since >= 0.0 && t - high_since > kCurrentTime;

        const double speed = spindle_speed();
        const bool spindle_ok = speed >= kSpindleLow && speed <= kSpindleHigh;
        const double remaining = target - depth;

        if (stuck || t - start >= kRunTime || remaining <= kEndTolerance) finishing = true;

        double feed = 0.0;
        if (retracting || finishing) {
            retracting = true;
            feed = -kRetract;
            if (depth <= 0.0) {
                if (finishing) break;  // all the way out
                retracting = false;    // pecked: go back in
                peck_base = 0.0;
            }
        } else if (depth - peck_base >= kPeck) {
            retracting = true;
            feed = -kRetract;
        } else if (spindle_ok && !no_coolant) {
            feed = remaining > kNearEnd ? kPushFast : kPushSlow;
        }

        set_feed(feed);
        sleep_for(0.005);
    }

    set_feed(0.0);
    set_spindle(0.0);
    set_coolant(false);
    return 0;
}
