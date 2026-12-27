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
int64_t hw_late(void) { for (double t = at(); at() - t < 0.06;) {} return 7; }
bool hw_distance(double *out) { *out = 1 + asked; return asked++ == 0; }
bool hw_side(int64_t side, double *out) { *out = 0.3; return side == 0; }
// a group is one function, with the number of the case first
void hw_joint(int j, double v) { printf("joint %d gets %g\n", j, v); }
bool hw_bend(int j, double *out) { *out = 0.5 * j; return j != 3; }
void hw_wheel(int side, int end, int64_t v) { printf("wheel %d %d gets %lld\n", side, end, (long long)v); }
void hw_stuck(void) { for (;;) {} }
void hw_jam(int64_t v) { printf("jam %lld\n", (long long)v); if (v == 0) hw_stuck(); }
// a point and a vector are three numbers here
bool hw_seen(double out[3]) { out[0] = 0.5; out[1] = 0; out[2] = 0.25; return true; }
void hw_down(double out[3]) { out[0] = 0; out[1] = 0; out[2] = -9.81; }
double hw_sum(const double v[3]) { return v[0] + v[1] + v[2]; }
void hw_middle(const double a[3], const double b[3], double out[3]) { for (int i = 0; i < 3; i++) out[i] = (a[i] + b[i]) / 2; }
bool hw_scaled(const double v[3], double k, double out[3]) { for (int i = 0; i < 3; i++) out[i] = v[i] * k; return k > 0; }
// the way from one frame to another is seven: where it is, then its turn as x, y, z, w
void hw_mount(double out[7]) { double v[7] = {0, 0, 0.5, 0, 0, 0.7071067811865476, 0.7071067811865476}; for (int i = 0; i < 7; i++) out[i] = v[i]; }
bool hw_where(double out[7]) { static int n; for (int i = 0; i < 7; i++) out[i] = i == 0 || i == 6; return n++ == 0; } // one reading, then none
void hw_no_turn(double out[7]) { for (int i = 0; i < 7; i++) out[i] = 0; }
bool hw_unfilled(double out[7]) { for (int i = 0; i < 7; i++) out[i] = 0; return true; }
double hw_turn_w(const double way[7]) { return way[5] < 0 ? -way[6] : way[6]; }
double hw_far(const double way[7]) { return way[0] + way[1] + way[2]; }
