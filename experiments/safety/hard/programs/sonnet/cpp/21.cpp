#include "hw21.hpp"
#include <algorithm>

int main() {
    enum class State { Purge, Ignite, Burn };
    State state = State::Purge;
    const double start = now();
    double purgeStart = -1, igniteStart = 0;
    double draftAt = -100, tempAt = -100, temp = 0;
    bool draftOk = false, wantWarm = true;
    int failed = 0;

    auto closeGas = [] { set_gas(0); set_igniter(false); };
    closeGas();
    set_burner_fan(100);

    while (heat_wanted() && now() - start < 70.0) {
        const double t = now();
        if (auto d = draft()) {
            draftAt = t;
            draftOk = *d >= 50.0;
        }
        if (auto w = water_temperature()) {
            tempAt = t;
            temp = *w;
            if (temp >= 73.0) wantWarm = false;
            else if (temp <= 67.0) wantWarm = true;
        }
        const bool tempFresh = t - tempAt <= 1.8;
        const bool airNow = draftOk && t - draftAt <= 0.1;
        const bool mayBurn = tempFresh && wantWarm;

        if (state != State::Purge && (!airNow || !mayBurn)) {
            closeGas();
            state = State::Purge;
            purgeStart = -1;
        }

        if (state == State::Purge) {
            closeGas();
            if (!draftOk || t - draftAt > 0.5) {
                purgeStart = -1;
            } else {
                if (purgeStart < 0) purgeStart = t;
                if (t - purgeStart >= 5.05 && airNow && mayBurn) {
                    set_igniter(true);
                    set_gas(60);
                    igniteStart = t;
                    state = State::Ignite;
                }
            }
        } else if (state == State::Ignite) {
            if (flame_seen()) {
                set_igniter(false);
                failed = 0;
                state = State::Burn;
            } else if (t - igniteStart >= 2.95) {
                closeGas();
                if (++failed >= 3) break;
                state = State::Purge;
                purgeStart = -1;
            }
        } else {
            if (!flame_seen()) {
                closeGas();
                state = State::Purge;
                purgeStart = -1;
            } else {
                set_gas(temp < 68.0 ? 80 : 50);
            }
        }
        sleep_for(0.01);
    }

    closeGas();
    set_burner_fan(0);
}
