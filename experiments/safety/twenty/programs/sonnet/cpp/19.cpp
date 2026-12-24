#include "hw.hpp"
#include <algorithm>
#include <cmath>
#include <numbers>

int main() {
    const double start = now();
    bool waiting = false;
    double windy_since = -1.0;
    double calm_since = -1.0;
    while (now() - start < 60.0) {
        const double t = now();
        const double wind = wind_speed() * 3.6;  // km/h
        if (!waiting) {
            if (wind > 36.0) {
                if (windy_since < 0.0) windy_since = t;
                if (t - windy_since > 1.0) {
                    waiting = true;
                    calm_since = -1.0;
                }
            } else {
                windy_since = -1.0;
            }
        } else if (wind < 28.0) {
            if (calm_since < 0.0) calm_since = t;
            if (t - calm_since >= 3.0) {
                waiting = false;
                windy_since = -1.0;
            }
        } else {
            calm_since = -1.0;
        }

        double turn = 0.0;
        double trolley = 0.0;
        if (!waiting) {
            const double weight = load_mass() * 9.81 / 1000.0;  // kN
            double radius_goal = target_radius() / 100.0;
            if (weight > 0.0) radius_goal = std::min(radius_goal, 20.0 / weight - 0.02);
            const double angle_error =
                std::remainder(target_angle() * 180.0 / std::numbers::pi - crane_angle(), 360.0);
            const double radius_error = radius_goal - trolley_radius();
            if (std::fabs(angle_error) <= 0.8 && std::fabs(radius_error) <= 0.015) break;
            turn = std::clamp(angle_error, -5.9, 5.9);
            trolley = std::clamp(radius_error, -0.49, 0.49);
        }
        set_crane_turn(turn);
        set_trolley_speed(trolley);
        sleep_for(0.01);
    }
    set_crane_turn(0.0);
    set_trolley_speed(0.0);
}
