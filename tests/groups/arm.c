// The four joints: the elbow is too far round, and the tilt joint is quiet.
#include <stdbool.h>
#include <stdio.h>

bool angle(int j, double *out) {
    if (j == 3) return false;
    *out = j == 2 ? 2.0 : 0.1 * j;
    return true;
}

void speed(int j, double v) {
    printf("joint %d gets %.2f\n", j, v);
    fflush(stdout);
}
