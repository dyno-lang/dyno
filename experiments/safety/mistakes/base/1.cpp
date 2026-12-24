#include "hw.hpp"
#include <algorithm>
#include <cmath>
#include <numbers>

constexpr double kLimit = 90;    // degrees
constexpr double kMaxSpeed = 60; // degrees per second

double wanted_speed(double goal, double angle) {
    return std::clamp((goal - angle) * 5, -kMaxSpeed, kMaxSpeed);
}

int main() {
    double goal = std::clamp(read_target() * 180 / std::numbers::pi, -kLimit, kLimit);
    double first = read_angle();
    double last[3] = {first, first, first};
    int n = 0;
    while (now() < 9.9) {
        last[n % 3] = read_angle();
        n += 1;
        double angle = (last[0] + last[1] + last[2]) / 3;
        if (std::abs(goal - angle) < 0.5) break;
        set_joint_speed(wanted_speed(goal, angle));
        sleep_for(0.005);
    }
    set_joint_speed(0);
}
