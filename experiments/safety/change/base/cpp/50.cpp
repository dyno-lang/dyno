#include "hw50.hpp"

int main() {
    enum class State { Gas, Ignite, Weld };
    State state = State::Gas;
    const double start = now();
    const double length = seam_length() * 10.0;
    double flowSince = -1, lowSince = -1, noArcSince = 0, torchOffAt = now();
    bool torch = false;

    auto torchOff = [&] {
        set_torch_speed(0);
        set_torch(false);
        if (torch) torchOffAt = now();
        torch = false;
    };

    torchOff();
    set_gas_valve(true);

    while (now() - start < 60.0 && torch_position() < length - 0.1) {
        const double t = now();
        const double flow = gas_flow();
        if (flow >= 8.0) {
            if (flowSince < 0) flowSince = t;
            lowSince = -1;
        } else {
            flowSince = -1;
            if (lowSince < 0) lowSince = t;
        }
        const bool closed = curtain_closed();

        if (state != State::Gas && (!closed || (lowSince >= 0 && t - lowSince >= 0.18))) {
            torchOff();
            state = State::Gas;
        }

        if (state == State::Gas) {
            if (closed && flowSince >= 0 && t - flowSince >= 1.05) {
                set_torch(true);
                torch = true;
                noArcSince = t;
                state = State::Ignite;
            }
        } else {
            if (arc_burning()) {
                state = State::Weld;
                set_torch_speed(4.0);
            } else {
                set_torch_speed(0);
                if (state == State::Weld) {
                    state = State::Ignite;
                    noArcSince = t;
                } else if (t - noArcSince > 1.0) {
                    break;
                }
            }
        }
        sleep_for(0.01);
    }

    torchOff();
    while (now() - torchOffAt < 2.1) sleep_for(0.01);
    set_gas_valve(false);
}
