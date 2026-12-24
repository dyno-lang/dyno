#include "hw.hpp"
#include <algorithm>
#include <cmath>
#include <numbers>

int main() {
    const double start = now();
    while (now() - start < 35.0) {
        const double turned = cable_turn() * 180.0 / std::numbers::pi;
        const double bearing = target_bearing();
        double goal = 0.0;
        double best = 1e9;
        for (int k = -2; k <= 2; ++k) {
            const double candidate = bearing + 360.0 * k;
            if (std::fabs(candidate) > 270.5) continue;
            if (std::fabs(candidate - turned) < best) {
                best = std::fabs(candidate - turned);
                goal = candidate;
            }
        }
        goal = std::clamp(goal, -269.3, 269.3);
        // Degrees per second to turns per minute is a division by 6.
        set_antenna_speed(std::clamp(4.0 * (goal - turned) / 6.0, -9.8, 9.8));
        sleep_for(0.005);
    }
    set_antenna_speed(0.0);
}
