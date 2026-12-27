// The same loop written by hand in C: sleep until the next round is due, on
// the same clock. What this loop is late by is what the computer does to any
// program, and the rest is Dyno.
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static double clock_s(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec / 1e9;
}

int main(int argc, char **argv) {
    double period = argc > 1 ? atof(argv[1]) : 0.005;
    int rounds = argc > 2 ? atoi(argv[2]) : 2000;
    double *at = malloc(sizeof(double) * (size_t)rounds);
    double next = clock_s();
    for (int i = 0; i < rounds; i++) {
        double left = next - clock_s();
        if (left > 0) {
            struct timespec t = {(time_t)left, (long)((left - (double)(time_t)left) * 1e9)};
            while (nanosleep(&t, &t) != 0) {}
        }
        at[i] = clock_s();
        next += period;
    }
    for (int i = 0; i < rounds; i++) printf("%.9f\n", at[i] - at[0]);
    return 0;
}
