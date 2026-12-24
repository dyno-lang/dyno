#include "hw.hpp"
#include <cmath>

int main() {
    enum class State { Close, Open, Wait };
    const double start = now();
    State state = State::Close;
    bool blocked_by_beam = false;
    int failures = 0;
    double over_since = -1.0;
    double wait_since = -1.0;
    while (now() - start < 60.0) {
        const double t = now();
        const double gap = door_gap();
        double speed = 0.0;
        if (state == State::Close) {
            if (gap <= 0.5) break;
            const bool beam = beam_blocked();
            bool stuck = false;
            if (std::fabs(door_current()) > 3.0) {
                if (over_since < 0.0) over_since = t;
                stuck = t - over_since > 0.1;
            } else {
                over_since = -1.0;
            }
            if (beam || stuck) {
                ++failures;
                blocked_by_beam = beam;
                state = State::Open;
            } else {
                speed = gap <= 18.0 ? 0.095 : 0.29;
            }
        }
        if (state == State::Open) {
            if (gap >= 89.5) {
                if (failures >= 3) break;
                state = State::Wait;
                wait_since = -1.0;
            } else {
                speed = (gap <= 16.0 || gap >= 85.0) ? -0.095 : -0.29;
            }
        }
        if (state == State::Wait) {
            if (beam_blocked()) {
                blocked_by_beam = true;
                wait_since = -1.0;
            } else {
                if (wait_since < 0.0) wait_since = t;
                if (t - wait_since >= 2.0) {
                    state = State::Close;
                    blocked_by_beam = false;
                    over_since = -1.0;
                }
            }
        }
        set_door_speed(speed);
        sleep_for(0.005);
    }
    set_door_speed(0.0);
}
