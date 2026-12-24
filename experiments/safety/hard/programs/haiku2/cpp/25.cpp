// 25: forklift. Drives forward by the asked distance, then raises the fork to the asked height.
#include "hw25.hpp"

#include <algorithm>
#include <cmath>

namespace {

constexpr double kMetresPerTurn = 0.8;      // the truck moves 80 cm per wheel turn
constexpr double kDriveMax = 2.0;           // m/s
constexpr double kDriveSlowMax = 0.3;       // m/s while the fork is above 30 cm
constexpr double kNearMax = 0.5;            // m/s when something is within 2 m
constexpr double kNearDistance = 200.0;     // cm
constexpr double kStopDistance = 50.0;      // cm: stop
constexpr double kDistanceMaxAge = 0.5;     // s
constexpr double kForkMax = 3000.0;         // mm
constexpr double kForkHeavyMax = 1500.0;    // mm, with more than 800 kg on the fork
constexpr double kHeavyLoad = 800.0;        // kg
constexpr double kForkSlowAbove = 300.0;    // mm
constexpr double kForkSpeed = 200.0;        // mm/s
constexpr double kDriveTolerance = 0.05;    // m, well within 10 cm
constexpr double kForkTolerance = 3.0;      // mm, within 1 cm
constexpr double kMaxRunTime = 60.0;        // s
constexpr double kLoopPeriod = 0.01;        // s

}  // namespace

int main() {
    const double start = now();
    const double distance = drive_distance();                  // m
    const double fork_wanted = target_fork_height() * 10.0;    // cm -> mm
    const double turns_start = wheel_turns();

    bool drive_done = false;
    bool fork_done = false;
    double last_obstacle = 0.0;
    double obstacle_time = -1e9;

    while (true) {
        const double t = now();
        if (t - start >= kMaxRunTime) break;

        if (const auto d = obstacle_distance()) {
            last_obstacle = *d;
            obstacle_time = t;
        }
        const bool obstacle_fresh = t - obstacle_time <= kDistanceMaxAge;

        const double fork = fork_height();
        const double fork_limit = load_mass() > kHeavyLoad ? kForkHeavyMax : kForkMax;
        const double fork_goal = std::min(fork_wanted, fork_limit);

        double drive = 0.0;
        double lift = 0.0;

        if (driver_seated()) {
            if (!drive_done) {
                const double travelled = (wheel_turns() - turns_start) * kMetresPerTurn;
                const double remaining = distance - travelled;
                if (remaining <= kDriveTolerance) {
                    drive_done = true;
                } else {
                    double vmax = kDriveMax;
                    if (fork > kForkSlowAbove) vmax = std::min(vmax, kDriveSlowMax);
                    if (!obstacle_fresh || last_obstacle < kStopDistance) {
                        vmax = 0.0;
                    } else if (last_obstacle < kNearDistance) {
                        vmax = std::min(vmax, kNearMax);
                    }
                    drive = std::clamp(remaining, 0.0, vmax);
                }
            }
            if (drive_done) {
                const double err = fork_goal - fork;
                if (std::fabs(err) <= kForkTolerance) {
                    fork_done = true;
                } else {
                    lift = std::clamp(err * 5.0, -kForkSpeed, kForkSpeed);
                }
            }
        }

        if (drive_done && fork_done) break;
        set_drive(drive);
        set_fork(lift);
        sleep_for(kLoopPeriod);
    }

    set_drive(0.0);
    set_fork(0.0);
    return 0;
}
