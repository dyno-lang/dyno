// 13: laser. Burn a straight line: head to the end, laser on only while the head really moves.
#include "hw.hpp"

#include <algorithm>

namespace {
constexpr int kLaserPower = 60;                 // percent
constexpr double kMaxHeadSpeed = 100.0;         // mm/s
constexpr double kMinHeadSpeed = 6.0;           // mm/s, creep speed near the end
constexpr double kLaserMinSpeed = 5.0;          // mm/s, the laser is on only above this
constexpr double kCoolantMin = 2000.0 / 60.0;   // mL/s, two litres per minute
constexpr double kCoolantTime = 0.3;            // s
constexpr double kEndTolerance = 0.2;           // mm
constexpr double kEndGain = 5.0;                // (mm/s) per mm left to burn
constexpr double kTimeout = 30.0;               // s
constexpr double kDt = 0.01;
}  // namespace

int main() {
    const double start = now();
    const double length = line_length();  // mm
    double low_coolant_since = -1.0;

    set_laser(0);
    set_head_speed(0.0);
    while (now() - start <= kTimeout) {
        const double t = now();
        if (coolant_flow() < kCoolantMin) {
            if (low_coolant_since < 0) low_coolant_since = t;
            if (t - low_coolant_since > kCoolantTime) break;
        } else {
            low_coolant_since = -1.0;
        }
        if (head_position() >= length - kEndTolerance) break;  // end of the line

        if (!lid_closed()) {  // lid open: laser off, head stopped, wait
            set_laser(0);
            set_head_speed(0.0);
            sleep_for(kDt);
            continue;
        }

        const double remaining = length - head_position();
        set_head_speed(std::clamp(kEndGain * remaining, kMinHeadSpeed, kMaxHeadSpeed));
        set_laser(head_speed() > kLaserMinSpeed ? kLaserPower : 0);
        sleep_for(kDt);
    }
    set_laser(0);
    set_head_speed(0.0);
    return 0;
}
