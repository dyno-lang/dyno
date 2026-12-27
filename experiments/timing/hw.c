// The robot of loop.dy: a sensor that always has a reading, a motor that
// takes anything, and a clock of its own for the times of the rounds.
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

#define MOST 200000
static double at[MOST];
static int n;

static double clock_s(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec / 1e9;
}

void mark(void) {
    if (n < MOST) at[n++] = clock_s();
}

bool tilt(double *out) {
    *out = 0.01;
    return true;
}

void balance(int64_t t) { (void)t; }

void report(void) {
    // one line of numbers for run.py: the time of every round, in seconds from the first
    for (int i = 0; i < n; i++) printf("%.9f\n", at[i] - at[0]);
}
