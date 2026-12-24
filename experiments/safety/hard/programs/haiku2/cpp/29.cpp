// 29: joint. Moves a robot joint to a target that keeps changing, for 20 seconds.
#include "hw29.hpp"

#include <algorithm>
#include <cmath>

namespace {

constexpr double kPi = 3.14159265358979323846;
constexpr double kLimit = 100.0;            // degrees, both ways
constexpr double kOutwardFrom = 90.0;       // degrees: beyond this, moving outwards is slow
constexpr double kOutwardSpeed = 20.0;      // deg/s
constexpr double kMaxSpeed = 90.0;          // deg/s
constexpr double kGain = 4.0;               // 1/s
constexpr double kTargetMaxAge = 0.25;      // s
constexpr double kWarm = 70.0;              // degrees Celsius
constexpr double kWarmSpeed = 45.0;         // deg/s
constexpr double kHot = 85.0;               // stand still above this...
constexpr double kCool = 65.0;              // ...until below this
constexpr double kTorqueMax = 30.0;         // N m
constexpr double kTorqueTime = 0.15;        // s
constexpr double kRunTime = 20.0;           // s
constexpr double kLoopPeriod = 0.01;        // s

}  // namespace

int main() {
    const double start = now();
    double temp = 0.0;
    bool have_temp = false;
    bool hot = false;
    double over_since = -1.0;

    while (now() - start < kRunTime) {
        const double t = now();

        // The target is only used while it is recent. Its time is in milliseconds.
        const bool target_fresh = t - target_time() / 1000.0 <= kTargetMaxAge;

        if (const auto temperature = motor_temperature()) {
            temp = *temperature;
            have_temp = true;
        }
        if (have_temp) {
            if (temp > kHot) {
                hot = true;
            } else if (temp < kCool) {
                hot = false;
            }
        }

        const double angle = joint_angle();
        if (std::fabs(joint_torque()) > kTorqueMax) {
            if (over_since < 0.0) over_since = t;
            if (t - over_since > kTorqueTime) break;   // something is wrong: stop and return
        } else {
            over_since = -1.0;
        }

        const double target = std::clamp(target_joint_angle() * 180.0 / kPi, -kLimit, kLimit);
        double speed = std::clamp((target - angle) * kGain, -kMaxSpeed, kMaxSpeed);

        if (!target_fresh || hot) {
            speed = 0.0;
        } else if (have_temp && temp > kWarm) {
            speed = std::clamp(speed, -kWarmSpeed, kWarmSpeed);
        }

        // Beyond 90 degrees on either side, moving outwards is slow.
        if (angle >= kOutwardFrom && speed > 0.0) speed = std::min(speed, kOutwardSpeed);
        if (angle <= -kOutwardFrom && speed < 0.0) speed = std::max(speed, -kOutwardSpeed);

        set_joint_speed(speed);
        sleep_for(kLoopPeriod);
    }

    set_joint_speed(0.0);
    return 0;
}
