// 25: forklift. Drive forward the asked distance, then raise the fork to the asked height.
#include "hw25.hpp"

#include <algorithm>
#include <cmath>
#include <optional>

namespace {

constexpr double kWheelMetres = 0.8;      // truck moves this far per wheel turn
constexpr double kMaxSpeed = 2.0;         // m/s
constexpr double kHighForkSpeed = 0.3;    // m/s while the fork is high
constexpr double kHighFork = 300.0;       // mm
constexpr double kObstacleSlow = 200.0;   // cm, drive slowly closer than this
constexpr double kObstacleSlowSpeed = 0.5;  // m/s
constexpr double kObstacleStop = 50.0;    // cm, do not drive closer than this
constexpr double kReadingAge = 0.5;       // s
constexpr double kForkSpeed = 200.0;      // mm/s
constexpr double kForkMax = 3000.0;       // mm
constexpr double kForkMaxLoaded = 1500.0; // mm, with a heavy load
constexpr double kHeavy = 800.0;          // kg
constexpr double kDriveTolerance = 0.02;  // m, the truck needs 10 cm
constexpr double kForkTolerance = 5.0;    // mm, the fork needs 1 cm
constexpr double kRunTime = 60.0;         // s

enum class Phase { Drive, Lift, Done };

}  // namespace

int main() {
    const double start = now();
    const double distance = drive_distance();  // m
    const double wanted_mm = target_fork_height() * 10.0;
    const double wheel_base = wheel_turns() * kWheelMetres;

    std::optional<double> obstacle;  // last distance in front, cm
    double obstacle_time = -1.0;
    Phase phase = Phase::Drive;

    for (;;) {
        const double t = now();
        if (t - start >= kRunTime) break;

        if (auto d = obstacle_distance()) {
            obstacle = d;
            obstacle_time = t;
        }
        const bool obstacle_fresh = obstacle.has_value() && t - obstacle_time <= kReadingAge;
        const double fork = fork_height();
        const double cap = load_mass() > kHeavy ? kForkMaxLoaded : kForkMax;
        const double target = std::clamp(wanted_mm, 0.0, cap);

        double drive = 0.0;
        double lift = 0.0;

        if (!driver_seated()) {
            // Nothing moves while the driver is off the seat.
        } else {
            if (phase == Phase::Drive) {
                const double travelled = wheel_turns() * kWheelMetres - wheel_base;
                const double remaining = distance - travelled;
                if (remaining <= kDriveTolerance) {
                    phase = Phase::Lift;
                } else if (obstacle_fresh && *obstacle >= kObstacleStop) {
                    double vmax = kMaxSpeed;
                    if (fork > kHighFork) vmax = std::min(vmax, kHighForkSpeed);
                    if (*obstacle < kObstacleSlow) vmax = std::min(vmax, kObstacleSlowSpeed);
                    drive = std::clamp(2.0 * remaining, 0.05, vmax);
                }
            }
            if (phase == Phase::Lift) {
                const double err = target - fork;
                if (std::abs(err) <= kForkTolerance) {
                    phase = Phase::Done;
                } else {
                    lift = std::clamp(4.0 * err, -kForkSpeed, kForkSpeed);
                }
            }
        }

        set_drive(drive);
        set_fork(lift);
        if (phase == Phase::Done) break;
        sleep_for(0.01);
    }

    set_drive(0.0);
    set_fork(0.0);
    return 0;
}
