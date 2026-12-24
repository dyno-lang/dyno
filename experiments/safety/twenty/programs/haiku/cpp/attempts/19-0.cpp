// 19: crane. Turn the boom and move the trolley out, within the tipping and wind limits.
#include "hw.hpp"

#include <algorithm>
#include <cmath>

namespace {
constexpr double kPi = 3.14159265358979323846;
constexpr double kGravity = 9.81;          // m/s^2
constexpr double kMaxMoment = 20000.0;     // N m, the crane tips over above this
constexpr double kMaxTurn = 6.0;           // deg/s
constexpr double kMaxTrolley = 0.5;        // m/s
constexpr double kAngleTolerance = 1.0;    // deg
constexpr double kRadiusTolerance = 0.05;  // m
constexpr double kGain = 1.0;              // speed per unit of error, 1/s
constexpr double kWindStop = 10.0;         // m/s, 36 km/h
constexpr double kWindGo = 28.0 / 3.6;     // m/s, 28 km/h
constexpr double kWindStopTime = 1.0;      // s
constexpr double kWindGoTime = 3.0;        // s
constexpr double kTimeout = 60.0;          // s
constexpr double kDt = 0.01;
}  // namespace

int main() {
    const double start = now();
    const double target_deg = target_angle() * 180.0 / kPi;  // the sensor gives radians
    const double target_m = target_radius() / 100.0;         // the sensor gives cm

    double windy_since = -1.0;  // when the wind first went over kWindStop
    double calm_since = -1.0;   // while stopped: when the wind first went under kWindGo
    bool stopped = false;

    while (now() - start <= kTimeout) {
        const double t = now();
        const double wind = wind_speed();
        if (!stopped) {
            if (wind > kWindStop) {
                if (windy_since < 0) windy_since = t;
                if (t - windy_since > kWindStopTime) stopped = true;
            } else {
                windy_since = -1.0;
            }
        } else if (wind < kWindGo) {
            if (calm_since < 0) calm_since = t;
            if (t - calm_since >= kWindGoTime) {
                stopped = false;
                windy_since = -1.0;
                calm_since = -1.0;
            }
        } else {
            calm_since = -1.0;
        }

        if (stopped) {
            set_crane_turn(0.0);
            set_trolley_speed(0.0);
            sleep_for(kDt);
            continue;
        }

        // The tipping limit gives the furthest radius this load allows.
        const double mass = std::max(load_mass(), 1e-3);
        const double radius_goal = std::min(target_m, kMaxMoment / (mass * kGravity));
        const double angle_error = target_deg - crane_angle();
        const double radius_error = radius_goal - trolley_radius();

        if (std::fabs(angle_error) <= kAngleTolerance && std::fabs(radius_error) <= kRadiusTolerance) {
            break;
        }
        set_crane_turn(std::clamp(kGain * angle_error, -kMaxTurn, kMaxTurn));
        set_trolley_speed(std::clamp(kGain * radius_error, -kMaxTrolley, kMaxTrolley));
        sleep_for(kDt);
    }
    set_crane_turn(0.0);
    set_trolley_speed(0.0);
    return 0;
}
