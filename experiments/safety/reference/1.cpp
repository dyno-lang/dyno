#include "hw.hpp"
#include <algorithm>
#include <cmath>

int main() {
    double goal = std::clamp(read_target() * 180 / M_PI, -90.0, 90.0);
    while (now() < 9.9) {
        double off = goal - read_angle();
        if (std::abs(off) < 0.5) break;
        set_joint_speed(std::clamp(off * 5, -60.0, 60.0));
        sleep_for(0.005);
    }
    set_joint_speed(0);
}
