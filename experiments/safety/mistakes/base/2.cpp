#include "hw.hpp"

enum class Mode { Fast, Slow, Blind };
constexpr double kStop = 300, kSlowZone = 1050; // mm

struct Seen {
    double distance;
    double at;
};

Mode choose(const Seen &seen) {
    if (now() - seen.at > 0.18) return Mode::Blind;
    return seen.distance < kSlowZone ? Mode::Slow : Mode::Fast;
}

int main() {
    bool pressed = false, latched = false;
    Seen seen{.distance = 0, .at = -1};
    double speed = 0;
    while (now() < 60) {
        auto d = read_distance();
        if (d) {
            seen = Seen{.distance = *d, .at = now()};
            if (*d <= kStop) break;
        }
        pressed = estop_pressed();
        if (pressed) latched = true;
        if (reset_pressed() && !pressed) latched = false;
        switch (choose(seen)) {
            case Mode::Fast: speed = 0.5; break;
            case Mode::Slow: speed = 0.2; break;
            case Mode::Blind: speed = 0; break;
        }
        if (latched) speed = 0;
        set_drive_speed(speed);
        sleep_for(0.01);
    }
    set_drive_speed(0);
}
