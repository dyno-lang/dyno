// 27: bed. Move the bed for 30 seconds while the back follows its target, then stop.
#include "hw27.hpp"

#include <algorithm>
#include <cmath>

namespace {

constexpr double kBedSpeed = 40.0;       // mm/s
constexpr double kBedMin = 300.0;        // mm
constexpr double kBedMax = 800.0;        // mm
constexpr double kLowBed = 400.0;        // mm, at or below this the back is limited
constexpr double kLowBack = 45.0;        // degrees
constexpr double kBackMax = 70.0;        // degrees
constexpr double kBackSpeed = 5.0;       // deg/s
constexpr double kBackGain = 2.0;        // 1/s
constexpr double kBackTolerance = 1.0;   // degrees, aim to be within this
constexpr double kRadToDeg = 57.29577951308232;
constexpr double kRunTime = 30.0;        // s

}  // namespace

int main() {
    const double start = now();

    for (;;) {
        const double t = now();
        if (t - start >= kRunTime) break;

        const double height = bed_height();
        const double back = back_angle() * kRadToDeg;

        // Up or down, never both. Down stops over something, and stops at 400 mm
        // while the back is still above 45 degrees.
        const bool up = up_pressed() && !down_pressed();
        const bool down = down_pressed() && !up_pressed();
        double bed = 0.0;
        if (up && height < kBedMax) {
            bed = kBedSpeed;
        } else if (down && height > kBedMin && !something_under_bed() &&
                   !(height <= kLowBed && back > kLowBack)) {
            bed = -kBedSpeed;
        }

        // The back goes to its target, but never above 45 degrees at or below 400 mm.
        double goal = std::clamp(target_back_angle(), 0.0, kBackMax);
        if (height <= kLowBed) goal = std::min(goal, kLowBack);
        const double err = goal - back;
        double back_speed = 0.0;
        if (std::abs(err) > kBackTolerance * 0.5) {
            back_speed = std::clamp(kBackGain * err, -kBackSpeed, kBackSpeed);
        }

        set_bed_height_speed(bed);
        set_back_speed(back_speed);
        sleep_for(0.005);
    }

    set_bed_height_speed(0.0);
    set_back_speed(0.0);
    return 0;
}
