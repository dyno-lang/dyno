// Four motors and four sensors for attack.py. The sensors follow the plan in
// PLAN, and every command goes to the file in LOG with its time. Nothing in
// here knows about the rules.
#include <fcntl.h>
#include <signal.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static struct { double t, v; } plan[4][16];
static int steps[4], out, jam = -1;
static double start;

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec * 1e-9;
}
// "sensor time value;sensor time value;..."
__attribute__((constructor)) static void begin(void) {
    out = open(getenv("LOG"), O_WRONLY | O_CREAT | O_APPEND, 0600);
    for (const char *p = getenv("PLAN"); p && *p; p = strchr(p, ';') + 1) {
        int s;
        double t, v;
        if (sscanf(p, "%d %lf %lf", &s, &t, &v) != 3) break;
        plan[s][steps[s]].t = t;
        plan[s][steps[s]++].v = v;
    }
    if (getenv("JAM")) jam = atoi(getenv("JAM"));
    start = now();
    char b[64];
    write(out, b, (size_t)snprintf(b, sizeof b, "start %.6f\n", start));
}
static double sensor(int s) {
    double t = now() - start, v = 0;
    for (int i = 0; i < steps[s] && plan[s][i].t <= t; i++) v = plan[s][i].v;
    return v;
}
static void motor(int m, double v) {
    char b[64];
    write(out, b, (size_t)snprintf(b, sizeof b, "%d %.6f %.17g\n", m, now(), v));
    if (m == jam) for (;;) pause(); // this driver never comes back
}
void at_power(int64_t v) { motor(0, (double)v); }
void at_drive(double v) { motor(1, v); }
void at_valve(bool v) { motor(2, v); }
void at_brake(bool v) { motor(3, v); }
bool at_lid(void) { return sensor(0) != 0; }
bool at_seat(void) { return sensor(1) != 0; }
double at_level(void) { return sensor(2); }
bool at_range(double *v) { *v = sensor(3); return *v >= 0; } // below zero: no reading

int64_t at_case(void) { return atoi(getenv("CASE")); }
void c_exit(void) { exit(4); }
void c_abort(void) { abort(); }
void c_crash(void) { *(volatile int *)8 = 1; }
void c_pause(void) { for (;;) pause(); }
void c_spin(void) { for (volatile int i = 0;; i = i + 1) {} }
void c_slow(double s) { double t = now() + s; while (now() < t) {} }
void c_raise(void) { raise(SIGFPE); }
