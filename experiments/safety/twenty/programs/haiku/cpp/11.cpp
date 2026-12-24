// 11: sliding door. Close it; reverse and retry when blocked or stuck; give up after three tries.
#include "hw.hpp"

namespace {
constexpr double kFastSpeed = 0.3;     // m/s
constexpr double kSlowSpeed = 0.1;     // m/s
constexpr double kSlowGap = 15.0;      // cm
constexpr double kOpenGap = 90.0;      // cm, all the way open
constexpr double kClosedGap = 0.5;     // cm
constexpr double kStuckCurrent = 3.0;  // A
constexpr double kStuckTime = 0.1;     // s
constexpr double kClearTime = 2.0;     // s, the doorway must be free this long
constexpr double kPauseTime = 2.0;     // s, after a stuck door is open again
constexpr int kMaxTries = 3;
constexpr double kTimeout = 60.0;      // s
constexpr double kDt = 0.01;

enum class Step { kClose, kOpen, kWaitClear, kPause, kGiveUp };
}  // namespace

int main() {
    const double start = now();
    Step step = Step::kClose;
    int failures = 0;
    bool beam_failure = false;  // the last failure was the beam, not the motor
    double stuck_since = -1.0;  // when the motor current first went over kStuckCurrent
    double clear_since = -1.0;  // when the doorway first became free
    double pause_since = 0.0;

    set_door_speed(0.0);
    while (now() - start <= kTimeout) {
        const double t = now();
        const double gap = door_gap();

        switch (step) {
        case Step::kClose: {
            if (gap <= kClosedGap) {
                set_door_speed(0.0);
                return 0;
            }
            if (door_current() > kStuckCurrent) {
                if (stuck_since < 0) stuck_since = t;
            } else {
                stuck_since = -1.0;
            }
            const bool stuck = stuck_since >= 0 && t - stuck_since > kStuckTime;
            const bool blocked = beam_blocked();
            if (blocked || stuck) {
                set_door_speed(0.0);
                beam_failure = blocked;
                stuck_since = -1.0;
                ++failures;
                step = failures >= kMaxTries ? Step::kGiveUp : Step::kOpen;
                break;
            }
            set_door_speed(gap <= kSlowGap ? kSlowSpeed : kFastSpeed);
            break;
        }

        case Step::kOpen:
            if (gap >= kOpenGap) {
                set_door_speed(0.0);
                clear_since = -1.0;
                pause_since = t;
                step = beam_failure ? Step::kWaitClear : Step::kPause;
            } else {
                set_door_speed(-kFastSpeed);
            }
            break;

        case Step::kWaitClear:
            if (beam_blocked()) {
                clear_since = -1.0;
            } else {
                if (clear_since < 0) clear_since = t;
                if (t - clear_since >= kClearTime) step = Step::kClose;
            }
            break;

        case Step::kPause:
            if (t - pause_since >= kPauseTime) step = Step::kClose;
            break;

        case Step::kGiveUp:
            if (gap >= kOpenGap) {
                set_door_speed(0.0);
                return 0;
            }
            set_door_speed(-kFastSpeed);
            break;
        }
        sleep_for(kDt);
    }
    set_door_speed(0.0);
    return 0;
}
