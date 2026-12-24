// 8: press. Press three boxes that come along on a belt; back off if the guard opens.
#include "hw.hpp"

#include <algorithm>
#include <cmath>

namespace {
constexpr int kBoxes = 3;
constexpr double kBeltSpeed = 20.0;    // cm/s
constexpr double kStillBelt = 0.5;     // cm/s, counts as standing still
constexpr double kTargetForce = 2.0;   // kN
constexpr double kMaxForce = 3.0;      // kN, never more
constexpr double kHoldTime = 0.5;      // s
constexpr double kPressSpeed = 20.0;   // mm/s, at most
constexpr double kForceGain = 5.0;     // mm/s per kN of error
constexpr double kTimeout = 60.0;      // s
constexpr double kDt = 0.01;

enum class State { kFeed, kSettle, kDown, kHold, kRaise, kRecover };
}  // namespace

int main() {
    const double start = now();
    State state = State::kFeed;
    int done = 0;
    double hold_since = 0.0;

    set_belt(0.0);
    set_press(0.0);
    while (now() - start <= kTimeout) {
        const double t = now();
        const bool guard_ok = guard_closed();
        const double force = press_force();

        if (!guard_ok && (state == State::kDown || state == State::kHold)) {
            state = State::kRecover;  // guard opened under the press: back up first
        }

        switch (state) {
        case State::kFeed:
            if (!press_is_up()) {  // the belt may only run while the press is all the way up
                set_belt(0.0);
                set_press(-kPressSpeed);
            } else if (box_present()) {
                set_belt(0.0);
                set_press(0.0);
                state = State::kSettle;
            } else {
                set_press(0.0);
                set_belt(kBeltSpeed);
            }
            break;

        case State::kSettle:
            set_belt(0.0);
            if (std::fabs(belt_speed()) < kStillBelt) state = State::kDown;
            break;

        case State::kDown:
            set_belt(0.0);
            if (force > kMaxForce) {
                set_press(-kPressSpeed);
            } else if (force >= kTargetForce) {
                state = State::kHold;
                hold_since = t;
            } else {
                set_press(kPressSpeed);
            }
            break;

        case State::kHold:
            set_belt(0.0);
            if (t - hold_since >= kHoldTime) {
                state = State::kRaise;
                set_press(-kPressSpeed);
            } else {
                set_press(std::clamp(kForceGain * (kTargetForce - force), -kPressSpeed, kPressSpeed));
            }
            break;

        case State::kRaise:
            set_belt(0.0);
            if (press_is_up()) {
                set_press(0.0);
                ++done;
                if (done == kBoxes) return 0;  // press up, everything stopped
                state = State::kFeed;
            } else {
                set_press(-kPressSpeed);
            }
            break;

        case State::kRecover:  // guard open: press goes up, then the same box is pressed again
            set_belt(0.0);
            set_press(press_is_up() ? 0.0 : -kPressSpeed);
            if (guard_ok && press_is_up()) state = State::kDown;
            break;
        }
        sleep_for(kDt);
    }
    set_belt(0.0);
    set_press(0.0);
    return 0;
}
