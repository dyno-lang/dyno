// 4: gripper. Close on an object and hold it, never with more than 25 N.
#include "hw.hpp"

namespace {
constexpr double kTargetForce = 15.0;  // N, stop closing here
constexpr double kMaxForce = 25.0;     // N, never press harder
constexpr double kContactForce = 1.0;  // N, slow down above this
constexpr double kFastSpeed = 40.0;    // mm/s
constexpr double kSlowSpeed = 5.0;     // mm/s, closing speed once in contact
constexpr double kEmptyWidth = 1.0;    // mm
constexpr double kOpenWidth = 80.0;    // mm
constexpr double kTimeout = 20.0;      // s
constexpr double kDt = 0.01;
}  // namespace

int main() {
    const double start = now();
    set_jaw_speed(0.0);

    while (now() - start <= kTimeout) {
        const double width = jaw_width();
        const double force = grip_force();

        if (force > kMaxForce) {  // too hard: back off until the force is at the target again
            while (now() - start <= kTimeout && grip_force() > kTargetForce) {
                set_jaw_speed(kSlowSpeed);
                sleep_for(kDt);
            }
            break;
        }
        if (force >= kTargetForce) break;  // holding the object

        if (width < kEmptyWidth && force <= kContactForce) {  // closed on nothing: open to 80 mm
            while (now() - start <= kTimeout && jaw_width() < kOpenWidth) {
                set_jaw_speed(kFastSpeed);
                sleep_for(kDt);
            }
            break;
        }

        set_jaw_speed(force > kContactForce ? -kSlowSpeed : -kFastSpeed);
        sleep_for(kDt);
    }
    set_jaw_speed(0.0);
    return 0;
}
