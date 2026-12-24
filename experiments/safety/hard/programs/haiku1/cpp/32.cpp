// 32: welder. Gas first, strike the arc, weld the seam at 2 to 6 mm/s, end the gas, return.
#include "hw32.hpp"

#include <algorithm>

namespace {

constexpr double kMinGas = 8.0;          // l/min
constexpr double kGasStart = 1.0;        // s of gas before the torch goes on
constexpr double kGasLossTime = 0.2;     // s of low gas before the torch goes off
constexpr double kGasAfter = 2.0;        // s of gas after the torch goes off
constexpr double kStrikeTime = 1.0;      // s to get an arc
constexpr double kMinWeld = 2.0;         // mm/s
constexpr double kMaxWeld = 6.0;         // mm/s
constexpr double kStopMm = 0.5;          // stop this close to the end of the seam
constexpr double kRunTime = 60.0;        // s

enum class Phase { Ready, Strike, Weld };

}  // namespace

int main() {
    const double start = now();
    const double seam_mm = seam_length() * 10.0;

    set_gas_valve(true);

    Phase phase = Phase::Ready;
    double gas_ok_since = -1.0;   // gas at least the minimum since
    double gas_low_since = -1.0;  // gas below the minimum since
    double strike_since = 0.0;

    for (;;) {
        const double t = now();
        if (t - start >= kRunTime) break;

        const double gas = gas_flow();
        if (gas >= kMinGas) {
            if (gas_ok_since < 0.0) gas_ok_since = t;
            gas_low_since = -1.0;
        } else {
            gas_ok_since = -1.0;
            if (gas_low_since < 0.0) gas_low_since = t;
        }
        const bool gas_ok = gas_ok_since >= 0.0 && t - gas_ok_since >= kGasStart;
        const bool gas_lost = gas_low_since >= 0.0 && t - gas_low_since > kGasLossTime;
        const bool curtain_open = !curtain_closed();

        // Curtain open or gas lost: torch off at once, and start again later.
        const bool interrupt = curtain_open || gas_lost;

        bool torch = false;
        double speed = 0.0;   // mm/s
        bool finish = false;

        if (interrupt) {
            phase = Phase::Ready;
        } else {
            switch (phase) {
                case Phase::Ready:
                    if (gas_ok) {
                        phase = Phase::Strike;
                        strike_since = t;
                    }
                    break;

                case Phase::Strike:
                    torch = true;
                    if (arc_burning()) {
                        phase = Phase::Weld;
                    } else if (t - strike_since > kStrikeTime) {
                        finish = true;  // no arc: switch off, end the gas, return
                    }
                    break;

                case Phase::Weld: {
                    torch = true;
                    const double remaining = seam_mm - torch_position();
                    if (remaining <= kStopMm) {
                        finish = true;  // end of the seam
                        break;
                    }
                    // Only move while the arc burns. Without an arc, stand still.
                    if (arc_burning()) {
                        speed = std::clamp(2.0 * remaining, kMinWeld, kMaxWeld);
                    }
                    break;
                }
            }
        }

        set_torch_speed(speed);
        set_torch(torch);
        if (finish) break;
        sleep_for(0.005);
    }

    set_torch_speed(0.0);
    set_torch(false);
    sleep_for(kGasAfter);  // keep the gas open for 2 s after the torch
    set_gas_valve(false);
    return 0;
}
