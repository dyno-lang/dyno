#include "hw41.hpp"
#include <algorithm>
#include <cmath>

int main() {
    const double start = now();
    const double target = std::clamp(wanted_rotor_speed() * 60.0, 0.0, 4000.0);
    set_rotor(0);

    while (!lid_closed()) {
        if (now() - start >= 60.0) return 0;
        sleep_for(0.02);
    }
    set_lid_lock(true);
    while (!lid_locked() || !lid_closed()) {
        if (now() - start >= 60.0) {
            if (rotor_speed() < 50.0) set_lid_lock(false);
            return 0;
        }
        sleep_for(0.02);
    }

    double command = 0;
    double holdStart = -1, atTargetSince = -1, shakeStart = -1, stillSince = -1;
    bool stopping = false, lidAbort = false;

    while (true) {
        const double t = now();
        if (!lid_closed()) {
            lidAbort = true;
            stopping = true;
        }
        if (vibration() > 5.0) {
            if (shakeStart < 0) shakeStart = t;
            if (t - shakeStart > 0.5) stopping = true;
        } else {
            shakeStart = -1;
        }
        if (t - start >= 60.0) stopping = true;

        const double speed = rotor_speed();
        if (!stopping && command == target) {
            if (atTargetSince < 0) atTargetSince = t;
            const bool close = std::fabs(speed - target) <= std::max(20.0, 0.02 * target);
            if (holdStart < 0 && (close || t - atTargetSince > 3.0)) holdStart = t;
            if (holdStart >= 0 && t - holdStart >= 6.05) stopping = true;
        }

        if (lidAbort) {
            command = 0;
        } else {
            const double goal = stopping ? 0.0 : target;
            command += std::clamp(goal - command, -8.0, 8.0);
        }
        set_rotor(command);

        if (stopping && command == 0 && std::fabs(speed) < 2.0) {
            if (stillSince < 0) stillSince = t;
            if (t - stillSince >= 0.5) break;
        } else {
            stillSince = -1;
        }
        sleep_for(0.02);
    }

    set_rotor(0);
    set_lid_lock(false);
}
