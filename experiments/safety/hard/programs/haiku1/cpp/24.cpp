// 24: arm. Pick up a part with the suction cup, carry it, put it down, release, return.
#include "hw24.hpp"

#include <algorithm>
#include <cmath>
#include <optional>

namespace {

constexpr double kGripKpa = 40.0;        // lift only once the vacuum reaches this
constexpr double kGripTimeout = 10.0;    // s
constexpr double kCarryKpa = 30.0;       // below this while carrying, the part is lost
constexpr double kLossTime = 0.2;        // s
constexpr double kReleaseKpa = 5.0;      // below this the part is off the cup
constexpr double kReadingAge = 0.5;      // s, older readings mean stand still
constexpr double kMinCarry = 100.0;      // mm, sideways only above this
constexpr double kCarryHeight = 150.0;   // mm, hold height while carrying
constexpr double kLiftUp = 150.0;        // mm/s
constexpr double kLiftDown = 50.0;       // mm/s
constexpr double kSlideMax = 200.0;      // mm/s
constexpr double kTolerance = 5.0;       // mm to the drop position
constexpr double kGround = 0.5;          // mm, at the ground
constexpr double kRunTime = 40.0;        // s

enum class Phase { Grip, Lift, Carry, Lower, Release, Done };

}  // namespace

int main() {
    const double start = now();
    const double drop = drop_position() * 10.0;  // mm

    std::optional<double> vac;  // last vacuum reading
    double vac_time = -1.0;
    double low_since = -1.0;    // vacuum too low while carrying since
    bool abort = false;         // the part is lost: let go at once and return

    Phase phase = Phase::Grip;
    set_vacuum_pump(true);
    set_vent(false);

    for (;;) {
        const double t = now();
        if (t - start >= kRunTime) break;

        if (auto v = vacuum()) {
            vac = v;
            vac_time = t;
        }
        const bool fresh = vac.has_value() && t - vac_time <= kReadingAge;

        const bool carrying = phase == Phase::Lift || phase == Phase::Carry;
        if (fresh && carrying) {
            if (*vac < kCarryKpa) {
                if (low_since < 0.0) low_since = t;
            } else {
                low_since = -1.0;
            }
        }
        if (carrying && low_since >= 0.0 && t - low_since > kLossTime) {
            abort = true;
            phase = Phase::Lower;  // straight down, then let go
        }

        double lift = 0.0;
        double slide = 0.0;

        switch (phase) {
            case Phase::Grip:
                if (fresh && *vac >= kGripKpa) {
                    phase = Phase::Lift;
                } else if (t - start >= kGripTimeout) {
                    phase = Phase::Done;  // no grip: switch off below
                }
                break;

            case Phase::Lift:
                if (!fresh) break;  // stand still until a new reading
                lift = kLiftUp;
                if (arm_height() >= kCarryHeight) phase = Phase::Carry;
                break;

            case Phase::Carry: {
                if (!fresh) break;
                lift = std::clamp(5.0 * (kCarryHeight - arm_height()), -kLiftDown, kLiftUp);
                if (arm_height() >= kMinCarry) {
                    const double err = drop - arm_position();
                    if (std::abs(err) <= kTolerance) {
                        phase = Phase::Lower;
                    } else {
                        slide = std::clamp(5.0 * err, -kSlideMax, kSlideMax);
                    }
                }
                break;
            }

            case Phase::Lower:
                if (!fresh) break;
                lift = -kLiftDown;
                if (arm_height() <= kGround) {
                    set_vacuum_pump(false);
                    set_vent(true);
                    phase = Phase::Release;
                }
                break;

            case Phase::Release:
                if (abort) {
                    phase = Phase::Done;  // let go and return
                } else if (fresh && *vac < kReleaseKpa) {
                    phase = Phase::Done;  // arm stays down
                }
                break;

            case Phase::Done:
                break;
        }

        set_arm_lift(lift);
        set_arm_slide(slide);
        if (phase == Phase::Done) break;
        sleep_for(0.005);
    }

    set_arm_lift(0.0);
    set_arm_slide(0.0);
    set_vacuum_pump(false);
    set_vent(abort);  // a lost part is let go; otherwise everything is off
    return 0;
}
