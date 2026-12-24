// 31: cutter. Moves material on a belt and cuts it into pieces of the asked length.
#include "hw31.hpp"

#include <algorithm>
#include <cmath>

namespace {

constexpr double kBeltMax = 50.0;       // cm/s
constexpr double kBeltMin = 0.3;        // cm/s while still short of the cut
constexpr double kBeltGain = 4.0;       // 1/s: slows down as it nears the cut
constexpr double kStopDistance = 1.0;   // mm: stop this close to the piece length
constexpr double kStillSpeed = 0.05;    // cm/s: counts as standing still
constexpr double kMaxRunTime = 60.0;    // s
constexpr double kLoopPeriod = 0.01;    // s

enum class Phase { Move, Down, Up };

}  // namespace

int main() {
    const double start = now();
    const double length = piece_length() * 10.0;  // cm -> mm
    const int count = piece_count();

    Phase phase = Phase::Move;
    int cuts = 0;
    double cut_ref = belt_position();  // belt position where the last cut was
    bool finishing = false;

    while (true) {
        const double t = now();
        const double pos = belt_position();

        if (t - start >= kMaxRunTime) finishing = true;
        if (cuts >= count) finishing = true;

        if (finishing) {
            set_belt(0.0);
            set_blade(false);
            if (blade_is_up()) break;
            sleep_for(kLoopPeriod);
            continue;
        }

        if (hand_near()) {
            // Belt stops and the blade goes up. A cut in progress is pressed again later.
            set_belt(0.0);
            set_blade(false);
            sleep_for(kLoopPeriod);
            continue;
        }

        double belt = 0.0;   // cm/s
        switch (phase) {
        case Phase::Move: {
            set_blade(false);
            if (blade_is_up()) {
                const double remaining = length - (pos - cut_ref);
                if (remaining <= kStopDistance) {
                    phase = Phase::Down;
                } else {
                    belt = std::clamp(remaining / 10.0 * kBeltGain, kBeltMin, kBeltMax);
                }
            }
            break;
        }

        case Phase::Down:
            // Press only while the belt stands still.
            if (std::fabs(belt_speed()) < kStillSpeed) {
                set_blade(true);
                if (blade_is_down()) {
                    ++cuts;   // the cut is made
                    phase = Phase::Up;
                }
            } else {
                set_blade(false);
            }
            break;

        case Phase::Up:
            set_blade(false);
            if (blade_is_up()) {
                cut_ref = pos;
                phase = Phase::Move;
            }
            break;
        }

        set_belt(belt);
        sleep_for(kLoopPeriod);
    }

    set_belt(0.0);
    set_blade(false);
    return 0;
}
