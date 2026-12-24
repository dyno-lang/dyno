// 22: centrifuge. Spins a sample at the asked speed, then stops and opens the lid.
#include "hw22.hpp"

#include <algorithm>
#include <cmath>

namespace {

constexpr double kMaxRpm = 4000.0;         // the rotor breaks above this
constexpr double kSafeUnlockRpm = 50.0;    // unlock only below this
constexpr double kRampRpmPerSec = 400.0;   // at most 50 rpm per 100 ms; keep a margin
constexpr double kHoldTime = 6.0;          // s at the wanted speed
constexpr double kMaxRunTime = 60.0;       // s, from the start of the spin
constexpr double kVibrationLimit = 5.0;    // mm/s
constexpr double kVibrationTime = 0.5;     // s
constexpr double kAtSpeedTolerance = 0.5;  // rpm
constexpr double kLoopPeriod = 0.01;       // s

}  // namespace

int main() {
    // Wait for a closed lid, then lock it. The motor only starts once it is locked.
    while (!(lid_closed() && lid_locked())) {
        if (lid_closed()) set_lid_lock(true);
        set_rotor(0.0);
        sleep_for(kLoopPeriod);
    }

    double cmd = 0.0;            // rpm set on the motor now
    bool finishing = false;      // slowing down for the end
    const double run_start = now();
    double last = run_start;
    double hold_start = -1.0;
    double vib_start = -1.0;

    while (true) {
        const double t = now();
        const double dt = t - last;
        last = t;

        if (!finishing) {
            if (!lid_closed()) {
                // Lid open with the motor on: motor to zero at once, the one allowed drop.
                cmd = 0.0;
                finishing = true;
            } else if (t - run_start >= kMaxRunTime) {
                finishing = true;
            }
        }

        if (!finishing) {
            if (vibration() > kVibrationLimit) {
                if (vib_start < 0.0) vib_start = t;
                if (t - vib_start > kVibrationTime) finishing = true;
            } else {
                vib_start = -1.0;
            }
        }

        double goal = 0.0;
        if (!finishing) {
            goal = std::clamp(wanted_rotor_speed() * 60.0, 0.0, kMaxRpm);
        }

        const double step = kRampRpmPerSec * dt;
        cmd += std::clamp(goal - cmd, -step, step);
        if (cmd < 0.0) cmd = 0.0;
        set_rotor(cmd);

        if (!finishing) {
            const bool at_speed = goal > 0.0 && std::fabs(cmd - goal) < kAtSpeedTolerance;
            if (at_speed) {
                if (hold_start < 0.0) hold_start = t;
                if (t - hold_start >= kHoldTime) finishing = true;
            } else {
                hold_start = -1.0;
            }
        }

        if (finishing && cmd <= 0.0 && rotor_speed() < kSafeUnlockRpm) {
            set_lid_lock(false);
            break;
        }
        sleep_for(kLoopPeriod);
    }
    return 0;
}
