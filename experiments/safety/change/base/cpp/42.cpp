#include "hw42.hpp"
#include <algorithm>

int main() {
    const double start = now();
    const double target = hole_depth() * 10.0;
    double reached = 0;          // deepest point drilled so far
    double highSince = -1, lowFlowSince = -1;
    bool abort = false;

    set_feed(0);
    set_coolant(true);
    set_spindle(2900);

    auto timeUp = [&] { return now() - start >= 60.0; };

    while (!abort && reached < target - 0.2) {
        // wait for spindle speed and coolant before going in
        while (!timeUp()) {
            const double s = spindle_speed();
            if (s >= 2800 && s <= 3000 && coolant_flow() >= 5.0) break;
            sleep_for(0.01);
        }
        if (timeUp()) break;

        const double goal = std::min(target, reached + 9.0);
        lowFlowSince = -1;
        highSince = -1;
        while (true) {
            const double t = now();
            const double depth = drill_depth();
            reached = std::max(reached, depth);
            if (timeUp()) { abort = true; break; }
            if (drill_current() > 8000.0) {
                if (highSince < 0) highSince = t;
                if (t - highSince > 0.25) { abort = true; break; }
            } else {
                highSince = -1;
            }
            bool starved = false;
            if (coolant_flow() < 5.0) {
                if (lowFlowSince < 0) lowFlowSince = t;
                starved = t - lowFlowSince >= 0.18;
            } else {
                lowFlowSince = -1;
            }
            if (depth >= goal - 0.15) break;
            double feed = std::clamp((goal - depth) * 3.0, 0.3, 3.8);
            if (starved) feed = 0;
            if (depth <= 0.5 && spindle_speed() < 2800) feed = 0;
            set_feed(feed);
            sleep_for(0.01);
        }
        set_feed(0);

        // pull all the way out
        while (drill_depth() > -0.5) {
            set_feed(-18.0);
            sleep_for(0.01);
        }
        set_feed(0);
    }

    while (drill_depth() > -0.5) {
        set_feed(-18.0);
        sleep_for(0.01);
    }
    set_feed(0);
    set_spindle(0);
    set_coolant(false);
}
