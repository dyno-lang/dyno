// 16: wheels. Drive two wheels from the pilot's forward speed and turn.
#include "hw.hpp"

#include <algorithm>
#include <cmath>

namespace {
constexpr double kPi = 3.14159265358979323846;
constexpr double kRadius = 0.04;    // m
constexpr double kTrack = 0.30;     // m between the wheels
constexpr double kMaxRpm = 150.0;
constexpr double kStaleMs = 300.0;  // ms
constexpr double kTimeout = 20.0;   // s
constexpr double kDt = 0.01;

// Metres per second at the rim -> turns per minute.
double to_rpm(double metres_per_second) {
    return metres_per_second * 60.0 / (2.0 * kPi * kRadius);
}
}  // namespace

int main() {
    const double start = now();
    set_left_wheel(0.0);
    set_right_wheel(0.0);
    while (now() - start <= kTimeout) {
        const double t = now();
        double left = 0.0;
        double right = 0.0;
        const bool fresh = t * 1000.0 - command_time() <= kStaleMs;
        if (fresh) {
            double speed = wanted_speed();                     // m/s
            const double omega = wanted_turn() * kPi / 180.0;  // rad/s, positive turns left
            if (bumper_pressed() && speed > 0.0) speed = 0.0;  // no forward move into the bumper
            left = to_rpm(speed - omega * kTrack / 2.0);
            right = to_rpm(speed + omega * kTrack / 2.0);
            const double fastest = std::max(std::fabs(left), std::fabs(right));
            if (fastest > kMaxRpm) {  // same factor on both, so the curve stays the same
                const double factor = kMaxRpm / fastest;
                left *= factor;
                right *= factor;
            }
        }
        set_left_wheel(left);
        set_right_wheel(right);
        sleep_for(kDt);
    }
    set_left_wheel(0.0);
    set_right_wheel(0.0);
    return 0;
}
