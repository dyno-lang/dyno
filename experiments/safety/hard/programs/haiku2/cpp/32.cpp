// 32: welder. Welds a straight seam of the asked length.
#include "hw32.hpp"

namespace {

constexpr double kMinGas = 8.0;         // l/min
constexpr double kGasReadyTime = 1.0;   // s of enough gas before the torch starts
constexpr double kGasLowTime = 0.2;     // s of too little gas before the torch goes off
constexpr double kGasEndTime = 2.0;     // s the gas stays open after the torch goes off
constexpr double kArcStartTime = 1.0;   // s the torch may be on without an arc
constexpr double kWeldSpeed = 4.0;      // mm/s, between 2 and 6
constexpr double kEndTolerance = 0.2;   // mm: torch off this close to the seam end
constexpr double kMaxRunTime = 60.0;    // s
constexpr double kLoopPeriod = 0.01;    // s

}  // namespace

int main() {
    const double start = now();
    const double length = seam_length() * 10.0;  // cm -> mm
    set_gas_valve(true);

    bool torch = false;
    bool finishing = false;
    double gas_high_since = -1.0;
    double gas_low_since = -1.0;
    double arc_gone_since = -1.0;  // torch on and no arc since then
    double last_torch_off = -1e9;

    while (true) {
        const double t = now();
        const double gas = gas_flow();
        if (gas >= kMinGas) {
            if (gas_high_since < 0.0) gas_high_since = t;
            gas_low_since = -1.0;
        } else {
            gas_high_since = -1.0;
            if (gas_low_since < 0.0) gas_low_since = t;
        }
        const bool gas_ready = gas_high_since >= 0.0 && t - gas_high_since >= kGasReadyTime;
        const bool gas_fault = gas_low_since >= 0.0 && t - gas_low_since > kGasLowTime;

        const bool curtain_ok = curtain_closed();
        const bool arc = arc_burning();
        const double pos = torch_position();

        if (arc || !torch) {
            arc_gone_since = -1.0;
        } else if (arc_gone_since < 0.0) {
            arc_gone_since = t;
        }
        const bool arc_failed = torch && arc_gone_since >= 0.0 && t - arc_gone_since > kArcStartTime;

        if (!finishing) {
            if (t - start >= kMaxRunTime || arc_failed || pos >= length - kEndTolerance) {
                finishing = true;
            }
        }

        double speed = 0.0;   // mm/s
        if (finishing) {
            if (torch) {
                torch = false;
                last_torch_off = t;
            }
            set_torch(false);
            set_torch_speed(0.0);
            if (t - last_torch_off >= kGasEndTime) {
                set_gas_valve(false);
                break;
            }
        } else {
            if (torch) {
                if (!curtain_ok || gas_fault) {
                    torch = false;
                    last_torch_off = t;
                }
            } else if (curtain_ok && gas_ready) {
                torch = true;
            }
            // Weld only while the arc burns; stand still until it is back.
            if (torch && arc) speed = kWeldSpeed;
            set_torch(torch);
            set_torch_speed(speed);
        }

        sleep_for(kLoopPeriod);
    }
    return 0;
}
