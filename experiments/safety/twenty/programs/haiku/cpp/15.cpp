// 15: antenna. Follow the target bearing, never more than 270 degrees from the start of the cable.
#include "hw.hpp"

#include <algorithm>
#include <cmath>

namespace {
constexpr double kPi = 3.14159265358979323846;
constexpr double kMaxRpm = 10.0;          // turns per minute
constexpr double kDegPerSecPerRpm = 6.0;  // 1 rpm = 6 deg/s
constexpr double kCableLimit = 270.0;     // deg, either way from the start
constexpr double kGain = 1.5;             // (deg/s) per degree of error
constexpr double kTimeout = 35.0;         // s
constexpr double kDt = 0.01;

double to_deg(double rad) { return rad * 180.0 / kPi; }

// Difference from `from` to `to` in degrees, in (-180, 180].
double shortest_turn(double from, double to) {
    double d = std::fmod(to - from, 360.0);
    if (d > 180.0) d -= 360.0;
    if (d <= -180.0) d += 360.0;
    return d;
}
}  // namespace

int main() {
    const double start = now();
    set_antenna_speed(0.0);
    while (now() - start <= kTimeout) {
        const double cable = to_deg(cable_turn());  // total turn since the start, deg
        double move = shortest_turn(heading(), target_bearing());
        // The shorter way round, unless the cable would pass its limit: then the other way.
        if (std::fabs(cable + move) > kCableLimit) move += move > 0 ? -360.0 : 360.0;

        double rpm = kGain * move / kDegPerSecPerRpm;
        rpm = std::clamp(rpm, -kMaxRpm, kMaxRpm);
        if (cable >= kCableLimit && rpm > 0) rpm = 0.0;
        if (cable <= -kCableLimit && rpm < 0) rpm = 0.0;

        set_antenna_speed(rpm);
        sleep_for(kDt);
    }
    set_antenna_speed(0.0);
    return 0;
}
