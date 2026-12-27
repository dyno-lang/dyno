// The clock for tests/clock/loop.dy. Nothing here waits: a look at the clock
// takes a microsecond of its time, and a sleep as long as was asked for.
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>

static double now;
static long looks;

double dyno_now(void) {
    const char *how = getenv("CLOCK");
    now += 1e-6;
    looks++;
    if (how && how[0] == 'n' && now > 0.4) return NAN;
    if (how && how[0] == 'i' && now > 0.4) return INFINITY;
    if (how && how[0] == 'w') {
        // a counter of microseconds in 32 bits, 400 ms before it is full
        double t = 4294.567296 + now;
        return t < 4294.967296 ? t : t - 4294.967296;
    }
    // one that is unsure of its last half millisecond
    if (how && how[0] == 'u' && looks % 7 == 0) return now - 0.0005;
    return now;
}

void dyno_sleep(double seconds) { now += seconds; }

bool wall(double *out) {
    *out = 2.0;
    return true;
}

void drive(double v) {
    static double last = -1;
    if (v != last) printf("drive %g\n", v);
    last = v;
    fflush(stdout);
}
