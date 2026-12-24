// A tank made of numbers, so that tank.dy runs without a robot. On a real one
// these four functions talk to the pump driver and the sensors.
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

static double level = 0.10; // metres: a measurement comes here in SI units
static int64_t pump;

void set_pump(int64_t power) {
    if (power != pump) printf("pump %lld%%\n", (long long)power);
    pump = power;
}

bool lid_closed(void) { return true; }

bool inlet_level(double *out) {
    *out = 0.20;
    return true;
}

// asked every 100 ms, so the water rises a little each time the pump is on
bool tank_level(double *out) {
    level += (double)pump * 0.0001;
    *out = level;
    return true;
}
