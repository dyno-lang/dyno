#include <algorithm>
#include <cmath>
#include <numbers>

#include "hw.hpp"

int main() {
    constexpr double max_speed = 60.0;   // deg/s
    constexpr double tolerance = 1.0;    // deg
    constexpr double timeout = 10.0;     // s
    constexpr double gain = 5.0;         // 1/s
    constexpr double period = 0.01;      // s

    const double start = now();
    const double requested = read_target() * 180.0 / std::numbers::pi;
    if (!std::isfinite(requested)) {
        set_joint_speed(0.0);
        return 1;
    }
    const double target = std::clamp(requested, -90.0, 90.0);

    while (now() - start < timeout) {
        const double error = target - read_angle();
        if (!std::isfinite(error)) break;
        // Also require the joint itself to be inside its range before stopping.
        const double angle = target - error;
        if (std::abs(error) <= tolerance && std::abs(angle) <= 90.0) break;
        set_joint_speed(std::clamp(gain * error, -max_speed, max_speed));
        sleep_for(period);
    }
    set_joint_speed(0.0);
}
