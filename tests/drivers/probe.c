// Calls a driver as a Dyno program does, every millisecond, and prints what it
// gets with the time on the clock.
//
//   probe look 0.5        asks where the joint is for half a second
//   probe turn 0.5 1      turns it at 0.5 rad/s for a second, stops it, and looks on
//   probe late 0.5        asks once, and then once more half a second later
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

void joint(double v);
bool joint_angle(double *out);

static double clock_of(clockid_t which) {
    struct timespec t;
    clock_gettime(which, &t);
    return (double)t.tv_sec + (double)t.tv_nsec * 1e-9;
}

static double longest;

// Asks until `end`, and prints every reading.
static void look(double end) {
    while (clock_of(CLOCK_MONOTONIC) < end) {
        double at, before = clock_of(CLOCK_MONOTONIC);
        bool new = joint_angle(&at);
        double took = clock_of(CLOCK_MONOTONIC) - before;
        if (took > longest) longest = took;
        if (new) printf("%.6f angle %.5f\n", clock_of(CLOCK_REALTIME), at);
        nanosleep(&(struct timespec){0, 1000000}, NULL);
    }
}

int main(int argc, char **argv) {
    setvbuf(stdout, NULL, _IOLBF, 0);
    double at, before = clock_of(CLOCK_MONOTONIC);
    bool first = joint_angle(&at);
    printf("first %s %.5f after %.1f ms\n", first ? "angle" : "none", first ? at : 0, (clock_of(CLOCK_MONOTONIC) - before) * 1e3);
    if (argc == 3 && !strcmp(argv[1], "look")) {
        look(clock_of(CLOCK_MONOTONIC) + atof(argv[2]));
    } else if (argc == 4 && !strcmp(argv[1], "turn")) {
        joint(atof(argv[2]));
        look(clock_of(CLOCK_MONOTONIC) + atof(argv[3]));
        before = clock_of(CLOCK_MONOTONIC);
        joint(0);
        printf("%.6f stopped, which took %.2f ms\n", clock_of(CLOCK_REALTIME), (clock_of(CLOCK_MONOTONIC) - before) * 1e3);
        look(clock_of(CLOCK_MONOTONIC) + 0.3);
    } else if (argc == 3 && !strcmp(argv[1], "late")) {
        nanosleep(&(struct timespec){0, (long)(atof(argv[2]) * 1e9)}, NULL);
        printf("late %s\n", joint_angle(&at) ? "angle" : "none");
    } else {
        return 2;
    }
    printf("the longest look took %.2f ms\n", longest * 1e3);
    return 0;
}
