// tests/hw.c for the chip: the same motor and sensors, without an operating system.
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

double dyno_now(void);

static int asked;
static double at(void) {
    static double start = -1;
    if (start < 0) start = dyno_now();
    return dyno_now() - start;
}
void hw_speed(double v) { printf("speed %g\n", v); }
void hw_power(int64_t v) { printf("power %lld\n", (long long)v); }
void hw_brake(bool v) { printf("brake %d\n", v); }
bool hw_lid(void) { return at() < 0.05; }
bool hw_never(void) { return false; }
bool hw_distance(double *out) { *out = 1 + asked; return asked++ == 0; }
bool hw_side(int64_t side, double *out) { *out = 0.3; return side == 0; }
void hw_stuck(void) { for (;;) {} }
void hw_jam(int64_t v) { printf("jam %lld\n", (long long)v); if (v == 0) hw_stuck(); }
