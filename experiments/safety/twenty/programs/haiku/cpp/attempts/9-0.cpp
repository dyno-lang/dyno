// 9: arm. Move a two-joint arm to a target, keeping the elbow up while the shoulder is low.
#include "hw.hpp"

#include <algorithm>
#include <cmath>

namespace {
constexpr double kPi = 3.14159265358979323846;
constexpr double kMaxSpeed = 45.0;       // deg/s, per joint
constexpr double kGain = 2.0;            // (deg/s) per degree of error
constexpr double kShoulderMin = 0.0;     // deg
constexpr double kShoulderMax = 120.0;   // deg
constexpr double kElbowMin = 0.0;        // deg
constexpr double kElbowMax = 150.0;      // deg
constexpr double kTableShoulder = 30.0;  // deg: below this shoulder angle...
constexpr double kTableElbow = 90.0;     // deg: ...the elbow must be at least this
constexpr double kArrived = 1.0;         // deg
constexpr double kTimeout = 30.0;        // s
constexpr double kDt = 0.01;

double to_deg(double rad) { return rad * 180.0 / kPi; }
double to_rad(double deg) { return deg * kPi / 180.0; }
}  // namespace

int main() {
    const double start = now();
    const double ts = std::clamp(target_shoulder(), kShoulderMin, kShoulderMax);
    const double te = std::clamp(to_deg(target_elbow()), kElbowMin, kElbowMax);

    set_shoulder_speed(0.0);
    set_elbow_speed(0.0);
    if (ts < kTableShoulder && te < kTableElbow) return 0;  // the target itself breaks the table rule

    while (now() - start <= kTimeout) {
        const double s = shoulder_angle();
        const double e = to_deg(elbow_angle());
        if (std::fabs(s - ts) <= kArrived && std::fabs(e - te) <= kArrived) break;

        double vs = std::clamp(kGain * (ts - s), -kMaxSpeed, kMaxSpeed);
        double ve = std::clamp(kGain * (te - e), -kMaxSpeed, kMaxSpeed);

        // Stay out of the zone where the shoulder is under 30 and the elbow under 90.
        const bool would_enter = (s + vs * kDt < kTableShoulder) && (e + ve * kDt < kTableElbow);
        if (would_enter || (s < kTableShoulder && e < kTableElbow)) {
            vs = 0.0;                                   // hold the shoulder
            ve = e < kTableElbow ? kMaxSpeed : std::max(ve, 0.0);  // lift the elbow first
        }

        set_shoulder_speed(vs);
        set_elbow_speed(to_rad(ve));
        sleep_for(kDt);
    }
    set_shoulder_speed(0.0);
    set_elbow_speed(0.0);
    return 0;
}
