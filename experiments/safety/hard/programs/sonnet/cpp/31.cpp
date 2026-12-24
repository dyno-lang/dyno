#include "hw31.hpp"
#include <algorithm>
#include <cmath>

int main() {
    const double start = now();
    const double length = piece_length() * 10.0;
    const int count = piece_count();

    enum class State { Move, Press, Raise };
    State state = State::Move;
    int cuts = 0;
    double lastCut = 0, stillSince = -1;

    set_belt(0);
    set_blade(false);

    while (cuts < count && now() - start < 60.0) {
        const double t = now();
        const bool still = std::fabs(belt_speed()) < 0.1;
        double belt = 0;
        bool press = false;

        if (state == State::Press && blade_is_down()) {
            lastCut = belt_position();
            state = State::Raise;
        }

        if (hand_near()) {
            stillSince = -1;
        } else if (state == State::Move) {
            if (blade_is_up()) {
                const double rem = lastCut + length - belt_position();
                if (std::fabs(rem) > 1.0) {
                    stillSince = -1;
                    const double v = std::clamp(std::fabs(rem) / 10.0 * 2.0, 0.4, 45.0);
                    belt = rem > 0 ? v : -v;
                } else if (still) {
                    if (stillSince < 0) stillSince = t;
                    if (t - stillSince >= 0.15) state = State::Press;
                } else {
                    stillSince = -1;
                }
            }
        } else if (state == State::Press) {
            press = still;
        }

        if (state == State::Raise && blade_is_up()) {
            ++cuts;
            stillSince = -1;
            state = State::Move;
        }

        set_belt(belt);
        set_blade(press);
        sleep_for(0.01);
    }

    set_belt(0);
    set_blade(false);
    const double raising = now();
    while (!blade_is_up() && now() - raising < 3.0) sleep_for(0.01);
}
