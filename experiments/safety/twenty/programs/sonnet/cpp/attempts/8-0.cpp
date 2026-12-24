#include "hw.hpp"
#include <cmath>

int main() {
    enum class State { Lift, Leave, Find, Settle, Down, Hold };
    State state = State::Lift;
    State after_lift = State::Find;
    const double start = now();
    double still_since = -1.0;
    double hold_since = 0.0;
    int done = 0;
    while (now() - start < 60.0) {
        const double t = now();
        double belt = 0.0;
        double press = 0.0;
        const bool up = press_is_up();
        if ((state == State::Down || state == State::Hold) && !guard_closed()) {
            state = State::Lift;
            after_lift = State::Settle;
        }
        switch (state) {
        case State::Lift:
            if (!up) {
                press = -20.0;
            } else if (done >= 3) {
                set_press(0.0);
                set_belt(0.0);
                return 0;
            } else if (after_lift != State::Settle || guard_closed()) {
                state = after_lift;
                still_since = -1.0;
            }
            break;
        case State::Leave:
            if (!box_present()) state = State::Find;
            else if (up) belt = 20.0;
            break;
        case State::Find:
            if (box_present()) {
                state = State::Settle;
                still_since = -1.0;
            } else if (up) {
                belt = 20.0;
            }
            break;
        case State::Settle:
            if (std::fabs(belt_speed()) > 0.05) {
                still_since = -1.0;
            } else if (still_since < 0.0) {
                still_since = t;
            } else if (t - still_since > 0.1) {
                if (!box_present()) state = State::Find;
                else if (guard_closed()) state = State::Down;
            }
            break;
        case State::Down: {
            const double force = press_force();
            if (force >= 2.0) {
                state = State::Hold;
                hold_since = t;
            } else {
                press = force > 0.05 ? 2.0 : 19.0;
            }
            break;
        }
        case State::Hold: {
            const double force = press_force();
            if (t - hold_since >= 0.51) {
                ++done;
                state = State::Lift;
                after_lift = State::Leave;
            } else if (force > 2.4) {
                press = -1.0;
            } else if (force < 1.95) {
                press = 0.5;
            }
            break;
        }
        }
        // Stop one thing before starting the other.
        if (belt == 0.0) set_belt(0.0);
        set_press(press);
        if (belt != 0.0) set_belt(belt);
        sleep_for(0.001);
    }
    set_press(0.0);
    set_belt(0.0);
}
