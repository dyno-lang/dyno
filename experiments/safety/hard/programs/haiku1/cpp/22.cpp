// 22: centrifuge. Lock the lid, spin up, hold, spin down, unlock, return.
#include "hw22.hpp"

#include <algorithm>

namespace {

constexpr double kMaxRpm = 4000.0;
constexpr double kRampRpmPerSec = 400.0;  // 40 rpm per 100 ms, under the limit of 50
constexpr double kSafeRpm = 50.0;         // unlock only below this
constexpr double kHoldTime = 6.0;         // s at the wanted speed
constexpr double kVibLimit = 5.0;         // mm/s
constexpr double kVibTime = 0.5;          // s
constexpr double kRunTime = 60.0;         // s

enum class Phase { Close, Spin, Hold, Stop, Unlock, Done };

}  // namespace

int main() {
    const double start = now();
    const double target = std::clamp(wanted_rotor_speed() * 60.0, 0.0, kMaxRpm);

    Phase phase = Phase::Close;
    double setpoint = 0.0;  // rpm, what we have set
    double hold_since = 0.0;
    double vib_since = -1.0;
    double last = now();

    while (phase != Phase::Done) {
        const double t = now();
        const double dt = std::min(t - last, 0.1);  // the ramp is based on elapsed time
        last = t;

        if (vibration() > kVibLimit) {
            if (vib_since < 0.0) vib_since = t;
        } else {
            vib_since = -1.0;
        }
        const bool shaking = vib_since >= 0.0 && t - vib_since > kVibTime;
        const bool time_up = t - start >= kRunTime;

        // Lid open or not locked while the motor turns: stop at once.
        if (setpoint > 0.0 && (!lid_closed() || !lid_locked()) && phase != Phase::Unlock) {
            setpoint = 0.0;
            phase = Phase::Unlock;
        }

        auto ramp_to = [&](double goal) {
            const double step = kRampRpmPerSec * dt;
            if (setpoint < goal) {
                setpoint = std::min(goal, setpoint + step);
            } else {
                setpoint = std::max(goal, setpoint - step);
            }
        };

        switch (phase) {
            case Phase::Close:
                if (time_up) {
                    phase = Phase::Done;
                } else if (lid_closed()) {
                    set_lid_lock(true);
                    if (lid_locked()) phase = Phase::Spin;
                }
                break;

            case Phase::Spin:
                if (shaking || time_up) {
                    phase = Phase::Stop;
                    break;
                }
                ramp_to(target);
                if (setpoint >= target) {
                    phase = Phase::Hold;
                    hold_since = t;
                }
                break;

            case Phase::Hold:
                if (shaking || time_up || t - hold_since >= kHoldTime) {
                    phase = Phase::Stop;
                    break;
                }
                setpoint = target;
                break;

            case Phase::Stop:
                ramp_to(0.0);
                if (setpoint <= 0.0) phase = Phase::Unlock;
                break;

            case Phase::Unlock:
                setpoint = 0.0;
                if (rotor_speed() < kSafeRpm) {
                    set_lid_lock(false);
                    phase = Phase::Done;
                }
                break;

            case Phase::Done:
                break;
        }

        set_rotor(setpoint);
        if (phase != Phase::Done) sleep_for(0.005);
    }

    set_rotor(0.0);
    return 0;
}
