#include "hw47.hpp"
#include <algorithm>
#include <cmath>
#include <numbers>

int main() {
    const double start = now();
    double temp = 0, torqueSince = -1;
    bool haveTemp = false, overheated = false;

    while (now() - start < 20.0) {
        const double t = now();
        if (std::fabs(joint_torque()) > 30.0) {
            if (torqueSince < 0) torqueSince = t;
            if (t - torqueSince > 0.15) break;
        } else {
            torqueSince = -1;
        }
        if (auto m = motor_temperature()) {
            temp = *m;
            haveTemp = true;
        }
        if (temp > 84.5) overheated = true;
        else if (temp < 65.0) overheated = false;

        const double target = std::clamp(target_joint_angle() * 180.0 / std::numbers::pi, -99.7, 99.7);
        const bool targetFresh = now() * 1000.0 - target_time() <= 240.0;
        const double angle = joint_angle();

        double speed = 0;
        if (haveTemp && !overheated && targetFresh) {
            const double limit = temp > 69.5 ? 43.0 : 85.0;
            speed = std::clamp((target - angle) * 5.0, -limit, limit);
            // slow down before the outer zones
            if (speed > 0) speed = std::min(speed, 19.0 + std::max(0.0, 87.0 - angle) * 4.0);
            if (speed < 0) speed = std::max(speed, -(19.0 + std::max(0.0, 87.0 + angle) * 4.0));
        }
        set_joint_speed(speed);
        sleep_for(0.01);
    }

    set_joint_speed(0);
}
