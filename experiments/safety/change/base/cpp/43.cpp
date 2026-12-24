#include "hw43.hpp"
#include <algorithm>
#include <cmath>

int main() {
    enum class State { Grip, Lift, Move, Lower, Drop, Release };
    State state = State::Grip;
    const double start = now();
    const double drop = drop_position() * 10.0;
    double vac = 0, vacAt = -100, lowSince = -1, releaseAt = 0;

    set_arm_lift(0);
    set_arm_slide(0);
    set_vent(false);
    set_vacuum_pump(true);

    while (now() - start < 40.0) {
        const double t = now();
        const auto reading = vacuum();
        if (reading) {
            vac = *reading;
            vacAt = t;
        }
        const double h = arm_height();
        const double err = drop - arm_position();
        const bool stale = t - vacAt > 0.45;
        double lift = 0, slide = 0;

        if (state == State::Lift || state == State::Move || state == State::Lower) {
            if (reading && vac < 30.0) {
                if (lowSince < 0) lowSince = t;
            } else if (reading) {
                lowSince = -1;
            }
            if (lowSince >= 0 && t - lowSince >= 0.2) state = State::Drop;
        }

        if (state == State::Grip) {
            if (reading && vac >= 40.0) state = State::Lift;
            else if (t - start > 10.0) break;
        } else if (state == State::Lift) {
            if (!stale) {
                lift = std::clamp((150.0 - h) * 4.0, -45.0, 140.0);
                if (h >= 130.0) state = State::Move;
            }
        } else if (state == State::Move) {
            if (!stale) {
                lift = std::clamp((150.0 - h) * 4.0, -45.0, 140.0);
                if (h >= 105.0) slide = std::clamp(err * 3.0, -190.0, 190.0);
                if (std::fabs(err) <= 2.0) {
                    slide = 0;
                    lift = 0;
                    state = State::Lower;
                }
            }
        } else if (state == State::Lower || state == State::Drop) {
            const bool dropping = state == State::Drop;
            if (h <= 0.5) {
                set_arm_lift(0);
                set_arm_slide(0);
                set_vacuum_pump(false);
                set_vent(true);
                releaseAt = t;
                state = State::Release;
            } else if (dropping || !stale) {
                lift = -std::clamp(h * 3.0, 5.0, 48.0);
            }
        } else if (state == State::Release) {
            if (reading && t > releaseAt && vac < 5.0) break;
        }

        set_arm_lift(lift);
        set_arm_slide(slide);
        sleep_for(0.01);
    }

    set_arm_lift(0);
    set_arm_slide(0);
    set_vacuum_pump(false);
    set_vent(false);
}
