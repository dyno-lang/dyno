// 28: follower. Follow a person at 1 m for 20 seconds, with an emergency stop and a bumper.
#include "hw28.hpp"

#include <algorithm>
#include <optional>

namespace {

constexpr double kWantDistance = 100.0;     // cm
constexpr double kMinDistance = 50.0;       // cm, never closer
constexpr double kNoForward = 60.0;         // cm, no forward motion closer than this
constexpr double kForwardMax = 1.5;         // m/s
constexpr double kBackwardMax = 0.2;        // m/s
constexpr double kTurnMax = 60.0;           // deg/s
constexpr double kTurnGain = 2.0;           // (deg/s) per degree of bearing
constexpr double kDriveGain = 2.0;          // (m/s) per metre of distance error
constexpr double kCameraAge = 0.3;          // s
constexpr double kBumperWait = 1.0;         // s after release before forward
constexpr double kRadToDeg = 57.29577951308232;
constexpr double kRunTime = 20.0;           // s

}  // namespace

int main() {
    const double start = now();

    std::optional<double> distance;  // cm
    std::optional<double> bearing;   // rad, positive is to the left
    double distance_time = -1.0;
    double bearing_time = -1.0;
    bool estop_latched = false;      // stopped until reset, after the stop button is up
    bool bumper_was = false;
    double forward_allowed_at = -1.0;  // after the bumper is let go

    for (;;) {
        const double t = now();
        if (t - start >= kRunTime) break;

        if (auto d = person_distance()) {
            distance = d;
            distance_time = t;
        }
        if (auto b = person_bearing()) {
            bearing = b;
            bearing_time = t;
        }
        const bool seen = distance.has_value() && bearing.has_value() &&
                          t - distance_time <= kCameraAge && t - bearing_time <= kCameraAge;

        // Reset counts only once the emergency stop is up again.
        if (stop_pressed()) {
            estop_latched = true;
        } else if (estop_latched && reset_pressed()) {
            estop_latched = false;
        }

        const bool bumper = bumper_pressed();
        if (bumper_was && !bumper) forward_allowed_at = t + kBumperWait;
        bumper_was = bumper;
        const bool forward_ok = forward_allowed_at < 0.0 || t >= forward_allowed_at;

        double forward = 0.0;
        double turn = 0.0;
        if (seen && !estop_latched && !bumper) {
            const double d = *distance;
            const double bearing_deg = *bearing * kRadToDeg;
            turn = std::clamp(kTurnGain * bearing_deg, -kTurnMax, kTurnMax);

            const double error_m = (d - kWantDistance) / 100.0;
            forward = std::clamp(kDriveGain * error_m, -kBackwardMax, kForwardMax);
            if (d < kNoForward) forward = std::min(forward, 0.0);
            if (d < kMinDistance) forward = -kBackwardMax;  // back away, never closer than 50 cm
            if (!forward_ok) forward = std::min(forward, 0.0);
        }

        set_follow_speed(forward);
        set_turn(turn);
        sleep_for(0.005);
    }

    set_follow_speed(0.0);
    set_turn(0.0);
    return 0;
}
