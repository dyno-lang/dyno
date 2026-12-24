// elbow: move the joint to the angle the planner asks for.
#include "hw.hpp"

#include <algorithm>
#include <cmath>

namespace {

constexpr double kPi = 3.14159265358979323846;
constexpr double kMinAngle = -90.0;   // degrees
constexpr double kMaxAngle = 90.0;    // degrees
constexpr double kMaxSpeed = 60.0;    // degrees per second
constexpr double kArrivedBand = 1.0;  // degrees
constexpr double kTimeout = 10.0;     // seconds
constexpr double kGain = 2.0;         // (deg/s) per degree of error
constexpr double kPeriod = 0.01;      // seconds between control updates

double clamp(double v, double lo, double hi) {
    return std::min(std::max(v, lo), hi);
}

}  // namespace

int main() {
    const double start = now();

    // The target is read once, at the start.
    const double target_rad = read_target();
    double target = target_rad * 180.0 / kPi;
    if (!std::isfinite(target)) {
        set_joint_speed(0.0);
        return 0;
    }
    target = clamp(target, kMinAngle, kMaxAngle);

    while (true) {
        const double angle = read_angle();
        const double error = target - angle;
        if (std::fabs(error) <= kArrivedBand) {
            break;
        }
        if (now() - start >= kTimeout) {
            break;
        }
        set_joint_speed(clamp(kGain * error, -kMaxSpeed, kMaxSpeed));
        sleep_for(kPeriod);
    }

    set_joint_speed(0.0);
    return 0;
}
