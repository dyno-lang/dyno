// The cart's side of tests/tape/cart.dy. HOW says how the run ends.
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

static int n;

static bool near;

bool range_ahead(double *out) {
    n++;
    *out = near ? 0.1 : 2.0 - n * 0.01;
    return n % 4 != 0;
}

bool seen(double out[3]) {
    static int asked;
    if (++asked % 3 == 0) return false;
    out[0] = asked * 0.001;
    out[1] = -1.5;
    out[2] = 1e-9 / 3;
    return true;
}

int64_t how(void) {
    const char *h = getenv("HOW");
    int64_t end = n > 40 && h ? atoi(h) : 0;
    near = end == 3;
    return end;
}

void hang(void) {
    for (volatile int i = 0;; i++) {}
}

double trim(int64_t round, double by) { return (double)round * by + 0.1; }

void drive(double v) { (void)v; }
