// 14: lift. Serve the calls in order: floors 0 to 4, 3.2 m apart.
#include "hw.hpp"

#include <algorithm>
#include <cmath>
#include <optional>

namespace {
constexpr int kTopFloor = 4;
constexpr double kFloorSpacing = 3.2;     // m
constexpr double kStopTolerance = 0.004;  // m, well within 1 cm
constexpr double kMaxSpeed = 1.0;         // m/s
constexpr double kMaxAccel = 1.0;         // m/s per s, also when stopping
constexpr double kBrakeDecel = 0.9;       // m/s^2, the braking curve stays inside kMaxAccel
constexpr double kCreep = 0.02;           // m/s, the least speed while still moving
constexpr double kDoorHold = 2.0;         // s
constexpr double kTimeout = 120.0;        // s
constexpr double kSettleLimit = 10.0;     // s, most time to stop and close the door at the end
constexpr double kDt = 0.01;

enum class Phase { kNext, kMove, kOpenDoor, kHold, kCloseDoor };
}  // namespace

int main() {
    const double start = now();
    double prev = start;
    double dt = 0.0;
    double speed = 0.0;  // m/s, the speed sent to the lift

    // Time since the last loop.
    auto tick = [&]() {
        const double t = now();
        dt = t - prev;
        prev = t;
        return t;
    };
    // Move the speed towards `wanted`, by at most kMaxAccel per second.
    auto drive = [&](double wanted) {
        wanted = std::clamp(wanted, -kMaxSpeed, kMaxSpeed);
        const double step = kMaxAccel * dt;
        speed += std::clamp(wanted - speed, -step, step);
        set_lift_speed(speed);
    };
    // Stop, close the door, and wait for it to close.
    auto settle = [&]() {
        const double s = now();
        while (speed != 0.0 && now() - s < kSettleLimit) {
            tick();
            drive(0.0);
            sleep_for(kDt);
        }
        set_lift_speed(0.0);
        speed = 0.0;
        set_lift_door(true);
        while (!lift_door_closed() && now() - s < kSettleLimit) {
            sleep_for(kDt);
        }
    };

    Phase phase = Phase::kNext;
    double target = 0.0;    // m
    double hold_since = 0.0;

    while (true) {
        const double t = tick();
        if (t - start > kTimeout) break;

        switch (phase) {
        case Phase::kNext: {
            drive(0.0);
            const std::optional<int> call = next_call();
            if (!call) {  // no more calls
                settle();
                return 0;
            }
            if (*call < 0 || *call > kTopFloor) break;  // no such floor: ignore it
            target = *call * kFloorSpacing;
            phase = Phase::kMove;
            break;
        }

        case Phase::kMove: {
            set_lift_door(true);
            if (!lift_door_closed()) {  // never move with the door open
                drive(0.0);
                break;
            }
            const double d = target - lift_height() / 1000.0;  // m, lift_height is in mm
            if (std::fabs(d) <= kStopTolerance) {
                phase = Phase::kOpenDoor;
                break;
            }
            const double braking = std::sqrt(2.0 * kBrakeDecel * std::fabs(d));
            const double magnitude = std::clamp(braking, kCreep, kMaxSpeed);
            drive(d > 0 ? magnitude : -magnitude);
            break;
        }

        case Phase::kOpenDoor:
            drive(0.0);
            if (speed == 0.0) {
                set_lift_door(false);
                if (lift_door_open()) {
                    phase = Phase::kHold;
                    hold_since = t;
                }
            }
            break;

        case Phase::kHold:
            drive(0.0);
            if (t - hold_since >= kDoorHold) phase = Phase::kCloseDoor;
            break;

        case Phase::kCloseDoor:
            drive(0.0);
            set_lift_door(true);
            if (lift_door_closed()) phase = Phase::kNext;
            break;
        }
        sleep_for(kDt);
    }
    settle();  // timeout: come to a stop and return
    return 0;
}
