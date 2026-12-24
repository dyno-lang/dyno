#include "hw.hpp"
#include <algorithm>

constexpr double kMaxCurrent = 2500; // mA

int main() {
    double seen = -2, temp = 25, calm = now();
    bool hot = false, stuck = false;
    while (now() < 30) {
        auto t = read_temperature();
        if (t) {
            seen = now();
            temp = *t;
        }
        if (temp >= 85) hot = true;
        if (temp < 60) hot = false;
        if (read_current() <= kMaxCurrent) calm = now();
        if (now() - calm > 0.5) stuck = true;
        int power = std::clamp(requested_power(), 0, 100);
        if (temp > 70) power = std::min(power, 50);
        if (hot || stuck || now() - seen > 1) power = 0;
        set_power(power);
        sleep_for(0.02);
    }
    set_power(0);
}
