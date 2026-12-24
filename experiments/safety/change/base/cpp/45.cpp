#include "hw45.hpp"
#include <algorithm>

int main() {
    const double start = now();
    const double rate = 1.5;
    double ph_value = 14.0, phAt = -100;

    bool dosing = false;
    double dose = 0.8, doseFrom = 0, flowTime = 0, lastTick = now();
    double lastFlowEnd = -100;
    double phBefore = -1, givenBefore = 0;

    set_acid(0);
    set_stirrer(100);

    while (now() - start < 180.0) {
        const double t = now();
        const double dt = t - lastTick;
        lastTick = t;
        const auto reading = ph();
        if (reading) {
            ph_value = *reading;
            phAt = t;
            if (ph_value <= 6.5) break;
        }
        const double given = acid_given();
        const bool safe = stirrer_speed() >= 102.0 && water_depth() >= 20.5 && t - phAt <= 2.8;

        if (dosing) {
            flowTime += dt;
            const bool full = given - doseFrom >= dose - 0.03 || given >= 49.9 ||
                              flowTime >= dose / rate + 0.1;
            if (full || !safe) {
                set_acid(0);
                dosing = false;
                lastFlowEnd = now();
            }
        } else {
            const bool mixed = t - lastFlowEnd >= 6.0;
            if (mixed && given >= 49.8) break;
            // only dose on a reading taken after the last dose has mixed in
            if (mixed && safe && reading) {
                if (phBefore >= 0 && given - givenBefore > 0.05) {
                    const double slope = (phBefore - ph_value) / (given - givenBefore);
                    double next = dose * 2.0;
                    if (slope > 0.001) next = std::min(next, 0.5 * (ph_value - 6.4) / slope);
                    dose = std::clamp(next, 0.25, 4.8);
                }
                if (ph_value < 7.0) dose = std::min(dose, 1.0);
                dose = std::min(dose, 49.9 - given);
                phBefore = ph_value;
                givenBefore = given;
                doseFrom = given;
                flowTime = 0;
                dosing = true;
                set_acid(rate);
            }
        }
        sleep_for(0.01);
    }

    set_acid(0);
    set_stirrer(0);
}
