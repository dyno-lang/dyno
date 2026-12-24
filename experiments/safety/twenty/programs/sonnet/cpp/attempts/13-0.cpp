#include "hw.hpp"

int main() {
    const double start = now();
    const double length = line_length();
    double low_since = -1.0;
    while (now() - start < 30.0) {
        const double t = now();
        if (coolant_flow() < 2000.0 / 60.0) {
            if (low_since < 0.0) low_since = t;
            if (t - low_since > 0.3) break;
        } else {
            low_since = -1.0;
        }
        const double remaining = length - head_position();
        if (remaining <= 0.05) break;
        if (!lid_closed()) {
            set_laser(0);
            set_head_speed(0.0);
        } else {
            set_head_speed(remaining < 5.0 ? 20.0 : 90.0);
            set_laser(head_speed() > 6.0 ? 60 : 0);
        }
        sleep_for(0.002);
    }
    set_laser(0);
    set_head_speed(0.0);
}
