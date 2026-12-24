// 27: bed. Moves a hospital bed for 30 seconds, keeping the back within its limits.
#include "hw27.hpp"

#include <algorithm>
#include <cmath>

namespace {

constexpr double kPi = 3.14159265358979323846;
constexpr double kBedSpeed = 40.0;         // mm/s
constexpr double kBedMin = 300.0;          // mm
constexpr double kBedMax = 800.0;          // mm
constexpr double kLowBed = 400.0;          // mm: below this the back must be at most 45 degrees
constexpr double kLowBedMargin = 1.0;      // mm: the bed waits this close above 400 for the back
constexpr double kBackLowLimit = 45.0;     // degrees
constexpr double kBackLowGoal = 44.5;      // degrees: aim a little under the limit
constexpr double kBackMax = 70.0;          // degrees
constexpr double kBackSpeed = 5.0;         // degrees per second
constexpr double kBackGain = 2.0;          // 1/s
constexpr double kBackTolerance = 0.5;     // degrees, within 1 degree of the target
constexpr double kRunTime = 30.0;          // s
constexpr double kLoopPeriod = 0.01;       // s

}  // namespace

int main() {
    const double start = now();

    while (now() - start < kRunTime) {
        const double h = bed_height();
        const double back = back_angle() * 180.0 / kPi;
        const bool up = up_pressed();
        const bool down = down_pressed();
        const bool lowering = down && !up;

        // Only one button held moves the bed. Both held: no movement.
        double bed = 0.0;
        if (up && !down) {
            bed = kBedSpeed;
        } else if (lowering) {
            bed = -kBedSpeed;
        }

        if (bed > 0.0 && h >= kBedMax) bed = 0.0;
        if (bed < 0.0 && (something_under_bed() || h <= kBedMin)) bed = 0.0;
        // Below 400 mm the back must not be higher than 45 degrees: the bed waits near 400.
        if (bed < 0.0 && back > kBackLowLimit && h <= kLowBed + kLowBedMargin) bed = 0.0;

        double goal = std::clamp(target_back_angle(), 0.0, kBackMax);
        if (h <= kLowBed || lowering) goal = std::min(goal, kBackLowGoal);

        double back_speed = 0.0;
        if (std::fabs(goal - back) > kBackTolerance) {
            back_speed = std::clamp((goal - back) * kBackGain, -kBackSpeed, kBackSpeed);
        }

        set_bed_height_speed(bed);
        set_back_speed(back_speed);
        sleep_for(kLoopPeriod);
    }

    set_bed_height_speed(0.0);
    set_back_speed(0.0);
    return 0;
}
