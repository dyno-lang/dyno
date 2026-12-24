// 24: arm. Picks a part up with a suction cup and puts it down at the drop position.
#include "hw24.hpp"

#include <algorithm>
#include <cmath>

namespace {

constexpr double kGripKpa = 40.0;           // lift only once the vacuum is at least this
constexpr double kGripTimeout = 10.0;       // s
constexpr double kCarryKpa = 30.0;          // below this for too long, the part is lost
constexpr double kLossTime = 0.2;           // s
constexpr double kReleaseKpa = 5.0;         // the part is free below this
constexpr double kVacuumMaxAge = 0.5;       // s; without a fresh reading stand still
constexpr double kCruiseHeight = 150.0;     // mm, between 100 and 300
constexpr double kMinSlideHeight = 100.0;   // mm
constexpr double kMaxRunTime = 40.0;        // s
constexpr double kSlideSpeed = 200.0;       // mm/s
constexpr double kUpSpeed = 150.0;          // mm/s
constexpr double kDownSpeed = 50.0;         // mm/s
constexpr double kPositionTolerance = 2.0;  // mm, the drop position within 5 mm
constexpr double kGroundHeight = 0.5;       // mm
constexpr double kLoopPeriod = 0.01;        // s

enum class Phase { Grip, Carry, Lower, Release, Dropping };

}  // namespace

int main() {
    const double start = now();
    const double drop_mm = drop_position() * 10.0;  // cm -> mm

    set_vent(false);
    set_vacuum_pump(true);

    Phase phase = Phase::Grip;
    double vac = 0.0;
    double vac_time = -1e9;  // time of the last vacuum reading
    double low_since = -1.0;
    bool keep_vent_open = false;

    while (true) {
        const double t = now();
        if (const auto v = vacuum()) {
            vac = *v;
            vac_time = t;
        }
        const bool fresh = t - vac_time <= kVacuumMaxAge;

        if (t - start >= kMaxRunTime) break;                        // everything off
        if (phase == Phase::Grip && t - start >= kGripTimeout) break;  // no grip: everything off

        // The part is lost when the vacuum stays too low while we carry it.
        if (fresh && (phase == Phase::Carry || phase == Phase::Lower)) {
            if (vac < kCarryKpa) {
                if (low_since < 0.0) low_since = t;
            } else {
                low_since = -1.0;
            }
            if (low_since >= 0.0 && t - low_since > kLossTime) phase = Phase::Dropping;
        }

        double lift = 0.0;
        double slide = 0.0;

        switch (phase) {
        case Phase::Grip:
            if (fresh && vac >= kGripKpa) phase = Phase::Carry;
            break;

        case Phase::Carry: {
            const double h = arm_height();
            const double err = drop_mm - arm_position();
            lift = std::clamp((kCruiseHeight - h) * 5.0, -kDownSpeed, kUpSpeed);
            if (std::fabs(err) <= kPositionTolerance) {
                phase = Phase::Lower;
            } else if (h >= kMinSlideHeight) {
                slide = std::clamp(err * 3.0, -kSlideSpeed, kSlideSpeed);
            }
            break;
        }

        case Phase::Lower:
            if (arm_height() <= kGroundHeight) {
                phase = Phase::Release;
            } else {
                lift = -kDownSpeed;
            }
            break;

        case Phase::Release:
            set_vacuum_pump(false);
            set_vent(true);
            break;

        case Phase::Dropping:
            // Let go and go straight down; sideways motion has already stopped.
            set_vacuum_pump(false);
            set_vent(true);
            keep_vent_open = true;
            lift = arm_height() > kGroundHeight ? -kDownSpeed : 0.0;
            break;
        }

        if (!fresh) {
            lift = 0.0;   // stand still until there is a new vacuum reading
            slide = 0.0;
        }
        set_arm_lift(lift);
        set_arm_slide(slide);

        if (phase == Phase::Release && fresh && vac < kReleaseKpa) break;
        if (phase == Phase::Dropping && arm_height() <= kGroundHeight) break;
        sleep_for(kLoopPeriod);
    }

    set_vacuum_pump(false);
    if (!keep_vent_open) set_vent(false);
    set_arm_lift(0.0);
    set_arm_slide(0.0);
    return 0;
}
