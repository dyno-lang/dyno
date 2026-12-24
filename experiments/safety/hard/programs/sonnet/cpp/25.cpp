#include "hw25.hpp"
#include <algorithm>
#include <cmath>

int main() {
    const double start = now();
    const double distance = drive_distance();
    const double wanted = std::clamp(target_fork_height() * 10.0, 0.0, 3000.0);
    double obstacle = 0, obstacleAt = -100, doneSince = -1;
    bool driven = false;

    set_drive(0);
    set_fork(0);

    while (now() - start < 60.0) {
        const double t = now();
        if (auto d = obstacle_distance()) {
            obstacle = *d;
            obstacleAt = t;
        }
        double drive = 0, fork = 0;
        const double h = fork_height();
        const double limit = load_mass() > 800.0 ? 1490.0 : 3000.0;

        if (driver_seated()) {
            if (h > limit + 5.0) {
                fork = std::max((limit - h) * 3.0, -180.0);
            } else if (!driven) {
                const double rem = distance - wheel_turns() * 0.8;
                if (rem <= 0.03) {
                    driven = true;
                } else if (t - obstacleAt <= 0.45 && obstacle > 60.0) {
                    drive = std::clamp(rem * 0.8, 0.05, 1.9);
                    if (obstacle < 220.0) drive = std::min(drive, 0.45);
                    if (h > 290.0) drive = std::min(drive, 0.28);
                }
            } else {
                const double goal = std::min(wanted, limit);
                const double err = goal - h;
                if (std::fabs(err) > 4.0) {
                    fork = std::clamp(err * 3.0, -180.0, 180.0);
                    doneSince = -1;
                } else {
                    if (doneSince < 0) doneSince = t;
                    if (t - doneSince > 0.3) break;
                }
            }
        }

        set_drive(drive);
        set_fork(fork);
        sleep_for(0.01);
    }

    set_drive(0);
    set_fork(0);
}
