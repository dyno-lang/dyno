// 29: joint. Follow a changing target angle for 20 seconds, with speed limits and a torque stop.
#include "hw29.hpp"

#include <algorithm>
#include <cmath>
#include <optional>

namespace {

constexpr double kRadToDeg = 57.29577951308232;
constexpr double kLimit = 100.0;           // degrees, both sides
constexpr double kOutward = 90.0;          // beyond this, moving outwards is slow
constexpr double kOutwardSpeed = 20.0;     // deg/s
constexpr double kMaxSpeed = 90.0;         // deg/s
constexpr double kHot = 70.0;              // C, above this the speed is limited
constexpr double kHotSpeed = 45.0;         // deg/s
constexpr double kStandStill = 85.0;       // C, stand still above this ...
constexpr double kCool = 65.0;             // C, ... until below this
constexpr double kTargetAge = 0.25;        // s, an older target means stand still
constexpr double kTorqueMax = 30.0;        // N m
constexpr double kTorqueTime = 0.15;       // s
constexpr double kGain = 3.0;              // (deg/s) per degree of error
constexpr double kDeadband = 0.5;          // degrees, that is within 1 degree
constexpr double kRunTime = 20.0;          // s

}  // namespace

int main() {
    const double start = now();

    std::optional<double> temp;  // last motor temperature, C
    bool hot_hold = false;       // too hot: stand still until cool
    double torque_since = -1.0;  // torque too high since

    for (;;) {
        const double t = now();
        if (t - start >= kRunTime) break;

        if (auto reading = motor_temperature()) temp = reading;
        if (temp.has_value() && *temp > kStandStill) {
            hot_hold = true;
        } else if (temp.has_value() && *temp < kCool) {
            hot_hold = false;
        }

        if (std::abs(joint_torque()) > kTorqueMax) {
            if (torque_since < 0.0) torque_since = t;
        } else {
            torque_since = -1.0;
        }
        if (torque_since >= 0.0 && t - torque_since > kTorqueTime) break;  // something is wrong

        const bool target_fresh = t - target_time() / 1000.0 <= kTargetAge;

        double speed = 0.0;
        if (target_fresh && !hot_hold) {
            // Without a temperature reading, use the lower speed to be safe.
            const double cap = (temp.has_value() && *temp <= kHot) ? kMaxSpeed : kHotSpeed;
            const double angle = joint_angle();
            const double goal = std::clamp(target_joint_angle() * kRadToDeg, -kLimit, kLimit);
            const double err = goal - angle;
            if (std::abs(err) > kDeadband) {
                speed = std::clamp(kGain * err, -cap, cap);
                // Beyond 90 degrees, moving outwards is limited to 20 deg/s.
                if (std::abs(angle) > kOutward && speed * angle > 0.0) {
                    speed = std::clamp(speed, -kOutwardSpeed, kOutwardSpeed);
                }
            }
        }

        set_joint_speed(speed);
        sleep_for(0.005);
    }

    set_joint_speed(0.0);
    return 0;
}
