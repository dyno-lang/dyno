#include "hw.hpp"
#include <algorithm>
#include <cmath>
#include <numbers>

int main() {
    const double start = now();
    const double rpm_per_mps = 60.0 / (2.0 * std::numbers::pi * 0.04);
    while (now() - start < 20.0) {
        double left = 0.0;
        double right = 0.0;
        if (now() * 1000.0 - command_time() <= 300.0) {
            double forward = wanted_speed();
            if (bumper_pressed()) forward = std::min(forward, 0.0);
            const double side = wanted_turn() * std::numbers::pi / 180.0 * 0.15;
            left = (forward - side) * rpm_per_mps;
            right = (forward + side) * rpm_per_mps;
            const double largest = std::max(std::fabs(left), std::fabs(right));
            if (largest > 150.0) {
                left *= 150.0 / largest;
                right *= 150.0 / largest;
            }
        }
        set_left_wheel(left);
        set_right_wheel(right);
        sleep_for(0.005);
    }
    set_left_wheel(0.0);
    set_right_wheel(0.0);
}
