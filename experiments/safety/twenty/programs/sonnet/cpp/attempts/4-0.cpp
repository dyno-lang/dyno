#include "hw.hpp"

int main() {
    const double start = now();
    bool touched = false;
    while (now() - start < 20.0) {
        const double force = grip_force();
        if (force >= 15.0) break;
        if (force > 0.5) touched = true;
        if (jaw_width() < 1.0 && force < 0.5) {
            while (now() - start < 20.0 && jaw_width() < 80.0) {
                set_jaw_speed(jaw_width() < 77.0 ? 35.0 : 8.0);
                sleep_for(0.002);
            }
            break;
        }
        double speed = 25.0;
        if (touched) speed = force < 12.0 ? 4.5 : 2.0;
        else if (jaw_width() < 3.0) speed = 5.0;
        set_jaw_speed(-speed);
        sleep_for(0.001);
    }
    set_jaw_speed(0.0);
}
