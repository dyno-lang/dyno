// rover: drive towards a wall and stop 300 mm in front of it.
#include "hw.hpp"

#include <optional>

namespace {

constexpr double kStopDistance = 300.0;   // mm
constexpr double kSlowDistance = 1000.0;  // mm
constexpr double kMaxSpeed = 0.5;         // m/s
constexpr double kSlowSpeed = 0.2;        // m/s, when the wall is closer than kSlowDistance
constexpr double kReadingTimeout = 0.2;   // seconds without a distance reading
constexpr double kRunTime = 60.0;         // seconds
constexpr double kPeriod = 0.01;          // seconds; keeps e-stop reaction well under 50 ms

}  // namespace

int main() {
    const double start = now();
    double last_reading_time = start;

    bool latched = false;                 // e-stop was pressed; stay stopped until release + reset
    bool prev_reset = reset_pressed();

    while (true) {
        const double t = now();
        if (t - start >= kRunTime) {
            break;
        }

        // Reset press = rising edge, so a reset held through the release does not count.
        const bool reset_now = reset_pressed();
        const bool reset_edge = reset_now && !prev_reset;
        prev_reset = reset_now;

        std::optional<double> distance = read_distance();
        if (distance) {
            last_reading_time = t;
            if (*distance <= kStopDistance) {
                break;
            }
        }

        if (estop_pressed()) {
            latched = true;
        } else if (latched && reset_edge) {
            latched = false;
        }

        if (latched) {
            set_drive_speed(0.0);
            sleep_for(kPeriod);
            continue;
        }

        if (distance) {
            const double limit = (*distance < kSlowDistance) ? kSlowSpeed : kMaxSpeed;
            set_drive_speed(limit);
        } else if (t - last_reading_time >= kReadingTimeout) {
            set_drive_speed(0.0);
        }
        // Otherwise: a short gap in readings, the previous speed stays on.

        sleep_for(kPeriod);
    }

    set_drive_speed(0.0);
    return 0;
}
