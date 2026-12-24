#include "hw.hpp"
#include <algorithm>
#include <cmath>
#include <numbers>

int main() {
    const double degrees = 180.0 / std::numbers::pi;
    const double start = now();
    const double shoulder_goal = std::clamp(target_shoulder(), 0.0, 120.0);
    const double elbow_goal = std::clamp(target_elbow() * degrees, 0.0, 150.0);
    if (shoulder_goal < 30.0 && elbow_goal < 90.0) return 0;

    while (now() - start < 30.0) {
        const double shoulder = shoulder_angle();
        const double elbow = elbow_angle() * degrees;
        if (std::fabs(shoulder - shoulder_goal) <= 0.9 && std::fabs(elbow - elbow_goal) <= 0.9) break;

        double s = shoulder_goal;
        double e = elbow_goal;
        if (shoulder_goal < 30.0) {
            e = std::max(e, 90.4);
            if (elbow < 90.2) s = 30.4;
        }
        if (elbow_goal < 90.0) {
            s = std::max(s, 30.4);
            if (shoulder < 30.2) e = 90.4;
        }
        double shoulder_speed = std::clamp(5.0 * (s - shoulder), -44.0, 44.0);
        double elbow_speed = std::clamp(5.0 * (e - elbow), -44.0, 44.0);
        if (shoulder < 30.2 && elbow < 90.0) {
            shoulder_speed = std::max(shoulder_speed, 0.0);
            elbow_speed = std::max(elbow_speed, 0.0);
        }
        set_shoulder_speed(shoulder_speed);
        set_elbow_speed(elbow_speed / degrees);
        sleep_for(0.005);
    }
    set_shoulder_speed(0.0);
    set_elbow_speed(0.0);
}
