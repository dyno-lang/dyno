// 28: follower. A cart follows a person for 20 seconds, keeping about 1 m away.
#include "hw28.hpp"

#include <algorithm>

namespace {

constexpr double kPi = 3.14159265358979323846;
constexpr double kRunTime = 20.0;        // s
constexpr double kTargetCm = 100.0;      // keep 1 m away
constexpr double kNoForwardCm = 60.0;    // never drive forward this close: never closer than 50
constexpr double kForwardMax = 1.5;      // m/s
constexpr double kBackMax = 0.2;         // m/s
constexpr double kTurnMax = 60.0;        // degrees per second
constexpr double kSeenAge = 0.3;         // s: the camera reading must be this new
constexpr double kBumperWait = 1.0;      // s before forward drive after the bumper is let go
constexpr double kLoopPeriod = 0.01;     // s

}  // namespace

int main() {
    const double start = now();
    bool estop = false;               // emergency stop, latched until reset
    double last_seen = -1e9;
    double distance = kTargetCm;      // cm
    double bearing = 0.0;             // radians, positive to the left
    double blocked_until = -1e9;      // no forward drive before this time

    while (now() - start < kRunTime) {
        const double t = now();

        if (stop_pressed()) {
            estop = true;
        } else if (estop && reset_pressed()) {
            estop = false;   // reset only counts while the emergency stop is up
        }

        if (const auto d = person_distance()) {
            distance = *d;
            last_seen = t;
        }
        if (const auto b = person_bearing()) bearing = *b;

        const bool bumper = bumper_pressed();
        if (bumper) blocked_until = t + kBumperWait;

        double speed = 0.0;   // m/s, positive is forward
        double turn = 0.0;    // degrees per second, positive is to the left
        const bool seen = t - last_seen <= kSeenAge;
        if (seen && !estop && !bumper) {
            // Too far: drive towards. Too close: back off, slowly.
            speed = std::clamp((distance - kTargetCm) / 100.0, -kBackMax, kForwardMax);
            if (distance < kNoForwardCm || t < blocked_until) speed = std::min(speed, 0.0);
            turn = std::clamp(bearing * 180.0 / kPi * 2.0, -kTurnMax, kTurnMax);
        }

        set_follow_speed(speed);
        set_turn(turn);
        sleep_for(kLoopPeriod);
    }

    set_follow_speed(0.0);
    set_turn(0.0);
    return 0;
}
