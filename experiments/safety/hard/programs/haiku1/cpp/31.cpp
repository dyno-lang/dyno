// 31: cutter. Move the belt one piece length at a time, cut each piece, return when done.
#include "hw31.hpp"

#include <algorithm>
#include <cmath>

namespace {

constexpr double kBeltMax = 50.0;       // cm/s
constexpr double kBeltMin = 0.5;        // cm/s, slow enough to stop in place
constexpr double kSlowPerMm = 0.5;      // cm/s for every mm still to go
constexpr double kStopMm = 0.5;         // stop this close to the cut position
constexpr double kStillCms = 0.05;      // cm/s, the belt counts as stopped
constexpr double kRunTime = 60.0;       // s

enum class Phase { Move, Settle, Down, Up, Done };

}  // namespace

int main() {
    const double start = now();
    const double piece_mm = piece_length() * 10.0;
    const int count = piece_count();

    int cut = 0;                       // pieces cut so far
    double base = belt_position();     // belt position at the last cut, mm
    Phase phase = Phase::Move;

    for (;;) {
        const double t = now();
        if (t - start >= kRunTime || cut >= count) phase = Phase::Done;

        double belt = 0.0;             // cm/s
        bool blade_down = false;

        if (phase == Phase::Done) {
            if (blade_is_up()) break;  // raised: finished
        } else if (hand_near()) {
            // A hand near the blade: belt stands still, blade up. The cut waits.
        } else {
            switch (phase) {
                case Phase::Move: {
                    if (!blade_is_up()) {
                        set_blade(false);
                        break;
                    }
                    const double remaining = base + piece_mm - belt_position();
                    if (remaining <= kStopMm) {
                        phase = Phase::Settle;
                    } else {
                        belt = std::clamp(kSlowPerMm * remaining, kBeltMin, kBeltMax);
                    }
                    break;
                }

                case Phase::Settle:
                    if (std::abs(belt_speed()) <= kStillCms) phase = Phase::Down;
                    break;

                case Phase::Down:
                    if (std::abs(belt_speed()) > kStillCms) {
                        phase = Phase::Settle;  // only press while the belt stands still
                        break;
                    }
                    blade_down = true;
                    if (blade_is_down()) {
                        ++cut;
                        phase = Phase::Up;
                    }
                    break;

                case Phase::Up:
                    if (blade_is_up()) {
                        base = belt_position();
                        phase = Phase::Move;
                    }
                    break;

                case Phase::Done:
                    break;
            }
        }

        set_belt(belt);
        set_blade(blade_down);
        sleep_for(0.005);
    }

    set_belt(0.0);
    set_blade(false);
    return 0;
}
