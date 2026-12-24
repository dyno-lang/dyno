#include "hw27.hpp"
#include <algorithm>
#include <cmath>
#include <numbers>

int main() {
    const double start = now();

    while (now() - start < 30.0) {
        const bool up = up_pressed();
        const bool down = down_pressed();
        const double h = bed_height();
        const double back = back_angle() * 180.0 / std::numbers::pi;
        const bool lowering = down && !up;

        double goal = std::clamp(target_back_angle(), 0.0, 70.0);
        if (h < 401.5 || lowering) goal = std::min(goal, 44.6);

        double bed = 0;
        if (up && !down) {
            if (h < 798.0) bed = std::clamp((799.0 - h) * 4.0, 0.0, 38.0);
        } else if (lowering && !something_under_bed()) {
            const double floor = back > 45.0 ? 402.0 : 302.0;
            if (h > floor) bed = -std::clamp((h - floor + 1.0) * 4.0, 0.0, 38.0);
        }

        const double err = goal - back;
        double speed = 0;
        if (std::fabs(err) > 0.3) speed = std::clamp(err * 3.0, -4.8, 4.8);

        set_bed_height_speed(bed);
        set_back_speed(speed);
        sleep_for(0.01);
    }

    set_bed_height_speed(0);
    set_back_speed(0);
}
