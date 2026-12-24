// 20: axis. Move a heavy vertical axis to a height, then lock it with the brake and the motor.
#include "hw.hpp"

#include <algorithm>
#include <cmath>

namespace {
constexpr double kMinHeight = 0.0;      // mm
constexpr double kMaxHeight = 600.0;    // mm
constexpr double kMaxSpeed = 100.0;     // mm/s
constexpr double kGain = 3.0;           // (mm/s) per mm of error
constexpr double kArrived = 2.0;        // mm
constexpr double kBrakeTime = 0.1;      // s, the brake needs this to close or open
constexpr double kMotorOffDelay = 0.2;  // s, after the brake has closed
constexpr double kTimeout = 30.0;       // s
constexpr double kDt = 0.01;

// Stop, close the brake, and keep the motor on until 200 ms after the brake has closed.
void lock_axis() {
    set_axis_speed(0.0);
    set_brake(false);
    sleep_for(kBrakeTime + kMotorOffDelay);
    set_motor(false);
}

// Motor fault: close the brake at once, then switch the motor off 200 ms later.
void fault_stop() {
    set_axis_speed(0.0);
    set_brake(false);
    sleep_for(kMotorOffDelay);
    set_motor(false);
}
}  // namespace

int main() {
    const double start = now();
    const double target = std::clamp(target_height() * 10.0, kMinHeight, kMaxHeight);  // cm -> mm

    set_axis_speed(0.0);
    set_motor(true);        // motor first, so the axis is held when the brake lets go
    set_brake(true);        // let go of the brake
    sleep_for(kBrakeTime);  // do not drive against the brake until it is released

    while (now() - start <= kTimeout) {
        if (motor_fault()) {
            fault_stop();
            return 0;
        }
        const double error = target - axis_height();
        if (std::fabs(error) <= kArrived) break;
        set_axis_speed(std::clamp(kGain * error, -kMaxSpeed, kMaxSpeed));
        sleep_for(kDt);
    }
    lock_axis();
    return 0;
}
